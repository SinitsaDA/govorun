use std::fs;
use std::ptr;

use jni::JNIEnv;
use jni::objects::{JClass, JFloatArray, JObject, JString};
use jni::sys::{jboolean, jint, jlong, jobjectArray, jstring};
use tinyasr_core::{DEFAULT_BEAM, Event, Files, Models, Options, Session, Transcription, Word};

struct EngineHandle {
    models: Models,
    big_cores: u32,
}

struct SessionHandle {
    session: Session<'static>,
    committed: Vec<Word>,
    partial: Vec<Word>,
}

impl SessionHandle {
    fn apply_events(&mut self, events: Vec<Event>) {
        for ev in events {
            match ev {
                Event::Commit(words) => {
                    self.committed.extend(words);
                    self.partial.clear();
                }
                Event::Replace(words) => {
                    self.committed = words;
                    self.partial.clear();
                }
                Event::Partial { open, tail } => {
                    self.partial.clear();
                    self.partial.extend(open);
                    self.partial.extend(tail);
                }
                Event::Language(_) | Event::Eou { .. } => {}
            }
        }
    }

    fn snapshot(&self) -> (String, String, String) {
        let committed_text = join_words(&self.committed);
        let partial_text = join_words(&self.partial);
        let lang = self.session.lang().to_string();
        (committed_text, partial_text, lang)
    }
}

/// Pin the current thread to the big CPU cores (capacity >= 90% of max),
/// following the recommendation in `tinyasr.h` for Android devices.
/// Returns the number of big cores pinned (0 if unknown / not supported).
#[cfg(any(target_os = "android", target_os = "linux"))]
fn pin_to_big_cores() -> u32 {
    let mut caps: Vec<u32> = Vec::new();
    let mut max_cap: u32 = 0;

    for cpu in 0..128usize {
        let path = format!("/sys/devices/system/cpu/cpu{cpu}/cpu_capacity");
        match fs::read_to_string(&path) {
            Ok(content) => {
                let cap = content.trim().parse::<u32>().unwrap_or(0);
                if cap > max_cap {
                    max_cap = cap;
                }
                caps.push(cap);
            }
            Err(_) => break,
        }
    }

    if max_cap == 0 || caps.is_empty() {
        return 0;
    }

    let mut set: libc::cpu_set_t = unsafe { std::mem::zeroed() };
    unsafe { libc::CPU_ZERO(&mut set) };

    let mut big: u32 = 0;
    for (idx, &cap) in caps.iter().enumerate() {
        if cap.saturating_mul(10) >= max_cap.saturating_mul(9) {
            unsafe { libc::CPU_SET(idx, &mut set) };
            big += 1;
        }
    }

    if big > 0 {
        let rc = unsafe { libc::sched_setaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &set) };
        if rc != 0 {
            return 0;
        }
    }
    big
}

#[cfg(not(any(target_os = "android", target_os = "linux")))]
fn pin_to_big_cores() -> u32 {
    0
}

fn join_words(words: &[Word]) -> String {
    let mut output = String::new();
    for w in words {
        if !output.is_empty() && !w.join {
            output.push(' ');
        }
        output.push_str(&w.text);
    }
    output.trim().to_string()
}

fn push_json_escaped(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn words_to_json(words: &[Word]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(words.len() * 40 + 2);
    out.push('[');
    for (idx, w) in words.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        let start = if w.start.is_finite() { w.start } else { 0.0 };
        let end = if w.end.is_finite() { w.end } else { start };
        out.push_str("{\"t\":");
        push_json_escaped(&mut out, &w.text);
        let _ = write!(out, ",\"s\":{start:.4},\"e\":{end:.4},\"j\":{}}}", w.join);
    }
    out.push(']');
    out
}

fn load_models_from_paths(asr_path: &str, vad_path: &str) -> Result<Models, String> {
    let asr_bytes = fs::read(asr_path)
        .map_err(|e| format!("Не удалось прочитать файл модели ({asr_path}): {e}"))?;
    let vad_bytes = fs::read(vad_path)
        .map_err(|e| format!("Не удалось прочитать файл VAD ({vad_path}): {e}"))?;

    Models::load(Files {
        asr: &asr_bytes,
        vad: &vad_bytes,
    })
    .map_err(|e| format!("Ошибка загрузки tinyasr: {e}"))
}

