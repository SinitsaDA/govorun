use crate::settings::app_data_dir;
use chrono::Local;
use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

const MAX_LOG_BYTES: u64 = 256 * 1024;
const MAX_RING_LINES: usize = 80;

struct LogState {
    path: PathBuf,
    recent: VecDeque<String>,
}

static LOGGER: OnceLock<Mutex<LogState>> = OnceLock::new();

fn state() -> &'static Mutex<LogState> {
    LOGGER.get_or_init(|| {
        let dir = app_data_dir();
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("govorun.log");
        // Rotate if log grew too large
        if let Ok(meta) = fs::metadata(&path) {
            if meta.len() > MAX_LOG_BYTES {
                let backup = dir.join("govorun.log.old");
                let _ = fs::remove_file(&backup);
                let _ = fs::rename(&path, &backup);
            }
        }
        Mutex::new(LogState {
            path,
            recent: VecDeque::with_capacity(MAX_RING_LINES),
        })
    })
}

pub fn log_path() -> PathBuf {
    state()
        .lock()
        .map(|s| s.path.clone())
        .unwrap_or_else(|_| app_data_dir().join("govorun.log"))
}

pub fn log(msg: impl AsRef<str>) {
    let ts = Local::now().format("%H:%M:%S%.3f");
    let line = format!("[{ts}] {}", msg.as_ref());
    if let Ok(mut st) = state().lock() {
        if st.recent.len() >= MAX_RING_LINES {
            st.recent.pop_front();
        }
        st.recent.push_back(line.clone());
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&st.path) {
            let _ = writeln!(f, "{line}");
        }
    }
}

pub fn recent_lines() -> Vec<String> {
    state()
        .lock()
        .map(|s| s.recent.iter().cloned().collect())
        .unwrap_or_default()
}
