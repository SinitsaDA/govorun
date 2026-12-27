use crate::engine::TinyAsrEngine;
use crate::settings::{app_data_dir, atomic_write};
use chrono::{DateTime, Utc};
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;
use url::Url;
use uuid::Uuid;

const PINNED_TINYASR_COMMIT: &str = "27a9038d667b49350b529dfcadb45c210f98be75";
const ALLOWED_DOWNLOAD_HOSTS: &[&str] = &[
    "raw.githubusercontent.com",
    "github.com",
    "api.github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];
const MAX_TEXT_BYTES: usize = 2 * 1024 * 1024; // 2 MB cap for GitHub API JSON
const MAX_DOWNLOAD_BYTES: u64 = 150 * 1024 * 1024; // 150 MB cap for compressed archive
const MAX_UNPACKED_BYTES: u64 = 220 * 1024 * 1024; // 220 MB cap against gzip bombs

pub fn current_app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Compares dotted semantic versions like `"2.2.4"` vs `"2.2.1"`.
pub fn is_newer_version(remote: &str, current: &str) -> bool {
    let parse_parts = |s: &str| -> Option<(Vec<u32>, Option<&str>)> {
        let clean = s
            .trim()
            .strip_prefix('v')
            .or_else(|| s.trim().strip_prefix('V'))
            .unwrap_or_else(|| s.trim());
        if clean.is_empty() {
            return None;
        }
        let (core, pre) = match clean.split_once('-') {
            Some((c, p)) => (c, if p.is_empty() { None } else { Some(p) }),
            None => (clean, None),
        };
        let mut nums = Vec::new();
        for seg in core.split('.') {
            let n = seg.parse::<u32>().ok()?;
            nums.push(n);
        }
        Some((nums, pre))
    };
    let (Some((r, r_pre)), Some((c, c_pre))) = (parse_parts(remote), parse_parts(current)) else {
        return false;
    };
    let len = r.len().max(c.len());
    for i in 0..len {
        let rv = *r.get(i).unwrap_or(&0);
        let cv = *c.get(i).unwrap_or(&0);
        if rv != cv {
            return rv > cv;
        }
    }
    r_pre.is_none() && c_pre.is_some()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteAppRelease {
    pub tag: String,
    pub version: String,
    pub html_url: String,
    pub setup_url: Option<String>,
}

impl RemoteAppRelease {
    pub fn is_update_available(&self) -> bool {
        is_newer_version(&self.version, current_app_version())
    }
}

#[derive(Debug, Deserialize)]
struct GitHubReleaseItem {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GitHubReleaseAsset>,
}

#[derive(Debug, Deserialize)]
struct GitHubReleaseAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteTinyAsrModel {
    pub id: String,
    pub file_name: String,
    pub unpacked_name: String,
    pub size_bytes: u64,
    pub sha: String,
    pub download_url: String,
}

impl RemoteTinyAsrModel {
    pub fn human_size(&self) -> String {
        let mb = self.size_bytes as f64 / (1024.0 * 1024.0);
        format!("{mb:.1} МБ")
    }

    pub fn human_description(&self) -> &str {
        match self.id.as_str() {
            "am" => "Амхарский (አማርኛ)",
            "ar" => "Арабский (العربية, 12 диалектов)",
            "be" => "Белорусский (Беларуская)",
            "bg-sr-hr-bs-sl-mk" => {
                "Български, Српски, Hrvatski, Bosanski, Slovenščina, Македонски"
            }
            "bn" => "Бенгальский (বাংলা)",
            "el" => "Греческий (Ελληνικά)",
            "en-es-it-pt" => "English, Español, Italiano, Português",
            "en-fa" => "English, Персидский (فارسی)",
            "en-km" => "English, Кхмерский (ខ្មែរ)",
            "en-ru-uk" => "Русский, English, Українська",
            "fa" => "Персидский (فارسی)",
            "fr-de" => "Français, Deutsch",
            "gu-bn-pa-si-or-as" => {
                "Гуджарати, Бенгальский, Пенджаби, Сингальский, Ория, Ассамский"
            }
            "he" => "Иврит (עברית)",
            "hi-mr-ur" => "Хинди, Маратхи, Урду",
            "hu-fi-et" => "Magyar, Suomi, Eesti",
            "id-ms" => "Индонезийский, Малайский",
            "ja" => "Японский (日本語: кандзи, хирагана, катакана)",
            "ka-hy" => "Грузинский (ქართული), Армянский (Հայերեն)",
            "kk-ky" => "Казахский (Қазақша), Киргизский (Кыргызча)",
            "ko" => "Корейский (한국어)",
            "ku" => "Курдский (Курманджи, Сорани)",
            "lt-lv" => "Lietuvių, Latviešu",
            "mn" => "Монгольский (Монгол)",
            "my" => "Бирманский (မြန်မာ)",
            "nl-sv-no-da-is-af" => {
                "Nederlands, Svenska, Norsk, Dansk, Íslenska, Afrikaans"
            }
            "pl-cs-sk" => "Polski, Čeština, Slovenčina",
            "ro-sq" => "Română, Shqip",
            "ta-te-kn-ml" => "Тамильский, Телугу, Каннада, Малаялам",
            "tg" => "Таджикский (Тоҷикӣ)",
            "th-lo" => "Тайский (ไทย), Лаосский (ລາວ)",
            "tk" => "Туркменский (Türkmençe)",
            "tr-az" => "Türkçe, Azərbaycanca",
            "tt-ba" => "Татарский (Татарча), Башкирский (Башҡортса)",
            "uz" => "Узбекский (латиница и кириллица), English",
            "vi" => "Вьетнамский (Tiếng Việt)",
            "yue" => "Кантонский (粵語)",
            "zh" => "Китайский (中文: упрощённый и традиционный)",
            _ => &self.id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledModelInfo {
    pub id: String,
    pub unpacked_name: String,
    pub sha: Option<String>,
    pub updated_at: DateTime<Utc>,
    pub is_bundled_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TinyAsrBuildInfo {
    pub tinyasr_commit: String,
    pub tinyasr_date: String,
    pub bundled_model_sha: Option<String>,
    pub bundled_vad_sha: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteEngineStatus {
    pub latest_commit: String,
    pub latest_date: String,
    pub latest_message: String,
    pub built_commit: Option<String>,
}

impl RemoteEngineStatus {
    pub fn has_engine_update(&self) -> bool {
        let Some(built) = self.built_commit.as_deref() else {
            return false;
        };
        if built.is_empty() || built == "unknown" {
            return false;
        }
        !self.latest_commit.starts_with(built) && !built.starts_with(&self.latest_commit)
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct LocalModelsManifest {
    #[serde(default)]
    models: BTreeMap<String, InstalledModelInfo>,
    #[serde(default)]
    vad_sha: Option<String>,
    #[serde(default)]
    last_checked_at: Option<DateTime<Utc>>,
    #[serde(default)]
    cached_remote_models: Vec<RemoteTinyAsrModel>,
    #[serde(default)]
    cached_remote_vad: Option<RemoteTinyAsrModel>,
    #[serde(default)]
    cached_app_release: Option<RemoteAppRelease>,
}

#[derive(Debug, Deserialize)]
struct GitHubContentItem {
    name: String,
    size: Option<u64>,
    sha: String,
    download_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CheckUpdatesOutcome {
    pub remote_models: Vec<RemoteTinyAsrModel>,
    pub remote_vad: Option<RemoteTinyAsrModel>,
    pub engine_status: Option<RemoteEngineStatus>,
    pub app_release: Option<RemoteAppRelease>,
}

pub struct ModelManager {
    pub models_dir: PathBuf,
    manifest_path: PathBuf,
    pub build_info: Option<TinyAsrBuildInfo>,
    pub installed_models: BTreeMap<String, InstalledModelInfo>,
    pub installed_vad_sha: Option<String>,
    pub last_checked_at: Option<DateTime<Utc>>,
    pub remote_models: Vec<RemoteTinyAsrModel>,
    pub remote_vad: Option<RemoteTinyAsrModel>,
    pub engine_status: Option<RemoteEngineStatus>,
    pub latest_app_release: Option<RemoteAppRelease>,
}

impl ModelManager {
    pub fn new() -> Self {
        let models_dir = app_data_dir().join("Models");
        let _ = fs::create_dir_all(&models_dir);
        let manifest_path = models_dir.join("manifest.json");
        let build_info = Self::load_build_info();

        let mut mgr = Self {
            models_dir,
            manifest_path,
            build_info,
            installed_models: BTreeMap::new(),
            installed_vad_sha: None,
            last_checked_at: None,
            remote_models: Vec::new(),
            remote_vad: None,
            engine_status: None,
            latest_app_release: None,
        };
        mgr.load_manifest();
        mgr.sync_bundled_defaults();
        mgr
    }

    pub fn is_allowed_download_url(raw: &str) -> bool {
        let Ok(url) = Url::parse(raw) else {
            return false;
        };
        if url.scheme() != "https" {
            return false;
        }
        let Some(host) = url.host_str() else {
            return false;
        };
        let host_lower = host.to_ascii_lowercase();
        ALLOWED_DOWNLOAD_HOSTS.iter().any(|&h| h == host_lower)
    }

    pub fn is_valid_model_id(id: &str) -> bool {
        if id.is_empty() || id.len() > 48 {
            return false;
        }
        let mut chars = id.chars();
        let Some(first) = chars.next() else {
            return false;
        };
        if !first.is_ascii_lowercase() && !first.is_ascii_digit() {
            return false;
        }
        chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
    }

    pub fn is_valid_sha_hex(sha: &str) -> bool {
        sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit())
    }

    fn safe_path_inside_models_dir(&self, file_name: &str) -> Option<PathBuf> {
        if file_name.is_empty()
            || file_name.contains('/')
            || file_name.contains('\\')
            || file_name.contains("..")
        {
            return None;
        }
        Some(self.models_dir.join(file_name))
    }

    fn fallback_dirs() -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(parent) = exe.parent() {
                dirs.push(parent.join("Models"));
                dirs.push(parent.to_path_buf());
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            dirs.push(cwd.join("vendor").join("models"));
            if let Some(parent) = cwd.parent() {
                dirs.push(parent.join("vendor").join("models"));
            }
        }
        dirs
    }

    fn load_build_info() -> Option<TinyAsrBuildInfo> {
        let mut candidates = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(parent) = exe.parent() {
                candidates.push(parent.join("TinyASRBuildInfo.json"));
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            candidates.push(cwd.join("TinyASRBuildInfo.json"));
        }
        for path in candidates {
            if let Ok(text) = fs::read_to_string(&path) {
                if let Ok(info) = serde_json::from_str::<TinyAsrBuildInfo>(&text) {
                    return Some(info);
                }
            }
        }
        None
    }

    fn load_manifest(&mut self) {
        let Ok(text) = fs::read_to_string(&self.manifest_path) else {
            return;
        };
        let Ok(manifest) = serde_json::from_str::<LocalModelsManifest>(&text) else {
            return;
        };
        self.installed_models = manifest
            .models
            .into_iter()
            .filter(|(k, _)| Self::is_valid_model_id(k))
            .collect();
        self.installed_vad_sha = manifest.vad_sha;
        self.last_checked_at = manifest.last_checked_at;
        self.remote_models = manifest.cached_remote_models;
        self.remote_vad = manifest.cached_remote_vad;
        self.latest_app_release = manifest
            .cached_app_release
            .filter(|r| r.is_update_available());
    }

    pub fn save_manifest(&self) {
        let manifest = LocalModelsManifest {
            models: self.installed_models.clone(),
            vad_sha: self.installed_vad_sha.clone(),
            last_checked_at: self.last_checked_at,
            cached_remote_models: self.remote_models.clone(),
            cached_remote_vad: self.remote_vad.clone(),
            cached_app_release: self.latest_app_release.clone(),
        };
        if let Ok(json) = serde_json::to_string_pretty(&manifest) {
            let _ = atomic_write(&self.manifest_path, json.as_bytes());
        }
    }

    pub fn sync_bundled_defaults(&mut self) {
        let mut changed = false;

        // Prune manifest entries for downloaded models whose files no longer exist
        let missing_ids: Vec<String> = self
            .installed_models
            .iter()
            .filter(|(_, info)| {
                !info.is_bundled_only && !self.models_dir.join(&info.unpacked_name).is_file()
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in missing_ids {
            self.installed_models.remove(&id);
            changed = true;
        }

        let user_default = self.models_dir.join("en-ru-uk.tzf").is_file();
        if !user_default && self.resolve_model_file("en-ru-uk").is_some() {
            let bundled_sha = self
                .build_info
                .as_ref()
                .and_then(|b| b.bundled_model_sha.clone());
            let needs_update = match self.installed_models.get("en-ru-uk") {
                None => true,
                Some(prev) => prev.is_bundled_only && prev.sha != bundled_sha,
            };
            if needs_update {
                self.installed_models.insert(
                    "en-ru-uk".into(),
                    InstalledModelInfo {
                        id: "en-ru-uk".into(),
                        unpacked_name: "en-ru-uk.tzf".into(),
                        sha: bundled_sha,
                        updated_at: Utc::now(),
                        is_bundled_only: true,
                    },
                );
                changed = true;
            }
        }

        if !self.models_dir.join("silero_vad.onnx").is_file() {
            let bundled_vad = self
                .build_info
                .as_ref()
                .and_then(|b| b.bundled_vad_sha.clone());
            if bundled_vad.is_some() && self.installed_vad_sha != bundled_vad {
                self.installed_vad_sha = bundled_vad;
                changed = true;
            }
        }

        if let Ok(entries) = fs::read_dir(&self.models_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("tzf") {
                    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                        if Self::is_valid_model_id(stem) {
                            let needs_insert = match self.installed_models.get(stem) {
                                None => true,
                                Some(prev) => prev.is_bundled_only,
                            };
                            if needs_insert {
                                self.installed_models.insert(
                                    stem.to_string(),
                                    InstalledModelInfo {
                                        id: stem.to_string(),
                                        unpacked_name: format!("{stem}.tzf"),
                                        sha: None,
                                        updated_at: Utc::now(),
                                        is_bundled_only: false,
                                    },
                                );
                                changed = true;
                            }
                        }
                    }
                }
            }
        }

        if changed {
            self.save_manifest();
        }
    }

    pub fn resolve_model_file(&self, model_id: &str) -> Option<PathBuf> {
        if !Self::is_valid_model_id(model_id) {
            return None;
        }
        let file_name = format!("{model_id}.tzf");
        if let Some(user_file) = self.safe_path_inside_models_dir(&file_name) {
            if user_file.is_file() {
                return Some(user_file);
            }
        }
        for dir in Self::fallback_dirs() {
            let candidate = dir.join(&file_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        None
    }

    pub fn resolve_vad_file(&self) -> Option<PathBuf> {
        if let Some(user_file) = self.safe_path_inside_models_dir("silero_vad.onnx") {
            if user_file.is_file() {
                return Some(user_file);
            }
        }
        for dir in Self::fallback_dirs() {
            let candidate = dir.join("silero_vad.onnx");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        None
    }

    pub fn has_update_for(&self, model_id: &str) -> bool {
        let Some(remote) = self.remote_models.iter().find(|m| m.id == model_id) else {
            return false;
        };
        let Some(local) = self.installed_models.get(model_id) else {
            return false;
        };
        let Some(local_sha) = local.sha.as_deref() else {
            return false;
        };
        !local_sha.is_empty() && !remote.sha.eq_ignore_ascii_case(local_sha)
    }

    pub fn has_vad_update(&self) -> bool {
        let Some(remote) = &self.remote_vad else {
            return false;
        };
        let Some(local_sha) = self.installed_vad_sha.as_deref() else {
            return false;
        };
        !local_sha.is_empty() && !remote.sha.eq_ignore_ascii_case(local_sha)
    }

    pub fn has_model_or_vad_update(&self) -> bool {
        if self.has_vad_update() {
            return true;
        }
        self.installed_models
            .keys()
            .any(|id| self.has_update_for(id))
    }

    pub fn has_any_update(&self) -> bool {
        if self
            .latest_app_release
            .as_ref()
            .is_some_and(|r| r.is_update_available())
        {
            return true;
        }
        self.has_model_or_vad_update()
    }

    pub fn should_auto_check(&self) -> bool {
        match self.last_checked_at {
            None => true,
            Some(last) => (Utc::now() - last).num_seconds() > 60 * 60 * 24,
        }
    }

    pub fn apply_check_outcome(&mut self, outcome: CheckUpdatesOutcome) {
        self.remote_models = outcome.remote_models;
        self.remote_vad = outcome.remote_vad;
        self.engine_status = outcome.engine_status;
        if outcome.app_release.is_some() {
            self.latest_app_release = outcome.app_release;
        }
        self.last_checked_at = Some(Utc::now());
        self.save_manifest();
    }

    pub fn mark_installed(&mut self, model: &RemoteTinyAsrModel) {
        if model.id == "silero_vad" {
            self.installed_vad_sha = Some(model.sha.clone());
        } else {
            self.installed_models.insert(
                model.id.clone(),
                InstalledModelInfo {
                    id: model.id.clone(),
                    unpacked_name: model.unpacked_name.clone(),
                    sha: Some(model.sha.clone()),
                    updated_at: Utc::now(),
                    is_bundled_only: false,
                },
            );
        }
        self.save_manifest();
    }

    pub fn remove_downloaded_model(&mut self, model_id: &str) {
        if !Self::is_valid_model_id(model_id) {
            return;
        }
        if let Some(path) = self.safe_path_inside_models_dir(&format!("{model_id}.tzf")) {
            let _ = fs::remove_file(path);
        }
        self.installed_models.remove(model_id);
        self.sync_bundled_defaults();
        self.save_manifest();
    }

    fn build_https_agent(connect_secs: u64, total_secs: u64) -> Result<ureq::Agent, String> {
        let connector = native_tls::TlsConnector::new()
            .map_err(|e| format!("Не удалось инициализировать HTTPS (TLS): {e}"))?;
        let ua = format!("Govorun/{} (Windows)", current_app_version());
        Ok(ureq::AgentBuilder::new()
            .tls_connector(std::sync::Arc::new(connector))
            .redirects(0)
            .timeout_connect(Duration::from_secs(connect_secs))
            .timeout(Duration::from_secs(total_secs))
            .user_agent(&ua)
            .build())
    }

    fn get_with_checked_redirects(agent: &ureq::Agent, initial_url: &str) -> Result<ureq::Response, String> {
        let mut current = initial_url.to_string();
        for _ in 0..6 {
            if !Self::is_allowed_download_url(&current) {
                return Err(format!(
                    "Заблокирован переход на недоверенный адрес: {current}"
                ));
            }
            let resp = agent
                .get(&current)
                .call()
                .map_err(|e| format!("Ошибка сетевого запроса: {e}"))?;
            let status = resp.status();
            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                let loc = resp
                    .header("Location")
                    .ok_or_else(|| "Пустой адрес перенаправления".to_string())?;
                let next_url = Url::parse(&current)
                    .and_then(|base| base.join(loc))
                    .map_err(|e| format!("Некорректный URL редиректа: {e}"))?
                    .to_string();
                current = next_url;
                continue;
            }
            if !(200..300).contains(&status) {
                return Err(format!("Сервер вернул код HTTP {status}"));
            }
            return Ok(resp);
        }
        Err("Слишком много перенаправлений".into())
    }

    fn read_response_text_limited(resp: ureq::Response) -> Result<String, String> {
        let mut buf = Vec::new();
        resp.into_reader()
            .take((MAX_TEXT_BYTES + 1) as u64)
            .read_to_end(&mut buf)
            .map_err(|e| format!("Ошибка чтения ответа GitHub: {e}"))?;
        if buf.len() > MAX_TEXT_BYTES {
            return Err("Ответ GitHub превышает лимит безопасности.".into());
        }
        String::from_utf8(buf).map_err(|e| format!("Некорректная кодировка UTF-8: {e}"))
    }

    /// Blocking network check (call from a background thread).
    pub fn fetch_updates_blocking(
        built_commit: Option<String>,
    ) -> Result<CheckUpdatesOutcome, String> {
        let agent = Self::build_https_agent(10, 20)?;

        // Pin catalog to the ABI v9 commit compiled into this binary (never poll ABI v10 HEAD)
        let pinned_ref = built_commit
            .as_deref()
            .filter(|s| s.len() >= 7 && *s != "unknown")
            .unwrap_or(PINNED_TINYASR_COMMIT);
        let models_url =
            format!("https://api.github.com/repos/dkaraush/tinyasr/contents/models?ref={pinned_ref}");
        let resp = Self::get_with_checked_redirects(&agent, &models_url)
            .map_err(|e| format!("Не удалось получить список моделей с GitHub: {e}"))?;
        let models_text = Self::read_response_text_limited(resp)?;

        let items: Vec<GitHubContentItem> = serde_json::from_str(&models_text)
            .map_err(|e| format!("Некорректный ответ GitHub API: {e}"))?;

        let mut parsed_models = Vec::new();
        let mut found_vad = None;

        for item in items {
            let Some(url_str) = item.download_url else {
                continue;
            };
            if !Self::is_allowed_download_url(&url_str) || !Self::is_valid_sha_hex(&item.sha) {
                continue;
            }
            if item.name == "silero_vad.onnx.gz" {
                found_vad = Some(RemoteTinyAsrModel {
                    id: "silero_vad".into(),
                    file_name: "silero_vad.onnx.gz".into(),
                    unpacked_name: "silero_vad.onnx".into(),
                    size_bytes: item.size.unwrap_or(0),
                    sha: item.sha,
                    download_url: url_str,
                });
            } else if let Some(id) = item.name.strip_suffix(".tzf.gz") {
                if !Self::is_valid_model_id(id) {
                    continue;
                }
                parsed_models.push(RemoteTinyAsrModel {
                    id: id.to_string(),
                    file_name: format!("{id}.tzf.gz"),
                    unpacked_name: format!("{id}.tzf"),
                    size_bytes: item.size.unwrap_or(0),
                    sha: item.sha,
                    download_url: url_str,
                });
            }
        }

        parsed_models.sort_by(|a, b| {
            if a.id == "en-ru-uk" {
                std::cmp::Ordering::Less
            } else if b.id == "en-ru-uk" {
                std::cmp::Ordering::Greater
            } else {
                a.id.cmp(&b.id)
            }
        });

        // Do not poll dkaraush/tinyasr/commits?per_page=1 (avoids false ABI v10 warnings and saves API quota)
        let engine_status = None;

        // Support BOTH windows-v* and unified v* release tags across up to 50 releases
        let app_release = Self::get_with_checked_redirects(
            &agent,
            "https://api.github.com/repos/SinitsaDA/govorun/releases?per_page=50",
        )
        .ok()
        .and_then(|r| Self::read_response_text_limited(r).ok())
        .and_then(|t| serde_json::from_str::<Vec<GitHubReleaseItem>>(&t).ok())
        .and_then(|releases| {
            releases
                .into_iter()
                .filter(|r| !r.draft && !r.prerelease)
                .filter_map(|r| {
                    let ver = r
                        .tag_name
                        .strip_prefix("windows-v")
                        .or_else(|| r.tag_name.strip_prefix('v'))?
                        .to_string();
                    if !Self::is_allowed_download_url(&r.html_url) {
                        return None;
                    }
                    let setup_url = r
                        .assets
                        .into_iter()
                        .find(|a| a.name.ends_with("-Setup.exe"))
                        .map(|a| a.browser_download_url)
                        .filter(|u| Self::is_allowed_download_url(u))?;
                    Some(RemoteAppRelease {
                        tag: r.tag_name,
                        version: ver,
                        html_url: r.html_url,
                        setup_url: Some(setup_url),
                    })
                })
                .max_by(|a, b| {
                    if is_newer_version(&a.version, &b.version) {
                        std::cmp::Ordering::Greater
                    } else if is_newer_version(&b.version, &a.version) {
                        std::cmp::Ordering::Less
                    } else {
                        std::cmp::Ordering::Equal
                    }
                })
        });

        Ok(CheckUpdatesOutcome {
            remote_models: parsed_models,
            remote_vad: found_vad,
            engine_status,
            app_release,
        })
    }

    /// Blocking verified download + SHA-1 check + gzip limit unpack + compatibility check + atomic install.
    pub fn download_and_install_blocking(
        model: &RemoteTinyAsrModel,
        models_dir: &Path,
        validation_asr: Option<PathBuf>,
        validation_vad: Option<PathBuf>,
        on_progress: impl Fn(f32),
    ) -> Result<(), String> {
        if !Self::is_valid_model_id(&model.id) || !Self::is_valid_sha_hex(&model.sha) {
            return Err("Некорректный идентификатор или SHA модели.".into());
        }
        if model.unpacked_name.contains('/')
            || model.unpacked_name.contains('\\')
            || model.unpacked_name.contains("..")
        {
            return Err("Некорректное имя файла модели.".into());
        }
        if !Self::is_allowed_download_url(&model.download_url) {
            return Err(
                "Заблокирована загрузка с недоверенного адреса (разрешены только HTTPS-хосты GitHub)."
                    .into(),
            );
        }

        fs::create_dir_all(models_dir)
            .map_err(|e| format!("Не удалось создать папку моделей: {e}"))?;

        let tmp_dir = std::env::temp_dir().join(format!("Govorun-dl-{}", Uuid::new_v4().simple()));
        fs::create_dir_all(&tmp_dir)
            .map_err(|e| format!("Не удалось создать временную папку: {e}"))?;
        struct Cleanup(PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let _cleanup = Cleanup(tmp_dir.clone());

        let gz_path = tmp_dir.join(&model.file_name);
        let unpacked_path = tmp_dir.join(&model.unpacked_name);

        on_progress(0.05);

        let agent = Self::build_https_agent(15, 180)?;

        let resp = Self::get_with_checked_redirects(&agent, &model.download_url)
            .map_err(|e| format!("Ошибка скачивания модели: {e}"))?;

        let content_len = resp
            .header("Content-Length")
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0);
        if content_len > MAX_DOWNLOAD_BYTES {
            return Err("Размер файла модели превышает допустимый предел безопасности (150 МБ).".into());
        }
        let total = if content_len > 0 {
            content_len
        } else {
            model.size_bytes.max(1)
        };

        let mut reader = resp.into_reader();
        let mut gz_file =
            File::create(&gz_path).map_err(|e| format!("Не удалось создать файл загрузки: {e}"))?;
        let mut buf = [0u8; 65_536];
        let mut received: u64 = 0;
        let mut last_reported = 0.0f32;
        loop {
            let n = reader
                .read(&mut buf)
                .map_err(|e| format!("Ошибка чтения потока загрузки: {e}"))?;
            if n == 0 {
                break;
            }
            received += n as u64;
            if received > MAX_DOWNLOAD_BYTES {
                return Err("Размер скачанного архива превысил предел 150 МБ.".into());
            }
            gz_file
                .write_all(&buf[..n])
                .map_err(|e| format!("Ошибка записи на диск: {e}"))?;
            let p = ((received as f64 / total as f64) * 0.75).min(0.75) as f32 + 0.05;
            if p - last_reported >= 0.02 {
                last_reported = p;
                on_progress(p);
            }
        }
        gz_file.flush().ok();
        drop(gz_file);

        on_progress(0.82);

        // Verify Git blob SHA-1: sha1("blob <size>\0" + bytes)
        let actual_sha = compute_git_blob_sha1(&gz_path)
            .map_err(|e| format!("Не удалось вычислить SHA-1 файла: {e}"))?;
        if !actual_sha.eq_ignore_ascii_case(&model.sha) {
            return Err(
                "Проверка целостности (Git blob SHA-1) не пройдена — загрузка отменена.".into(),
            );
        }

        on_progress(0.86);

        // Gunzip with strict decompressed size cap (220 MB anti-gzip-bomb)
        gunzip_with_limit(&gz_path, &unpacked_path, MAX_UNPACKED_BYTES)?;
        on_progress(0.92);

        // Validate compatibility with compiled tinyasr before installing
        if model.id == "silero_vad" {
            if let Some(asr_path) = validation_asr {
                TinyAsrEngine::validate_pair(&asr_path, &unpacked_path).map_err(|r| {
                    format!(
                        "Модель Silero VAD несовместима с текущей версией движка tinyasr ({r})."
                    )
                })?;
            }
        } else if let Some(vad_path) = validation_vad {
            TinyAsrEngine::validate_pair(&unpacked_path, &vad_path).map_err(|r| {
                format!("Модель несовместима с текущей версией движка tinyasr ({r}).")
            })?;
        }

        let final_path = models_dir.join(&model.unpacked_name);
        let stage_path = models_dir.join(format!(
            "{}.tmp.{}",
            model.unpacked_name,
            Uuid::new_v4().simple()
        ));
        if let Err(e) = fs::copy(&unpacked_path, &stage_path) {
            let _ = fs::remove_file(&stage_path);
            return Err(format!("Не удалось скопировать модель: {e}"));
        }
        if let Err(_) = fs::rename(&stage_path, &final_path) {
            let _ = fs::remove_file(&final_path);
            if let Err(e2) = fs::rename(&stage_path, &final_path) {
                let _ = fs::remove_file(&stage_path);
                return Err(format!("Не удалось заменить файл модели: {e2}"));
            }
        }

        on_progress(1.0);
        Ok(())
    }
}

pub fn compute_git_blob_sha1(path: &Path) -> std::io::Result<String> {
    let meta = fs::metadata(path)?;
    let size = meta.len();
    let mut hasher = Sha1::new();
    hasher.update(format!("blob {size}\0").as_bytes());
    let mut f = File::open(path)?;
    let mut buf = [0u8; 65_536];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn gunzip_with_limit(gz_path: &Path, dest_path: &Path, max_bytes: u64) -> Result<(), String> {
    let input = File::open(gz_path).map_err(|e| format!("Не удалось открыть архив: {e}"))?;
    let mut decoder = GzDecoder::new(input);
    let mut out = File::create(dest_path)
        .map_err(|e| format!("Не удалось создать распакованный файл: {e}"))?;
    let mut buf = [0u8; 65_536];
    let mut total: u64 = 0;
    loop {
        let n = decoder
            .read(&mut buf)
            .map_err(|e| format!("Не удалось распаковать архив модели (.gz): {e}"))?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > max_bytes {
            return Err(
                "Размер распакованного файла превышает лимит безопасности (220 МБ).".into(),
            );
        }
        out.write_all(&buf[..n])
            .map_err(|e| format!("Ошибка записи распакованной модели: {e}"))?;
    }
    out.flush().ok();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_hosts_and_ids() {
        assert!(ModelManager::is_allowed_download_url(
            "https://raw.githubusercontent.com/dkaraush/tinyasr/main/models/en-ru-uk.tzf.gz"
        ));
        assert!(ModelManager::is_allowed_download_url(
            "https://release-assets.githubusercontent.com/test/Govorun-Setup.exe"
        ));
        assert!(!ModelManager::is_allowed_download_url(
            "http://raw.githubusercontent.com/dkaraush/tinyasr/main/models/en-ru-uk.tzf.gz"
        ));
        assert!(!ModelManager::is_allowed_download_url(
            "https://evil.example.com/en-ru-uk.tzf.gz"
        ));
        assert!(ModelManager::is_valid_model_id("en-ru-uk"));
        assert!(!ModelManager::is_valid_model_id("../etc/passwd"));
        assert!(!ModelManager::is_valid_model_id("UPPER"));
    }

    #[test]
    fn computes_git_blob_sha1() {
        let p = std::env::temp_dir().join(format!("govorun-sha-test-{}.bin", Uuid::new_v4().simple()));
        fs::write(&p, b"hello\n").unwrap();
        let sha = compute_git_blob_sha1(&p).unwrap();
        let _ = fs::remove_file(&p);
        // `printf "hello\n" | git hash-object --stdin` == ce013625030ba8dba906f756967f9e9ca394464a
        assert_eq!(sha, "ce013625030ba8dba906f756967f9e9ca394464a");
    }

    #[test]
    fn compares_semver_strings() {
        assert!(is_newer_version("1.3.1", "1.3.0"));
        assert!(is_newer_version("2.0.0", "1.9.9"));
        assert!(is_newer_version("V2.2.4", "2.2.4-beta"));
        assert!(!is_newer_version("2.2.4-beta", "2.2.4"));
        assert!(!is_newer_version("2.foo.4", "2.2.1"));
        assert!(!is_newer_version("1.3.0", "1.3.0"));
        assert!(!is_newer_version("1.2.9", "1.3.0"));
    }

    #[test]
    fn builds_https_agent_with_tls_connector() {
        let agent = ModelManager::build_https_agent(5, 5);
        assert!(agent.is_ok(), "TLS connector must initialize cleanly");
    }
}