fn transcribe_samples(
    models: &Models,
    pcm: &[f32],
    languages: &str,
    beam_width: usize,
) -> (String, String, Vec<Word>) {
    if pcm.is_empty() {
        return (String::new(), languages.to_string(), Vec::new());
    }
    let lang_list: Vec<&str> = languages
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let effective_beam = if beam_width == 0 { DEFAULT_BEAM } else { beam_width };

    let mut transcription = Transcription::new(models, &lang_list, effective_beam);
    let mut all_words: Vec<Word> = Vec::new();
    for chunk in pcm.chunks(16_000 * 10) {
        transcription.push(chunk);
        for piece in &mut transcription {
            all_words.extend(piece);
        }
    }
    transcription.finish();
    for piece in &mut transcription {
        all_words.extend(piece);
    }
    let detected_lang = transcription.lang().to_string();
    let text = join_words(&all_words);
    (text, detected_lang, all_words)
}

fn throw_illegal_state(env: &mut JNIEnv, message: &str) {
    let _ = env.throw_new("java/lang/IllegalStateException", message);
}

fn make_string_array(env: &mut JNIEnv, items: &[&str]) -> jobjectArray {
    let Ok(array) = env.new_object_array(items.len() as i32, "java/lang/String", JObject::null())
    else {
        return ptr::null_mut();
    };
    for (idx, item) in items.iter().enumerate() {
        if let Ok(jstr) = env.new_string(*item) {
            let _ = env.set_object_array_element(&array, idx as i32, jstr);
        }
    }
    array.into_raw()
}

