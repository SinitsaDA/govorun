use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TriggerMode {
    Hold,
    Toggle,
}

impl Default for TriggerMode {
    fn default() -> Self {
        Self::Hold
    }
}

impl TriggerMode {
    pub fn title(self) -> &'static str {
        match self {
            Self::Hold => "Удержание",
            Self::Toggle => "Нажатие (вкл/выкл)",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Hold => "Держите клавишу, пока говорите. Отпустите — текст вставится.",
            Self::Toggle => "Нажмите один раз, чтобы начать, и ещё раз — чтобы остановить.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HudPosition {
    Top,
    Bottom,
    Off,
}

impl Default for HudPosition {
    fn default() -> Self {
        Self::Top
    }
}

impl HudPosition {
    pub fn all() -> &'static [Self] {
        &[Self::Top, Self::Bottom, Self::Off]
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Top => "Сверху",
            Self::Bottom => "Снизу",
            Self::Off => "Выкл.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HudAnimationStyle {
    DotScope,
    Flow,
    Aurora,
    Spectrum,
    Pulse,
    Dots,
}

impl Default for HudAnimationStyle {
    fn default() -> Self {
        Self::DotScope
    }
}

impl HudAnimationStyle {
    pub fn all() -> &'static [Self] {
        &[
            Self::DotScope,
            Self::Flow,
            Self::Aurora,
            Self::Spectrum,
            Self::Pulse,
            Self::Dots,
        ]
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::DotScope => "Осциллограф (Dictator)",
            Self::Flow => "Поток",
            Self::Aurora => "Аврора",
            Self::Spectrum => "Спектр",
            Self::Pulse => "Пульс",
            Self::Dots => "Волна",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::DotScope => "Матрица светящихся точек 43×9 с послесвечением",
            Self::Flow => "Шёлковая волна",
            Self::Aurora => "Сияние по краю",
            Self::Spectrum => "Тонкий эквалайзер",
            Self::Pulse => "Светящийся пульс",
            Self::Dots => "Скользящий световой луч",
        }
    }
}

/// Windows Virtual-Key based hotkey specification.
/// Supports both single modifier keys (e.g. Right Alt = VK_RMENU 0xA5, Right Ctrl = VK_RCONTROL 0xA3)
/// and key combinations (e.g. Ctrl + Shift + Space).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotkeySpec {
    pub vk_code: u32,
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub alt: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub win: bool,
    #[serde(default)]
    pub is_modifier_only: bool,
}

impl Default for HotkeySpec {
    fn default() -> Self {
        Self::right_alt()
    }
}

impl HotkeySpec {
    pub const VK_RMENU: u32 = 0xA5; // Right Alt (AltGr)
    pub const VK_LMENU: u32 = 0xA4; // Left Alt
    pub const VK_RCONTROL: u32 = 0xA3; // Right Ctrl
    pub const VK_LCONTROL: u32 = 0xA2; // Left Ctrl
    pub const VK_RSHIFT: u32 = 0xA1;
    pub const VK_LSHIFT: u32 = 0xA0;
    pub const VK_LWIN: u32 = 0x5B;
    pub const VK_RWIN: u32 = 0x5C;
    pub const VK_SPACE: u32 = 0x20;
    pub const VK_CAPITAL: u32 = 0x14;
    pub const VK_PAUSE: u32 = 0x13;
    pub const VK_SCROLL: u32 = 0x91;

    pub fn right_alt() -> Self {
        Self {
            vk_code: Self::VK_RMENU,
            ctrl: false,
            alt: false,
            shift: false,
            win: false,
            is_modifier_only: true,
        }
    }

    pub fn right_ctrl() -> Self {
        Self {
            vk_code: Self::VK_RCONTROL,
            ctrl: false,
            alt: false,
            shift: false,
            win: false,
            is_modifier_only: true,
        }
    }

    pub fn ctrl_shift_space() -> Self {
        Self {
            vk_code: Self::VK_SPACE,
            ctrl: true,
            alt: false,
            shift: true,
            win: false,
            is_modifier_only: false,
        }
    }

    pub fn alt_space() -> Self {
        Self {
            vk_code: Self::VK_SPACE,
            ctrl: false,
            alt: true,
            shift: false,
            win: false,
            is_modifier_only: false,
        }
    }

    pub fn f9() -> Self {
        Self {
            vk_code: 0x78, // VK_F9
            ctrl: false,
            alt: false,
            shift: false,
            win: false,
            is_modifier_only: false,
        }
    }

