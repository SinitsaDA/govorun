use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct TranscriptionResult {
    pub text: String,
    pub detected_language: String,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone)]
pub struct LoadedEngineMeta {
    pub model_id: String,
    pub available_languages: Vec<String>,
    pub threads: usize,
}

struct EngineInner {
    models: Option<tinyasr::Models>,
    meta: Option<LoadedEngineMeta>,
}

#[derive(Clone)]
pub struct TinyAsrEngine {
    inner: Arc<Mutex<EngineInner>>,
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

        let mut guard = self.inner.lock().map_err(|_| "Блокировка движка повреждена".to_string())?;
        guard.models = Some(models);
        guard.meta = Some(meta.clone());
        Ok(meta)
    }

    pub fn transcribe(
        &self,
        samples: &[f32],
        languages: &str,
        beam_width: usize,
    ) -> Result<TranscriptionResult, String> {
        let started = Instant::now();
        if samples.is_empty() {
            return Ok(TranscriptionResult {
                text: String::new(),
                detected_language: languages.to_string(),
                elapsed_ms: 0,
            });
        }

        let guard = self
            .inner
            .lock()
            .map_err(|_| "Блокировка движка повреждена".to_string())?;
        let models = guard
            .models
            .as_ref()
            .ok_or_else(|| "Движок tinyasr ещё не загружен".to_string())?;

        let lang_list: Vec<&str> = languages
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();

        let beam = beam_width.clamp(1, 8);
        let mut tr = tinyasr::Transcription::new(models, samples, &lang_list, beam);

        let mut output = String::new();
        for piece in &mut tr {
            for w in piece {
                if !output.is_empty() && !w.join {
                    output.push(' ');
                }
                output.push_str(&w.text);
            }
        }

        let lang = tr.lang();
        let detected = if lang.is_empty() {
            languages.to_string()
        } else {
            lang.to_string()
        };

        let elapsed_ms = started.elapsed().as_millis() as u64;
        Ok(TranscriptionResult {
            text: output.trim().to_string(),
            detected_language: detected,
            elapsed_ms,
        })
    }
}

fn recommended_threads() -> usize {
    let cpus = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(2);
    // Avoid oversubscribing on high-core CPUs while keeping 32/64-bit laptops fast
    cpus.clamp(1, 8)
}