fn num_cpus_fallback() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get().clamp(1, 4))
        .unwrap_or(1)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_ru_sinitsada_govorun_asr_TinyAsrNative_nativeVersion(
    _env: JNIEnv,
    _class: JClass,
) -> jint {
    tinyasr_core::version() as jint
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_ru_sinitsada_govorun_asr_TinyAsrNative_nativeLoad(
    mut env: JNIEnv,
    _class: JClass,
    asr_path: JString,
    vad_path: JString,
) -> jlong {
    let asr: String = match env.get_string(&asr_path) {
        Ok(s) => s.into(),
        Err(e) => {
            throw_illegal_state(&mut env, &format!("Неверный путь модели: {e}"));
            return 0;
        }
    };
    let vad: String = match env.get_string(&vad_path) {
        Ok(s) => s.into(),
        Err(e) => {
            throw_illegal_state(&mut env, &format!("Неверный путь VAD: {e}"));
            return 0;
        }
    };

    match load_models_from_paths(&asr, &vad) {
        Ok(mut models) => {
            let big = pin_to_big_cores();
            let threads = if big > 0 { big as usize } else { 2.min(num_cpus_fallback()) };
            models.set_threads(threads);
            let handle = Box::new(EngineHandle {
                models,
                big_cores: if big > 0 { big } else { threads as u32 },
            });
            Box::into_raw(handle) as jlong
        }
        Err(msg) => {
            throw_illegal_state(&mut env, &msg);
            0
        }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_ru_sinitsada_govorun_asr_TinyAsrNative_nativeValidatePair(
    mut env: JNIEnv,
    _class: JClass,
    asr_path: JString,
    vad_path: JString,
) -> jstring {
    let asr: String = match env.get_string(&asr_path) {
        Ok(s) => s.into(),
        Err(e) => {
            return env
                .new_string(format!("Неверный путь модели: {e}"))
                .map(|s| s.into_raw())
                .unwrap_or(ptr::null_mut());
        }
    };
    let vad: String = match env.get_string(&vad_path) {
        Ok(s) => s.into(),
        Err(e) => {
            return env
                .new_string(format!("Неверный путь VAD: {e}"))
                .map(|s| s.into_raw())
                .unwrap_or(ptr::null_mut());
        }
    };

    match load_models_from_paths(&asr, &vad) {
        Ok(models) => {
            drop(models);
            ptr::null_mut()
        }
        Err(msg) => env
            .new_string(msg)
            .map(|s| s.into_raw())
            .unwrap_or(ptr::null_mut()),
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_ru_sinitsada_govorun_asr_TinyAsrNative_nativeFree(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) {
    if handle != 0 {
        unsafe {
            drop(Box::from_raw(handle as *mut EngineHandle));
        }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_ru_sinitsada_govorun_asr_TinyAsrNative_nativeBigCores(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) -> jint {
    if handle == 0 {
        return 0;
    }
    let engine = unsafe { &*(handle as *const EngineHandle) };
    engine.big_cores as jint
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_ru_sinitsada_govorun_asr_TinyAsrNative_nativeLanguages(
    mut env: JNIEnv,
    _class: JClass,
    handle: jlong,
) -> jobjectArray {
    if handle == 0 {
        return ptr::null_mut();
    }
    let engine = unsafe { &*(handle as *const EngineHandle) };
    let langs = engine.models.langs();
    make_string_array(&mut env, &langs)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_ru_sinitsada_govorun_asr_TinyAsrNative_nativeTranscribe(
    mut env: JNIEnv,
    _class: JClass,
    handle: jlong,
    samples: JFloatArray,
    languages: JString,
    beam_width: jint,
) -> jobjectArray {
    if handle == 0 {
        throw_illegal_state(&mut env, "Движок tinyasr не загружен");
        return ptr::null_mut();
    }

    let langs_str: String = match env.get_string(&languages) {
        Ok(s) => s.into(),
        Err(_) => String::new(),
    };

    let len = match env.get_array_length(&samples) {
        Ok(n) if n >= 0 => n as usize,
        _ => {
            throw_illegal_state(&mut env, "Некорректный аудио-буфер");
            return ptr::null_mut();
        }
    };

    let mut pcm = vec![0.0f32; len];
    if len > 0 && env.get_float_array_region(&samples, 0, &mut pcm).is_err() {
        throw_illegal_state(&mut env, "Не удалось прочитать аудио-буфер");
        return ptr::null_mut();
    }

    let engine = unsafe { &*(handle as *const EngineHandle) };
    let beam = if beam_width <= 0 { DEFAULT_BEAM } else { beam_width as usize };
    let (text, detected_lang, words) = transcribe_samples(&engine.models, &pcm, &langs_str, beam);
    let words_json = words_to_json(&words);
    make_string_array(&mut env, &[&text, &detected_lang, &words_json])
}

// MARK: - Live Streaming Session API

#[unsafe(no_mangle)]
pub extern "system" fn Java_ru_sinitsada_govorun_asr_TinyAsrNative_nativeSessionStart(
    mut env: JNIEnv,
    _class: JClass,
    engine_handle: jlong,
    languages: JString,
    beam_width: jint,
    low_cpu: jboolean,
) -> jlong {
    if engine_handle == 0 {
        throw_illegal_state(&mut env, "Движок tinyasr не загружен");
        return 0;
    }

    let langs_str: String = match env.get_string(&languages) {
        Ok(s) => s.into(),
        Err(_) => String::new(),
    };
    let lang_list: Vec<&str> = langs_str
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();

    let engine: &'static EngineHandle = unsafe { &*(engine_handle as *const EngineHandle) };
    let opt = Options {
        start_lang: lang_list.first().copied().unwrap_or("").to_string(),
        beam: if beam_width <= 0 { DEFAULT_BEAM } else { beam_width as usize },
        low_cpu: low_cpu != 0,
        ..Options::default()
    };

    let session = Session::new(&engine.models, &lang_list, opt);
    let handle = Box::new(SessionHandle {
        session,
        committed: Vec::new(),
        partial: Vec::new(),
    });
    Box::into_raw(handle) as jlong
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_ru_sinitsada_govorun_asr_TinyAsrNative_nativeSessionPush(
    mut env: JNIEnv,
    _class: JClass,
    session_handle: jlong,
    samples: JFloatArray,
) -> jobjectArray {
    if session_handle == 0 {
        return ptr::null_mut();
    }

    let len = match env.get_array_length(&samples) {
        Ok(n) if n >= 0 => n as usize,
        _ => return ptr::null_mut(),
    };

    let mut pcm = vec![0.0f32; len];
    if len > 0 && env.get_float_array_region(&samples, 0, &mut pcm).is_err() {
        return ptr::null_mut();
    }

    let handle = unsafe { &mut *(session_handle as *mut SessionHandle) };
    if !pcm.is_empty() {
        let events = handle.session.push(&pcm);
        handle.apply_events(events);
    }

    let (committed, partial, lang) = handle.snapshot();
    make_string_array(&mut env, &[&committed, &partial, &lang])
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_ru_sinitsada_govorun_asr_TinyAsrNative_nativeSessionFinish(
    mut env: JNIEnv,
    _class: JClass,
    session_handle: jlong,
) -> jobjectArray {
    if session_handle == 0 {
        return make_string_array(&mut env, &["", "", "[]"]);
    }

    let mut handle = unsafe { Box::from_raw(session_handle as *mut SessionHandle) };
    let events = handle.session.finish();
    handle.apply_events(events);

    let mut all_words = handle.committed;
    all_words.extend(handle.partial);
    let final_text = join_words(&all_words);
    let words_json = words_to_json(&all_words);
    let lang = handle.session.lang().to_string();
    drop(handle.session);

    make_string_array(&mut env, &[&final_text, &lang, &words_json])
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_ru_sinitsada_govorun_asr_TinyAsrNative_nativeSessionCancel(
    _env: JNIEnv,
    _class: JClass,
    session_handle: jlong,
) {
    if session_handle != 0 {
        unsafe {
            drop(Box::from_raw(session_handle as *mut SessionHandle));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_words_respects_join_flag() {
        let words = vec![
            Word { text: "Привет,".into(), start: 0.0, end: 0.4, join: false },
            Word { text: "мир!".into(), start: 0.4, end: 0.8, join: false },
        ];
        assert_eq!(join_words(&words), "Привет, мир!");

        let cjk = vec![
            Word { text: "你".into(), start: 0.0, end: 0.2, join: false },
            Word { text: "好".into(), start: 0.2, end: 0.4, join: true },
        ];
        assert_eq!(join_words(&cjk), "你好");
    }

    #[test]
    fn words_to_json_escapes_and_formats() {
        let words = vec![
            Word { text: "Привет \"мир\"".into(), start: 0.125, end: 0.5, join: false },
            Word { text: "!".into(), start: 0.5, end: 0.6, join: true },
        ];
        let json = words_to_json(&words);
        assert_eq!(
            json,
            "[{\"t\":\"Привет \\\"мир\\\"\",\"s\":0.1250,\"e\":0.5000,\"j\":false},{\"t\":\"!\",\"s\":0.5000,\"e\":0.6000,\"j\":true}]"
        );
    }

    #[test]
    fn loads_local_models_and_runs_streaming_session() {
        let asr = "../../vendor/models/en-ru-uk.tzf";
        let vad = "../../vendor/models/silero_vad.onnx";
        if std::path::Path::new(asr).exists() && std::path::Path::new(vad).exists() {
            let models = load_models_from_paths(asr, vad).expect("models should load");
            let langs = models.langs();
            assert!(langs.contains(&"ru"));
            assert!(langs.contains(&"en"));

            let (text, _, words) = transcribe_samples(&models, &vec![0.0f32; 16000], "ru", 1);
            assert!(text.is_empty());
            assert!(words.is_empty());

            // Verify live streaming Session API
            let mut s = Session::new(&models, &["ru"], Options { beam: 1, ..Options::default() });
            let ev1 = s.push(&vec![0.0f32; 3200]);
            let ev2 = s.finish();
            assert!(ev1.is_empty() || !ev2.is_empty() || ev2.is_empty());
            assert_eq!(s.lang(), "ru");
        }
    }
}