    pub fn presets() -> Vec<(&'static str, Self)> {
        vec![
            ("Правый Alt", Self::right_alt()),
            ("Правый Ctrl", Self::right_ctrl()),
            ("Alt + A", Self {
                vk_code: 0x41,
                ctrl: false,
                alt: true,
                shift: false,
                win: false,
                is_modifier_only: false,
            }),
            ("Ctrl + Shift + Пробел", Self::ctrl_shift_space()),
            ("Alt + Пробел", Self::alt_space()),
            ("F9", Self::f9()),
        ]
    }

    /// Key list for the manual hotkey builder in Settings: `(label, vk_code, is_modifier_only)`.
    pub fn manual_key_choices() -> Vec<(String, u32, bool)> {
        let mut list: Vec<(String, u32, bool)> = vec![
            ("Правый Ctrl (одна клавиша)".into(), Self::VK_RCONTROL, true),
            ("Правый Alt (одна клавиша)".into(), Self::VK_RMENU, true),
            ("Левый Ctrl (одна клавиша)".into(), Self::VK_LCONTROL, true),
            ("Левый Alt (одна клавиша)".into(), Self::VK_LMENU, true),
            ("Правый Shift (одна клавиша)".into(), Self::VK_RSHIFT, true),
            ("Левый Shift (одна клавиша)".into(), Self::VK_LSHIFT, true),
            ("Пробел".into(), Self::VK_SPACE, false),
            ("~ / Ё".into(), 0xC0, false),
            ("Caps Lock".into(), Self::VK_CAPITAL, false),
            ("Pause".into(), Self::VK_PAUSE, false),
            ("Scroll Lock".into(), Self::VK_SCROLL, false),
            ("Tab".into(), 0x09, false),
            ("Insert".into(), 0x2D, false),
            ("Delete".into(), 0x2E, false),
            ("Home".into(), 0x24, false),
            ("End".into(), 0x23, false),
            ("Page Up".into(), 0x21, false),
            ("Page Down".into(), 0x22, false),
        ];
        for vk in 0x41u32..=0x5Au32 {
            list.push((((vk as u8) as char).to_string(), vk, false));
        }
        for vk in 0x30u32..=0x39u32 {
            list.push((((vk as u8) as char).to_string(), vk, false));
        }
        for n in 1u32..=12u32 {
            list.push((format!("F{n}"), 0x70 + n - 1, false));
        }
        list
    }

    pub fn is_modifier_vk(vk: u32) -> bool {
        matches!(
            vk,
            Self::VK_LCONTROL
                | Self::VK_RCONTROL
                | Self::VK_LMENU
                | Self::VK_RMENU
                | Self::VK_LSHIFT
                | Self::VK_RSHIFT
                | Self::VK_LWIN
                | Self::VK_RWIN
        )
    }

    pub fn display_name(&self) -> String {
        if self.is_modifier_only {
            return vk_display_name(self.vk_code);
        }
        let mut parts = Vec::new();
        if self.ctrl {
            parts.push("Ctrl".to_string());
        }
        if self.alt {
            parts.push("Alt".to_string());
        }
        if self.shift {
            parts.push("Shift".to_string());
        }
        if self.win {
            parts.push("Win".to_string());
        }
        parts.push(vk_display_name(self.vk_code));
        parts.join(" + ")
    }

    pub fn short_badge(&self) -> String {
        if self.is_modifier_only {
            return match self.vk_code {
                Self::VK_RMENU => "RAlt".into(),
                Self::VK_LMENU => "LAlt".into(),
                Self::VK_RCONTROL => "RCtrl".into(),
                Self::VK_LCONTROL => "LCtrl".into(),
                Self::VK_RSHIFT => "RShift".into(),
                Self::VK_LSHIFT => "LShift".into(),
                Self::VK_LWIN => "LWin".into(),
                Self::VK_RWIN => "RWin".into(),
                _ => vk_display_name(self.vk_code),
            };
        }
        self.display_name()
    }
}

