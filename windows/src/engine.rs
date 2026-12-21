use crate::prosody::TimedWord;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct TranscriptionResult {
    pub text: String,
    pub detected_language: String,
    pub elapsed_ms: u64,
    pub words: Vec<TimedWord>,
}

#[derive(Debug, Clone)]
pub struct LoadedEngineMeta {
    pub model_id: String,
    pub available_languages: Vec<String>,
    pub threads: usize,
}

struct EngineInner {
    models: Option<Arc<tinyasr::Models>>,
    meta: Option<LoadedEngineMeta>,
}

#[derive(Clone)]
pub struct TinyAsrEngine {
    inner: Arc<Mutex<EngineInner>>,
}

/// Active real-time streaming session holding an owned `Arc<Models>` so it can
/// outlive the `TinyAsrEngine` mutex lock cleanly while audio streams in.
pub struct LiveStreamingSession {
    _models: Arc<tinyasr::Models>,
    session: Option<tinyasr::Session<'static>>,
    committed: Vec<tinyasr::Word>,
    partial: Vec<tinyasr::Word>,
    started_at: Instant,
    fallback_lang: String,
}

// Safety: `LiveStreamingSession` is owned exclusively by a single streaming thread
// and keeps `_models` alive strictly longer than `session` (dropped in `Drop`).
unsafe impl Send for LiveStreamingSession {}

impl Drop for LiveStreamingSession {
    fn drop(&mut self) {
        // Ensure `session` is dropped BEFORE `_models`!
        self.session.take();
    }
}

impl LiveStreamingSession {
    fn apply_events(&mut self, events: Vec<tinyasr::Event>) {
        for ev in events {
            match ev {
                tinyasr::Event::Commit(words) => {
                    self.committed.extend(words);
                    self.partial.clear();
                }
                tinyasr::Event::Replace(words) => {
                    self.committed = words;
                    self.partial.clear();
                }
                tinyasr::Event::Partial { open, tail } => {
                    self.partial.clear();
                    self.partial.extend(open);
                    self.partial.extend(tail);
                }
                tinyasr::Event::Language(_) | tinyasr::Event::Eou { .. } => {}
            }
        }
    }

    pub fn push(&mut self, pcm: &[f32]) -> String {
        if !pcm.is_empty() {
            if let Some(session) = self.session.as_mut() {
                let events = session.push(pcm);
                self.apply_events(events);
            }
        }
        let mut combined = self.committed.clone();
        combined.extend(self.partial.iter().cloned());
        join_words(&combined)
    }

    pub fn finish(mut self) -> TranscriptionResult {
        let mut lang = self.fallback_lang.clone();
        if let Some(mut session) = self.session.take() {
            let events = session.finish();
            let detected = session.lang().to_string();
            if !detected.is_empty() {
                lang = detected;
            }
            self.apply_events(events);
        }
        let mut all = std::mem::take(&mut self.committed);
        all.extend(std::mem::take(&mut self.partial));
        let text = join_words(&all);
        let words = to_timed_words(&all);
        TranscriptionResult {
            text,
            detected_language: lang,
            elapsed_ms: self.started_at.elapsed().as_millis() as u64,
            words,
        }
    }
}

fn to_timed_words(words: &[tinyasr::Word]) -> Vec<TimedWord> {
    words
        .iter()
        .map(|w| TimedWord {
            text: w.text.clone(),
            start: w.start,
            end: w.end,
            join: w.join,
        })
        .collect()
}

fn join_words(words: &[tinyasr::Word]) -> String {
    let mut output = String::new();
    for w in words {
        if !output.is_empty() && !w.join {
            output.push(' ');
        }
        output.push_str(&w.text);
    }
    output.trim().to_string()
}

impl TinyAsrEngine {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(EngineInner {
                models: None,
                meta: None,
            })),
        }
    }

    pub fn library_version() -> u32 {
        tinyasr::version()
    }

    pub fn validate_pair(asr_path: &Path, vad_path: &Path) -> Result<(), String> {
        let asr = fs::read(asr_path)
            .map_err(|e| format!("Не удалось прочитать {}: {e}", asr_path.display()))?;
        let vad = fs::read(vad_path)
            .map_err(|e| format!("Не удалось прочитать {}: {e}", vad_path.display()))?;
        let _ = tinyasr::Models::load(tinyasr::Files {
            asr: &asr,
            vad: &vad,
        })
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn load_models(
        &self,
        model_id: &str,
        asr_path: &Path,
        vad_path: &Path,
    ) -> Result<LoadedEngineMeta, String> {
        let asr = fs::read(asr_path)
            .map_err(|e| format!("Не удалось прочитать {}: {e}", asr_path.display()))?;
        let vad = fs::read(vad_path)
            .map_err(|e| format!("Не удалось прочитать {}: {e}", vad_path.display()))?;

        let mut models = tinyasr::Models::load(tinyasr::Files {
            asr: &asr,
            vad: &vad,
        })
        .map_err(|e| format!("Ошибка загрузки модели tinyasr: {e}"))?;

        let threads = recommended_threads();
        models.set_threads(threads);

        let available_languages: Vec<String> =
            models.langs().into_iter().map(|s| s.to_string()).collect();
        let meta = LoadedEngineMeta {
            model_id: model_id.to_string(),
            available_languages,
            threads,
        };

        let mut guard = self
            .inner
            .lock()
            .map_err(|_| "Блокировка движка повреждена".to_string())?;
        guard.models = Some(Arc::new(models));
        guard.meta = Some(meta.clone());
        Ok(meta)
    }

    pub fn start_live_session(
        &self,
        languages: &str,
        beam_width: usize,
    ) -> Result<LiveStreamingSession, String> {
        let models = {
            let guard = self
                .inner
                .lock()
                .map_err(|_| "Блокировка движка повреждена".to_string())?;
            guard
                .models
                .as_ref()
                .cloned()
                .ok_or_else(|| "Движок tinyasr ещё не загружен".to_string())?
        };

        let lang_list: Vec<&str> = languages
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        let opt = tinyasr::Options {
            start_lang: lang_list.first().copied().unwrap_or("").to_string(),
            beam: beam_width.clamp(1, 8),
            low_cpu: false,
            ..tinyasr::Options::default()
        };

        // Safety: `_models` Arc is stored inside `LiveStreamingSession` and `session`
        // is explicitly dropped before `_models` in `Drop`.
        let models_ref: &'static tinyasr::Models =
            unsafe { &*(Arc::as_ptr(&models) as *const tinyasr::Models) };
        let session = tinyasr::Session::new(models_ref, &lang_list, opt);
        Ok(LiveStreamingSession {
            _models: models,
            session: Some(session),
            committed: Vec::new(),
            partial: Vec::new(),
            started_at: Instant::now(),
            fallback_lang: languages.to_string(),
        })
    }

    pub fn transcribe(
        &self,
        samples: &[f32],
        languages: &str,
        beam_width: usize,
    ) -> Result<TranscriptionResult, String> {
        self.transcribe_with_progress(samples, languages, beam_width, |_| {})
    }

    pub fn transcribe_with_progress(
        &self,
        samples: &[f32],
        languages: &str,
        beam_width: usize,
        on_progress: impl Fn(f32),
    ) -> Result<TranscriptionResult, String> {
        let started = Instant::now();
        if samples.is_empty() {
            return Ok(TranscriptionResult {
                text: String::new(),
                detected_language: languages.to_string(),
                elapsed_ms: 0,
                words: Vec::new(),
            });
        }

        let models = {
            let guard = self
                .inner
                .lock()
                .map_err(|_| "Блокировка движка повреждена".to_string())?;
            guard
                .models
                .as_ref()
                .cloned()
                .ok_or_else(|| "Движок tinyasr ещё не загружен".to_string())?
        };

        let lang_list: Vec<&str> = languages
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();

        let beam = beam_width.clamp(1, 8);
        let mut tr = tinyasr::Transcription::new(&models, &lang_list, beam);

        let total_sec = (samples.len() as f32 / 16_000.0).max(0.1);
        let mut all_words: Vec<tinyasr::Word> = Vec::new();
        for chunk in samples.chunks(16_000 * 10) {
            tr.push(chunk);
            while let Some(piece) = tr.next() {
                all_words.extend(piece);
                if let Some(last) = all_words.last() {
                    on_progress(((last.end as f32) / total_sec).clamp(0.05, 0.98));
                }
            }
        }
        tr.finish();
        while let Some(piece) = tr.next() {
            all_words.extend(piece);
            if let Some(last) = all_words.last() {
                on_progress(((last.end as f32) / total_sec).clamp(0.05, 0.98));
            }
        }
        on_progress(1.0);

        let lang = tr.lang();
        let detected = if lang.is_empty() {
            languages.to_string()
        } else {
            lang.to_string()
        };

        let elapsed_ms = started.elapsed().as_millis() as u64;
        let words = to_timed_words(&all_words);
        Ok(TranscriptionResult {
            text: join_words(&all_words),
            detected_language: detected,
            elapsed_ms,
            words,
        })
    }
}

fn recommended_threads() -> usize {
    let cpus = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(2);
    cpus.clamp(1, 8)
}