pub fn vk_display_name(vk: u32) -> String {
    match vk {
        0xA5 => "Правый Alt".into(),
        0xA4 => "Левый Alt".into(),
        0xA3 => "Правый Ctrl".into(),
        0xA2 => "Левый Ctrl".into(),
        0xA1 => "Правый Shift".into(),
        0xA0 => "Левый Shift".into(),
        0x5B => "Левый Win".into(),
        0x5C => "Правый Win".into(),
        0x20 => "Пробел".into(),
        0x14 => "Caps Lock".into(),
        0x13 => "Pause".into(),
        0x91 => "Scroll Lock".into(),
        0x09 => "Tab".into(),
        0x0D => "Enter".into(),
        0x08 => "Backspace".into(),
        0x2D => "Insert".into(),
        0x2E => "Delete".into(),
        0x24 => "Home".into(),
        0x23 => "End".into(),
        0x21 => "Page Up".into(),
        0x22 => "Page Down".into(),
        0xC0 => "~ / Ё".into(),
        0x30..=0x39 => ((vk as u8) as char).to_string(),
        0x41..=0x5A => ((vk as u8) as char).to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x70 + 1),
        0x60..=0x69 => format!("Num {}", vk - 0x60),
        _ => format!("VK 0x{vk:02X}"),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageChoice {
    pub code: String,
    pub title: String,
    pub short_title: String,
}

impl LanguageChoice {
    pub fn choices(available_langs: &[String]) -> Vec<Self> {
        let mut result = Vec::new();
        if available_langs.len() > 1 {
            result.push(Self {
                code: String::new(),
                title: format!("Авто ({})", available_langs.join(", ")),
                short_title: "Авто".into(),
            });
        }
        let has_ru = available_langs.iter().any(|l| l.eq_ignore_ascii_case("ru"));
        let has_en = available_langs.iter().any(|l| l.eq_ignore_ascii_case("en"));
        if has_ru && has_en && available_langs.len() > 2 {
            result.push(Self {
                code: "ru,en".into(),
                title: "Русский + English (автоопределение)".into(),
                short_title: "RU + EN".into(),
            });
        }
        for lang in available_langs {
            result.push(Self {
                code: lang.clone(),
                title: Self::display_name(lang),
                short_title: lang.to_uppercase(),
            });
        }
        if result.is_empty() {
            result.push(Self {
                code: "ru".into(),
                title: "Русский".into(),
                short_title: "RU".into(),
            });
        }
        result
    }

    pub fn display_name(code: &str) -> String {
        match code.to_lowercase().as_str() {
            "ru" => "Русский (быстрее всего)".into(),
            "en" => "English".into(),
            "uk" => "Українська".into(),
            "be" => "Беларуская (Белорусский)".into(),
            "bg" => "Български (Болгарский)".into(),
            "sr" => "Српски (Сербский, кириллица)".into(),
            "sr_latn" => "Srpski (Сербский, латиница)".into(),
            "hr" => "Hrvatski (Хорватский)".into(),
            "bs" => "Bosanski (Боснийский)".into(),
            "sl" => "Slovenščina (Словенский)".into(),
            "mk" => "Македонски (Македонский)".into(),
            "es" => "Español".into(),
            "it" => "Italiano".into(),
            "pt" => "Português".into(),
            "fr" => "Français".into(),
            "de" => "Deutsch".into(),
            "nl" => "Nederlands (Нидерландский)".into(),
            "sv" => "Svenska (Шведский)".into(),
            "no-bokmål" => "Norsk Bokmål (Норвежский)".into(),
            "no-nynorsk" => "Norsk Nynorsk (Новонорвежский)".into(),
            "da" => "Dansk (Датский)".into(),
            "is" => "Íslenska (Исландский)".into(),
            "af" => "Afrikaans (Африкаанс)".into(),
            "pl" => "Polski".into(),
            "cs" => "Čeština".into(),
            "sk" => "Slovenčina".into(),
            "hu" => "Magyar (Венгерский)".into(),
            "fi" => "Suomi (Финский)".into(),
            "et" => "Eesti (Эстонский)".into(),
            "lt" => "Lietuvių (Литовский)".into(),
            "lv" => "Latviešu (Латышский)".into(),
            "ro" => "Română (Румынский)".into(),
            "sq" => "Shqip (Албанский)".into(),
            "el" => "Ελληνικά (Греческий)".into(),
            "tr" => "Türkçe".into(),
            "az" => "Azərbaycanca".into(),
            "ka" => "ქართული (Грузинский)".into(),
            "hy" => "Հայերեն (Армянский)".into(),
            "kk" => "Қазақша (Казахский)".into(),
            "ky" => "Кыргызча (Киргизский)".into(),
            "tg" => "Тоҷикӣ (Таджикский)".into(),
            "tk" => "Türkmençe (Туркменский)".into(),
            "tt" => "Татарча (Татарский)".into(),
            "ba" => "Башҡортса (Башкирский)".into(),
            "mn" => "Монгол (Монгольский)".into(),
            "uz" | "uz_latin" | "uz-latn" => "Oʻzbekcha (Узбекский, латиница)".into(),
            "uz-latin-russian" => "Узбекский (смешанный)".into(),
            "uz_cyrillic" | "uz-cyrl" => "Ўзбекча (Узбекский, кириллица)".into(),
            "zh" | "zh-hans" => "Китайский упрощённый (简体中文)".into(),
            "zh-hant" => "Китайский традиционный (繁體中文)".into(),
            "yue" => "Кантонский (粵語)".into(),
            "ja" => "Японский (日本語: кандзи + кана)".into(),
            "ja-hira" => "Японский (хирагана)".into(),
            "ja-kana" => "Японский (катакана)".into(),
            "ko" => "Корейский (한국어)".into(),
            "vi" => "Tiếng Việt (Вьетнамский)".into(),
            "th" => "Тайский (ไทย)".into(),
            "lo" => "Лаосский (ລາວ)".into(),
            "km" => "Кхмерский (ខ្មែរ)".into(),
            "my" => "Бирманский (မြန်မာ)".into(),
            "id" => "Bahasa Indonesia (Индонезийский)".into(),
            "ms" => "Bahasa Melayu (Малайский)".into(),
            "he" => "עברית (Иврит)".into(),
            "ar" => "Арабский (Стандартный)".into(),
            "ar-eg" => "Арабский (Египет)".into(),
            "ar-levantine" => "Арабский (Левант)".into(),
            "ar-gulf" => "Арабский (Залив)".into(),
            "ar-iq" => "Арабский (Ирак)".into(),
            "ar-ma" => "Арабский (Марокко)".into(),
            "ar-dz" => "Арабский (Алжир)".into(),
            "ar-tn" => "Арабский (Тунис)".into(),
            "ar-ly" => "Арабский (Ливия)".into(),
            "ar-sd" => "Арабский (Судан)".into(),
            "ar-ye" => "Арабский (Йемен)".into(),
            "ar-mr" => "Арабский (Мавритания)".into(),
            "fa" => "Персидский (فارسی)".into(),
            "ku-kurmanji" => "Курдский (Курманджи)".into(),
            "ku-sorani" => "Курдский (Сорани)".into(),
            "am" => "Амхарский (አማርኛ)".into(),
            "hi" | "hi-deva" => format!("Хинди ({code})"),
            "mr" | "mr-deva" => format!("Маратхи ({code})"),
            "ur" => "Урду".into(),
            "bn" => "Бенгальский (বাংলা)".into(),
            "gu" => "Гуджарати (ગુજરાતી)".into(),
            "pa" => "Пенджаби (ਪੰਜਾਬੀ)".into(),
            "si" => "Сингальский (සිංහල)".into(),
            "or" => "Ория (ଓଡ଼ିଆ)".into(),
            "as" => "Ассамский (অসমীয়া)".into(),
            "ta" => "Тамильский (தமிழ்)".into(),
            "te" => "Телугу (తెలుగు)".into(),
            "kn" => "Каннада (ಕನ್ನಡ)".into(),
            "ml" => "Малаялам (മലയാളം)".into(),
            _ => code.to_uppercase(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplacementRule {
    #[serde(default = "Uuid::new_v4")]
    pub id: Uuid,
    pub from: String,
    pub to: String,
    #[serde(default = "default_true")]
    pub case_insensitive: bool,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

impl ReplacementRule {
    pub fn new(from: impl Into<String>, to: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            from: from.into(),
            to: to.into(),
            case_insensitive: true,
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceSnippet {
    #[serde(default = "Uuid::new_v4")]
    pub id: Uuid,
    pub trigger: String,
    pub expansion: String,
    #[serde(default = "default_true")]
    pub case_insensitive: bool,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

impl VoiceSnippet {
    pub fn new(trigger: impl Into<String>, expansion: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            trigger: trigger.into(),
            expansion: expansion.into(),
            case_insensitive: true,
            enabled: true,
        }
    }
}

/// Cross-platform portable JSON bundle for sharing dictionary rules & voice snippets
/// between Windows, macOS, and Android.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DictionaryBundle {
    #[serde(default = "default_bundle_version")]
    pub version: u32,
    #[serde(default)]
    pub replacements: Vec<ReplacementRule>,
    #[serde(default)]
    pub snippets: Vec<VoiceSnippet>,
}

fn default_bundle_version() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DictationRecord {
    #[serde(default = "Uuid::new_v4")]
    pub id: Uuid,
    #[serde(default = "Utc::now")]
    pub created_at: DateTime<Utc>,
    pub text: String,
    pub language: String,
    pub audio_duration_sec: f64,
    pub recognition_time_ms: u64,
}

fn default_true() -> bool {
    true
}

fn default_active_model() -> String {
    "en-ru-uk".into()
}

fn default_language() -> String {
    "ru".into()
}

fn default_beam_width() -> usize {
    4
}

pub const HISTORY_RETENTION_FOREVER: u32 = 36500;

fn default_history_retention_days() -> u32 {
    HISTORY_RETENTION_FOREVER
}

fn default_replacements() -> Vec<ReplacementRule> {
    vec![
        ReplacementRule::new("гитеа", "Gitea"),
        ReplacementRule::new("юнифай", "UniFi"),
        ReplacementRule::new("антигравити", "Antigravity"),
        ReplacementRule::new("гитхаб", "GitHub"),
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DictationProfile {
    Auto,
    Messenger,
    Business,
    Code,
    Verbatim,
}

impl Default for DictationProfile {
    fn default() -> Self {
        Self::Auto
    }
}

impl DictationProfile {
    pub fn all() -> &'static [Self] {
        &[
            Self::Auto,
            Self::Messenger,
            Self::Business,
            Self::Code,
            Self::Verbatim,
        ]
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Auto => "Авто (по приложению)",
            Self::Messenger => "Мессенджер",
            Self::Business => "Деловой / Почта",
            Self::Code => "Код / Термины",
            Self::Verbatim => "Дословно (без правок)",
        }
    }

    pub fn short_title(self) -> &'static str {
        match self {
            Self::Auto => "Авто",
            Self::Messenger => "Чат",
            Self::Business => "Деловой",
            Self::Code => "Код",
            Self::Verbatim => "Дословно",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Auto => "Сам подбирает стиль под активное окно (Telegram/WhatsApp → Чат, почта → Деловой, редактор → Код).",
            Self::Messenger => "Живой стиль без лишней точки в конце фразы — идеально для Telegram и WhatsApp.",
            Self::Business => "Абзацы, строгая пунктуация, аккуратное оформление чисел и дат.",
            Self::Code => "Сохраняет термины и словарь без агрессивного переформатирования чисел.",
            Self::Verbatim => "Вставляет распознанную речь как есть, без команд, замен и чистки.",
        }
    }

    /// Resolves `Auto` into a concrete profile based on the active executable/app name.
    pub fn resolve_for_app(self, app_name: Option<&str>) -> Self {
        if self != Self::Auto {
            return self;
        }
        let Some(name) = app_name else {
            return Self::Business;
        };
        let low = name.to_ascii_lowercase();
        if low.contains("telegram")
            || low.contains("whatsapp")
            || low.contains("discord")
            || low.contains("slack")
            || low.contains("viber")
            || low.contains("signal")
            || low.contains("skype")
            || low.contains("teams")
            || low.contains("messages")
        {
            Self::Messenger
        } else if low.contains("code")
            || low.contains("cursor")
            || low.contains("idea")
            || low.contains("pycharm")
            || low.contains("webstorm")
            || low.contains("clion")
            || low.contains("rustrover")
            || low.contains("devenv")
            || low.contains("xcode")
            || low.contains("powershell")
            || low.contains("windowsterminal")
            || low.contains("wt.exe")
            || low.contains("cmd.exe")
            || low.contains("iterm")
            || low.contains("terminal")
            || low.contains("antigravity")
        {
            Self::Code
        } else {
            Self::Business
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProsodyConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub questions: bool,
    #[serde(default = "default_true")]
    pub exclamations: bool,
    #[serde(default = "default_true")]
    pub emphasis_caps: bool,
}

impl Default for ProsodyConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            questions: true,
            exclamations: true,
            emphasis_caps: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalAiConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_local_ai_endpoint")]
    pub endpoint_url: String,
    #[serde(default = "default_local_ai_model")]
    pub model_name: String,
    #[serde(default)]
    pub custom_prompt: String,
}

fn default_local_ai_endpoint() -> String {
    "http://127.0.0.1:11434/v1/chat/completions".into()
}

fn default_local_ai_model() -> String {
    "qwen2.5:3b".into()
}

impl Default for LocalAiConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            endpoint_url: default_local_ai_endpoint(),
            model_name: default_local_ai_model(),
            custom_prompt: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredSettings {
    #[serde(default)]
    pub hotkey: HotkeySpec,
    #[serde(default)]
    pub trigger_mode: TriggerMode,
    #[serde(default = "default_active_model")]
    pub active_model_id: String,
    #[serde(default = "default_language")]
    pub language_code: String,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    #[serde(default)]
    pub offline_mode: bool,
    #[serde(default)]
    pub preferred_mic_name: String,
    #[serde(default = "default_true")]
    pub play_sounds: bool,
    #[serde(default)]
    pub mute_other_audio: bool,
    #[serde(default = "default_true")]
    pub restore_clipboard: bool,
    #[serde(default)]
    pub copy_only: bool,
    #[serde(default)]
    pub hud_position: HudPosition,
    #[serde(default)]
    pub hud_animation: HudAnimationStyle,
    #[serde(default = "default_true")]
    pub streaming_live_preview: bool,
    #[serde(default = "default_true")]
    pub live_type_into_field: bool,
    #[serde(default)]
    pub floating_button_enabled: bool,
    #[serde(default)]
    pub floating_button_x: Option<i32>,
    #[serde(default)]
    pub floating_button_y: Option<i32>,
    #[serde(default = "default_true")]
    pub append_trailing_space: bool,
    #[serde(default)]
    pub strip_trailing_period: bool,
    #[serde(default = "default_true")]
    pub voice_commands_enabled: bool,
    #[serde(default)]
    pub remove_filler_words: bool,
    #[serde(default = "default_true")]
    pub format_numbers_and_dates: bool,
    #[serde(default = "default_true")]
    pub smart_self_correction: bool,
    #[serde(default)]
    pub active_profile: DictationProfile,
    #[serde(default)]
    pub prosody: ProsodyConfig,
    #[serde(default)]
    pub local_ai: LocalAiConfig,
    #[serde(default = "default_history_retention_days")]
    pub history_retention_days: u32,
    #[serde(default = "default_beam_width")]
    pub beam_width: usize,
    #[serde(default = "default_replacements")]
    pub replacements: Vec<ReplacementRule>,
    #[serde(default)]
    pub voice_snippets: Vec<VoiceSnippet>,
}

impl Default for StoredSettings {
    fn default() -> Self {
        Self {
            hotkey: HotkeySpec::default(),
            trigger_mode: TriggerMode::default(),
            active_model_id: default_active_model(),
            language_code: default_language(),
            auto_check_updates: true,
            offline_mode: false,
            preferred_mic_name: String::new(),
            play_sounds: true,
            mute_other_audio: false,
            restore_clipboard: true,
            copy_only: false,
            hud_position: HudPosition::default(),
            hud_animation: HudAnimationStyle::default(),
            streaming_live_preview: true,
            live_type_into_field: true,
            floating_button_enabled: false,
            floating_button_x: None,
            floating_button_y: None,
            append_trailing_space: true,
            strip_trailing_period: false,
            voice_commands_enabled: true,
            remove_filler_words: false,
            format_numbers_and_dates: true,
            smart_self_correction: true,
            active_profile: DictationProfile::Auto,
            prosody: ProsodyConfig::default(),
            local_ai: LocalAiConfig::default(),
            history_retention_days: HISTORY_RETENTION_FOREVER,
            beam_width: default_beam_width(),
            replacements: default_replacements(),
            voice_snippets: Vec::new(),
        }
    }
}

impl StoredSettings {
    pub fn export_dictionary_json(&self) -> Result<String, String> {
        let bundle = DictionaryBundle {
            version: 1,
            replacements: self.replacements.clone(),
            snippets: self.voice_snippets.clone(),
        };
        serde_json::to_string_pretty(&bundle)
            .map_err(|e| format!("Ошибка экспорта словаря: {e}"))
    }

    pub fn merge_dictionary_json(&mut self, raw: &str) -> Result<(usize, usize), String> {
        let bundle: DictionaryBundle = serde_json::from_str(raw.trim())
            .map_err(|e| format!("Некорректный JSON словаря: {e}"))?;
        let mut added_rules = 0usize;
        for rule in bundle.replacements {
            let from_key = rule.from.trim().to_lowercase();
            if from_key.is_empty() || rule.to.trim().is_empty() {
                continue;
            }
            if !self
                .replacements
                .iter()
                .any(|r| r.from.trim().to_lowercase() == from_key)
            {
                self.replacements.push(rule);
                added_rules += 1;
            }
        }
        let mut added_snippets = 0usize;
        for sn in bundle.snippets {
            let trig_key = sn.trigger.trim().to_lowercase();
            if trig_key.is_empty() || sn.expansion.trim().is_empty() {
                continue;
            }
            if !self
                .voice_snippets
                .iter()
                .any(|s| s.trigger.trim().to_lowercase() == trig_key)
            {
                self.voice_snippets.push(sn);
                added_snippets += 1;
            }
        }
        Ok((added_rules, added_snippets))
    }
}

pub fn app_data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Govorun")
}

pub struct SettingsStore {
    pub settings: StoredSettings,
    pub history: Vec<DictationRecord>,
    settings_path: PathBuf,
    history_path: PathBuf,
    max_history: usize,
}

impl SettingsStore {
    pub fn load() -> Self {
        let dir = app_data_dir();
        let _ = fs::create_dir_all(&dir);
        let settings_path = dir.join("settings.json");
        let history_path = dir.join("history.json");

        let settings = fs::read_to_string(&settings_path)
            .ok()
            .and_then(|s| serde_json::from_str::<StoredSettings>(&s).ok())
            .unwrap_or_default();

        let history = fs::read_to_string(&history_path)
            .ok()
            .and_then(|s| serde_json::from_str::<Vec<DictationRecord>>(&s).ok())
            .unwrap_or_default();

        let mut store = Self {
            settings,
            history,
            settings_path,
            history_path,
            max_history: 200,
        };
        store.prune_expired_history();
        store
    }

    pub fn save_settings(&self) -> Result<(), String> {
        let json = serde_json::to_string_pretty(&self.settings)
            .map_err(|e| format!("Ошибка сериализации настроек: {e}"))?;
        atomic_write(&self.settings_path, json.as_bytes()).map_err(|e| {
            format!(
                "Не удалось сохранить {}: {e}",
                self.settings_path.display()
            )
        })
    }

    pub fn add_record(&mut self, record: DictationRecord) {
        if self.settings.history_retention_days == 0 {
            return;
        }
        self.history.insert(0, record);
        self.prune_expired_history();
        if self.history.len() > self.max_history {
            self.history.truncate(self.max_history);
        }
        self.save_history();
    }

    pub fn delete_record(&mut self, id: Uuid) {
        let before = self.history.len();
        self.history.retain(|r| r.id != id);
        if self.history.len() != before {
            self.save_history();
        }
    }

    pub fn update_record_text(&mut self, id: Uuid, new_text: String) {
        if let Some(rec) = self.history.iter_mut().find(|r| r.id == id) {
            rec.text = new_text;
            self.save_history();
        }
    }

    pub fn restore_history(&mut self, records: Vec<DictationRecord>) {
        self.history = records;
        self.prune_expired_history();
        self.save_history();
    }

    pub fn prune_expired_history(&mut self) {
        let days = self.settings.history_retention_days;
        let before = self.history.len();
        if days == 0 {
            self.history.clear();
        } else if days < HISTORY_RETENTION_FOREVER {
            let cutoff = Utc::now() - chrono::Duration::days(days as i64);
            self.history.retain(|r| r.created_at >= cutoff);
        }
        if self.history.len() != before {
            self.save_history();
        }
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
        self.save_history();
    }

    fn save_history(&self) {
        if let Ok(json) = serde_json::to_string_pretty(&self.history) {
            let _ = atomic_write(&self.history_path, json.as_bytes());
        }
    }
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("tmp.{}", Uuid::new_v4().simple()));
    fs::write(&tmp, bytes)?;
    if let Err(e) = fs::rename(&tmp, path) {
        // On Windows, rename fails if target exists; remove and retry cleanly
        let _ = fs::remove_file(path);
        if let Err(e2) = fs::rename(&tmp, path) {
            let _ = fs::remove_file(&tmp);
            return Err(e2.kind().into());
        }
        let _ = e;
    }
    Ok(())
}
