use crate::settings::{DictationProfile, LocalAiConfig, ReplacementRule, StoredSettings, VoiceSnippet};
use regex::RegexBuilder;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use url::Url;

/// Applies a single word-boundary replacement (Unicode alphanumeric guard).
fn replace_whole_word(text: &str, pattern: &str, replacement: &str, case_insensitive: bool) -> String {
    let trimmed = pattern.trim();
    if trimmed.is_empty() {
        return text.to_string();
    }
    let escaped = regex::escape(trimmed);
    let Ok(re) = RegexBuilder::new(&escaped)
        .case_insensitive(case_insensitive)
        .build()
    else {
        return text.to_string();
    };

    let mut out = String::with_capacity(text.len());
    let mut last_end = 0;
    for m in re.find_iter(text) {
        let before_ok = text[..m.start()]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric());
        let after_ok = text[m.end()..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_alphanumeric());

        if before_ok && after_ok {
            out.push_str(&text[last_end..m.start()]);
            out.push_str(replacement);
            last_end = m.end();
        }
    }
    if last_end > 0 {
        out.push_str(&text[last_end..]);
        out
    } else {
        text.to_string()
    }
}

/// Applies enabled replacement rules with Unicode word-boundary guards.
pub fn apply_replacements(text: &str, rules: &[ReplacementRule]) -> String {
    let mut result = text.to_string();
    for rule in rules {
        if !rule.enabled {
            continue;
        }
        result = replace_whole_word(&result, &rule.from, &rule.to, rule.case_insensitive);
    }
    result
}

/// Applies enabled voice snippets (short trigger phrases expanding into full templates).
pub fn apply_snippets(text: &str, snippets: &[VoiceSnippet]) -> String {
    let mut result = text.to_string();
    for sn in snippets {
        if !sn.enabled {
            continue;
        }
        result = replace_whole_word(&result, &sn.trigger, &sn.expansion, sn.case_insensitive);
    }
    result
}

/// Checks if the entire dictation is a standalone "undo last dictation" voice command.
pub fn is_standalone_undo_command(raw: &str) -> bool {
    let cleaned = raw
        .trim()
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase();
    matches!(
        cleaned.as_str(),
        "отменить последнее"
            | "отмена последнего"
            | "отмени последнее"
            | "удалить последнее"
            | "удали последнее"
    )
}

/// Handles inline voice undo ("... [фраза]. Отменить последнее.") by dropping the preceding sentence.
pub fn apply_inline_undo(text: &str) -> String {
    let Ok(re) = RegexBuilder::new(
        r"(?i)[ \t,]*(?:отменить последнее|отмени последнее|удалить последнее предложение|удали последнее предложение|удали последнее)[.,!? \t]*",
    )
    .build() else {
        return text.to_string();
    };
    let mut cur = text.to_string();
    while let Some(m) = re.find(&cur) {
        let before = cur[..m.start()].trim_end();
        let after = cur[m.end()..].trim_start();
        // Strip trailing punctuation of the retracted sentence before finding the previous boundary
        let before_body = before.trim_end_matches(|c: char| matches!(c, '.' | '!' | '?' | ',' | ';' | ' '));
        let cut_pos = before_body
            .rfind(['.', '!', '?', '\n'])
            .map(|i| i + 1)
            .unwrap_or(0);
        let kept_before = before_body[..cut_pos].trim_end();
        cur = if kept_before.is_empty() {
            after.to_string()
        } else if after.is_empty() {
            kept_before.to_string()
        } else {
            format!("{kept_before} {after}")
        };
    }
    cur
}

/// Removes common Russian/English spoken hesitation fillers while preserving sentence structure.
pub fn remove_fillers(text: &str) -> String {
    const SAFE_FILLERS: &[&str] = &[
        "эээ", "ээ", "ммм", "мм", "ааа", "эм", "эмм", "хм", "хмм", "uh", "um", "umm", "erm",
    ];
    let mut out = text.to_string();
    for filler in SAFE_FILLERS {
        let pat = format!(
            r"(?i)(^|[^\p{{L}}\p{{N}}]){}(?:[,\s]+|$)",
            regex::escape(filler)
        );
        if let Ok(re) = RegexBuilder::new(&pat).build() {
            out = re.replace_all(&out, "$1").into_owned();
        }
    }

    for phrase in ["ну", "типа", "короче", "как бы"] {
        let pat = format!(r"(?i)(^|[.!?]\s+|,\s*){},\s*", regex::escape(phrase));
        if let Ok(re) = RegexBuilder::new(&pat).build() {
            out = re.replace_all(&out, "$1").into_owned();
        }
    }

    normalize_spacing(&out)
}

/// Applies explicit Russian formatting voice commands ("новый абзац", "новая строка", "следующий пункт").
pub fn apply_voice_commands(text: &str) -> String {
    let mut out = text.to_string();
    let commands: &[(&str, &str)] = &[
        ("новый абзац", "\n\n"),
        ("новая строка", "\n"),
        ("следующий пункт", "\n• "),
        ("новый пункт", "\n• "),
    ];

    for (cmd, repl) in commands {
        let pat = format!(r"(?i)[ \t,]*\b{}\b[.,!? \t]*", regex::escape(cmd));
        if let Ok(re) = RegexBuilder::new(&pat).build() {
            out = re.replace_all(&out, *repl).into_owned();
        }
    }

    while out.contains("\n\n\n") {
        out = out.replace("\n\n\n", "\n\n");
    }

    capitalize_after_breaks(&out)
}

/// Instant rule-based smart editor:
/// 1) Cleans spoken self-corrections like "в пятницу, нет, в субботу" -> "в субботу"
///    or "в десять, то есть в одиннадцать" -> "в одиннадцать".
/// 2) Formats explicit spoken lists ("во-первых ... во-вторых ... в-третьих ...").
pub fn apply_smart_self_correction(text: &str) -> String {
    let mut out = text.to_string();

    // Self-correction pattern: "<short retracted chunk>, нет[, лучше]? <replacement>"
    // Example: "встретимся в пятницу, нет, в субботу" -> "встретимся в субботу"
    if let Ok(re) = RegexBuilder::new(
        r"(?i)\b((?:в|на|к|с|по|за|до|после|у)\s+[\p{L}\p{N}-]+|[\p{L}\p{N}-]+)\s*[.,—–-]+\s*(?:нет|точнее|ой|то есть|нет,\s*лучше|лучше сказать)\s*[,:]?\s*((?:в|на|к|с|по|за|до|после|у)\s+[\p{L}\p{N}:-]+|[\p{L}\p{N}:-]+)",
    )
    .build()
    {
        out = re.replace_all(&out, "$2").into_owned();
    }

    // Spoken enumerated lists ("во-первых, ... во-вторых, ... в-третьих, ...")
    let low = out.to_lowercase();
    if low.contains("во-первых") && low.contains("во-вторых") {
        let markers: &[(&str, &str)] = &[
            ("во-первых", "\n1. "),
            ("во-вторых", "\n2. "),
            ("в-третьих", "\n3. "),
            ("в-четвёртых", "\n4. "),
            ("в-четвертых", "\n4. "),
            ("в-пятых", "\n5. "),
        ];
        for (m, repl) in markers {
            let pat = format!(r"(?i)[ \t,]*\b{}\b[.,: \t]*", regex::escape(m));
            if let Ok(re) = RegexBuilder::new(&pat).build() {
                out = re.replace_all(&out, *repl).into_owned();
            }
        }
        out = capitalize_after_breaks(out.trim_start_matches('\n'));
    }

    normalize_spacing(&out)
}

/// Formats common spoken Russian numbers, currencies, percentages, and dates:
/// - "двадцать пять тысяч рублей" -> "25 000 ₽"
/// - "сто пятьдесят долларов" -> "150 $"
/// - "двадцать процентов" -> "20%"
/// - "пятнадцатое мая две тысячи двадцать седьмого года" -> "15.05.2027"
pub fn format_russian_numbers_and_dates(text: &str) -> String {
    text.split('\n')
        .map(format_russian_numbers_and_dates_line)
        .collect::<Vec<_>>()
        .join("\n")
}

fn format_russian_numbers_and_dates_line(line: &str) -> String {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    if tokens.is_empty() {
        return line.to_string();
    }

    let mut out: Vec<String> = Vec::with_capacity(tokens.len());
    let mut i = 0;

    while i < tokens.len() {
        // 1. Try Russian spoken date: <day_ordinal/number> <month> [<year_words> [года]]
        if let Some((formatted_date, consumed, trailing_punct)) = try_parse_ru_date(&tokens[i..]) {
            out.push(format!("{formatted_date}{trailing_punct}"));
            i += consumed;
            continue;
        }

        // 2. Try Russian spoken cardinal number [+ optional currency/percent]
        if let Some((val, num_words, num_punct)) = try_parse_ru_number(&tokens[i..]) {
            let next_idx = i + num_words;
            let mut handled_unit = false;
            if num_punct.is_empty() && next_idx < tokens.len() {
                let (u_word, u_punct) = split_punct(tokens[next_idx]);
                let u_low = u_word.to_lowercase();
                let unit_sym = match u_low.as_str() {
                    "рубль" | "рубля" | "рублей" | "руб" => Some(" ₽"),
                    "доллар" | "доллара" | "долларов" => Some(" $"),
                    "евро" => Some(" €"),
                    "процент" | "процента" | "процентов" => Some("%"),
                    _ => None,
                };
                if let Some(sym) = unit_sym {
                    out.push(format!("{}{sym}{u_punct}", format_grouped_int(val)));
                    i = next_idx + 1;
                    handled_unit = true;
                }
            }
            if !handled_unit {
                // Convert multi-word numbers (>= 2 words, or >= 100) to digits; keep single small words ("один", "два") natural in prose
                if num_words >= 2 || val >= 100 {
                    out.push(format!("{}{num_punct}", format_grouped_int(val)));
                    i = next_idx;
                    continue;
                }
            } else {
                continue;
            }
        }

        out.push(tokens[i].to_string());
        i += 1;
    }

    out.join(" ")
}

fn split_punct(token: &str) -> (&str, &str) {
    let end = token
        .char_indices()
        .rev()
        .find(|&(_, c)| c.is_alphanumeric())
        .map(|(idx, c)| idx + c.len_utf8())
        .unwrap_or(0);
    (&token[..end], &token[end..])
}

fn format_grouped_int(n: i64) -> String {
    let s = n.to_string();
    if s.len() <= 3 {
        return s;
    }
    let mut rev = String::with_capacity(s.len() + s.len() / 3);
    for (idx, ch) in s.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            rev.push(' ');
        }
        rev.push(ch);
    }
    rev.chars().rev().collect()
}

fn ru_month_number(word: &str) -> Option<u32> {
    match word {
        "январь" | "января" => Some(1),
        "февраль" | "февраля" => Some(2),
        "март" | "марта" => Some(3),
        "апрель" | "апреля" => Some(4),
        "май" | "мая" => Some(5),
        "июнь" | "июня" => Some(6),
        "июль" | "июля" => Some(7),
        "август" | "августа" => Some(8),
        "сентябрь" | "сентября" => Some(9),
        "октябрь" | "октября" => Some(10),
        "ноябрь" | "ноября" => Some(11),
        "декабрь" | "декабря" => Some(12),
        _ => None,
    }
}

fn ru_word_value(word: &str) -> Option<(i64, bool)> {
    // Returns (value, is_multiplier)
    match word {
        "ноль" => Some((0, false)),
        "один" | "одна" | "одно" | "первое" | "первого" | "первый" => Some((1, false)),
        "два" | "две" | "второе" | "второго" | "второй" => Some((2, false)),
        "три" | "третье" | "третьего" | "третий" => Some((3, false)),
        "четыре" | "четвёртое" | "четвертое" | "четвёртого" | "четвертого" | "четвёртый" | "четвертый" => Some((4, false)),
        "пять" | "пятое" | "пятого" | "пятый" => Some((5, false)),
        "шесть" | "шестое" | "шестого" | "шестой" => Some((6, false)),
        "семь" | "седьмое" | "седьмого" | "седьмой" => Some((7, false)),
        "восемь" | "восьмое" | "восьмого" | "восьмой" => Some((8, false)),
        "девять" | "девятое" | "девятого" | "девятый" => Some((9, false)),
        "десять" | "десятое" | "десятого" | "десятый" => Some((10, false)),
        "одиннадцать" | "одиннадцатое" | "одиннадцатого" => Some((11, false)),
        "двенадцать" | "двенадцатое" | "двенадцатого" => Some((12, false)),
        "тринадцать" | "тринадцатое" | "тринадцатого" => Some((13, false)),
        "четырнадцать" | "четырнадцатое" | "четырнадцатого" => Some((14, false)),
        "пятнадцать" | "пятнадцатое" | "пятнадцатого" => Some((15, false)),
        "шестнадцать" | "шестнадцатое" | "шестнадцатого" => Some((16, false)),
        "семнадцать" | "семнадцатое" | "семнадцатого" => Some((17, false)),
        "восемнадцать" | "восемнадцатое" | "восемнадцатого" => Some((18, false)),
        "девятнадцать" | "девятнадцатое" | "девятнадцатого" => Some((19, false)),
        "двадцать" | "двадцатое" | "двадцатого" => Some((20, false)),
        "тридцать" | "тридцатое" | "тридцатого" => Some((30, false)),
        "сорок" => Some((40, false)),
        "пятьдесят" => Some((50, false)),
        "шестьдесят" => Some((60, false)),
        "семьдесят" => Some((70, false)),
        "восемьдесят" => Some((80, false)),
        "девяносто" => Some((90, false)),
        "сто" => Some((100, false)),
        "двести" => Some((200, false)),
        "триста" => Some((300, false)),
        "четыреста" => Some((400, false)),
        "пятьсот" => Some((500, false)),
        "шестьсот" => Some((600, false)),
        "семьсот" => Some((700, false)),
        "восемьсот" => Some((800, false)),
        "девятьсот" => Some((900, false)),
        "тысяча" | "тысячи" | "тысяч" => Some((1_000, true)),
        "миллион" | "миллиона" | "миллионов" => Some((1_000_000, true)),
        _ => None,
    }
}

fn try_parse_ru_number<'a>(tokens: &'a [&'a str]) -> Option<(i64, usize, &'a str)> {
    let mut total: i64 = 0;
    let mut current: i64 = 0;
    let mut consumed = 0;
    let mut last_punct = "";

    for &tok in tokens {
        let (word, punct) = split_punct(tok);
        if word.is_empty() {
            break;
        }
        let low = word.to_lowercase();
        let Some((val, is_mult)) = ru_word_value(&low) else {
            break;
        };
        if is_mult {
            if current == 0 {
                current = 1;
            }
            total += current * val;
            current = 0;
        } else {
            current += val;
        }
        consumed += 1;
        last_punct = punct;
        if !punct.is_empty() {
            break;
        }
    }

    if consumed == 0 {
        None
    } else {
        Some((total + current, consumed, last_punct))
    }
}

fn try_parse_ru_date<'a>(tokens: &'a [&'a str]) -> Option<(String, usize, &'a str)> {
    // Parse day (1..=31), either numeric or Russian words
    let (day, day_words, day_punct) = if let Ok(d) = split_punct(tokens[0]).0.parse::<i64>() {
        (d, 1, split_punct(tokens[0]).1)
    } else {
        try_parse_ru_number(tokens)?
    };
    if !(1..=31).contains(&day) || !day_punct.is_empty() || day_words >= tokens.len() {
        return None;
    }

    let (m_word, m_punct) = split_punct(tokens[day_words]);
    let month = ru_month_number(&m_word.to_lowercase())?;
    let mut idx = day_words + 1;
    let mut final_punct = m_punct;

    // Optional year after month
    if m_punct.is_empty() && idx < tokens.len() {
        let maybe_year = if let Ok(y) = split_punct(tokens[idx]).0.parse::<i64>() {
            Some((y, 1, split_punct(tokens[idx]).1))
        } else {
            try_parse_ru_number(&tokens[idx..])
        };
        if let Some((year, y_words, y_punct)) = maybe_year {
            if (1900..=2100).contains(&year) {
                idx += y_words;
                final_punct = y_punct;
                if y_punct.is_empty() && idx < tokens.len() {
                    let (g_word, g_punct) = split_punct(tokens[idx]);
                    if matches!(g_word.to_lowercase().as_str(), "год" | "года" | "году") {
                        idx += 1;
                        final_punct = g_punct;
                    }
                }
                return Some((format!("{day:02}.{month:02}.{year}"), idx, final_punct));
            }
        }
    }

    Some((format!("{day:02}.{month:02}"), idx, final_punct))
}

/// Detects a single edited word/phrase between old and new history text
/// to power the "Learning Dictionary" suggestion ("Запомнить замену X → Y?").
pub fn suggest_replacement_from_edit(old_text: &str, new_text: &str) -> Option<(String, String)> {
    let old_words: Vec<&str> = old_text.split_whitespace().collect();
    let new_words: Vec<&str> = new_text.split_whitespace().collect();
    if old_words.is_empty() || new_words.is_empty() || old_words == new_words {
        return None;
    }

    let mut start = 0;
    while start < old_words.len() && start < new_words.len() && old_words[start] == new_words[start] {
        start += 1;
    }

    let mut old_end = old_words.len();
    let mut new_end = new_words.len();
    while old_end > start
        && new_end > start
        && old_words[old_end - 1] == new_words[new_end - 1]
    {
        old_end -= 1;
        new_end -= 1;
    }

    if start >= old_end || start >= new_end {
        return None;
    }
    // Keep suggestion clean: 1..=3 words changed
    if (old_end - start) > 3 || (new_end - start) > 3 {
        return None;
    }

    let from = old_words[start..old_end]
        .join(" ")
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_string();
    let to = new_words[start..new_end]
        .join(" ")
        .trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '+')
        .to_string();

    if from.is_empty() || to.is_empty() || from == to {
        None
    } else {
        Some((from, to))
    }
}

fn capitalize_after_breaks(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut cap_next = true;
    for ch in text.chars() {
        if ch == '\n' {
            out.push(ch);
            cap_next = true;
        } else if cap_next && (ch == ' ' || ch == '•' || ch.is_ascii_digit() || ch == '.') {
            out.push(ch);
        } else if cap_next && ch.is_alphabetic() {
            for up in ch.to_uppercase() {
                out.push(up);
            }
            cap_next = false;
        } else {
            out.push(ch);
            if !ch.is_whitespace() {
                cap_next = false;
            }
        }
    }
    out
}

fn normalize_spacing(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut prev_space = false;
    for ch in text.chars() {
        if ch == ' ' || ch == '\t' {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            if matches!(ch, ',' | '.' | '!' | '?' | ':' | ';') && out.ends_with(' ') {
                out.pop();
            }
            out.push(ch);
            prev_space = ch == '\n';
        }
    }
    let trimmed = out.trim();
    capitalize_first_letter(trimmed)
}

fn capitalize_first_letter(s: &str) -> String {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    if first.is_lowercase() {
        let mut out = String::with_capacity(s.len());
        for c in first.to_uppercase() {
            out.push(c);
        }
        out.push_str(chars.as_str());
        out
    } else {
        s.to_string()
    }
}

/// Removes a single trailing period (keeping "...", "?", "!").
pub fn strip_single_trailing_period(text: &str) -> String {
    let trimmed = text.trim_end();
    if trimmed.ends_with('.') && !trimmed.ends_with("..") {
        trimmed[..trimmed.len() - 1].to_string()
    } else {
        trimmed.to_string()
    }
}

/// Full text post-processing pipeline for a resolved dictation profile.
pub fn process_dictated_text_for_profile(
    raw: &str,
    settings: &StoredSettings,
    profile: DictationProfile,
) -> String {
    let mut text = raw.trim().to_string();
    if text.is_empty() {
        return String::new();
    }

    if profile == DictationProfile::Verbatim {
        if settings.append_trailing_space && !text.ends_with('\n') {
            text.push(' ');
        }
        return text;
    }

    if settings.voice_commands_enabled {
        text = apply_inline_undo(&text);
    }

    if settings.remove_filler_words {
        text = remove_fillers(&text);
    }

    if settings.smart_self_correction {
        text = apply_smart_self_correction(&text);
    }

    if settings.voice_commands_enabled {
        text = apply_voice_commands(&text);
    }

    if settings.format_numbers_and_dates && profile != DictationProfile::Code {
        text = format_russian_numbers_and_dates(&text);
    }

    text = apply_snippets(&text, &settings.voice_snippets);
    text = apply_replacements(&text, &settings.replacements);

    let strip_period = settings.strip_trailing_period || profile == DictationProfile::Messenger;
    if strip_period {
        text = strip_single_trailing_period(&text);
    }

    let trimmed = text.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let mut final_text = trimmed.to_string();
    if settings.append_trailing_space && !final_text.ends_with('\n') {
        final_text.push(' ');
    }
    final_text
}

/// Convenience wrapper using the configured profile directly (for live preview).
pub fn process_dictated_text(raw: &str, settings: &StoredSettings) -> String {
    let effective = settings.active_profile.resolve_for_app(None);
    process_dictated_text_for_profile(raw, settings, effective)
}

// MARK: - Optional Local AI Editor (100% localhost-only: Ollama / LM Studio / llama.cpp)

pub fn is_localhost_url(raw: &str) -> bool {
    let Ok(url) = Url::parse(raw.trim()) else {
        return false;
    };
    if !matches!(url.scheme(), "http" | "https") {
        return false;
    }
    matches!(
        url.host_str().map(|h| h.to_ascii_lowercase()).as_deref(),
        Some("127.0.0.1" | "localhost" | "[::1]" | "::1")
    )
}

#[derive(Serialize)]
struct ChatMsg<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: Vec<ChatMsg<'a>>,
    temperature: f32,
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<ChatChoice>,
}

#[derive(Deserialize)]
struct ChatChoice {
    message: ChatMsgOut,
}

#[derive(Deserialize)]
struct ChatMsgOut {
    content: String,
}

/// Optional on-device LLM text refinement via local Ollama / LM Studio / llama.cpp server.
/// Strictly restricted to localhost (`127.0.0.1` / `localhost` / `::1`) so speech NEVER leaves the device.
pub fn refine_with_local_ai(
    text: &str,
    cfg: &LocalAiConfig,
    profile: DictationProfile,
) -> Result<String, String> {
    if !is_localhost_url(&cfg.endpoint_url) {
        return Err("Локальный ИИ-редактор разрешён только на адресе 127.0.0.1 / localhost.".into());
    }
    let system_prompt = if !cfg.custom_prompt.trim().is_empty() {
        cfg.custom_prompt.trim().to_string()
    } else {
        match profile {
            DictationProfile::Messenger => {
                "Отредактируй продиктованный текст для мессенджера: убери слова-паразиты и оговорки, сохрани живой тон, не добавляй лишних комментариев. Верни только готовый текст.".into()
            }
            DictationProfile::Code => {
                "Аккуратно исправь оговорки в техническом тексте, сохранив все термины, команды и названия. Верни только готовый текст.".into()
            }
            _ => {
                "Отредактируй продиктованный текст: убери слова-паразиты, исправь оговорки («в пятницу, нет, в субботу» → «в субботу»), расставь пунктуацию и абзацы. Не меняй смысл и не добавляй пояснений — верни только готовый текст.".into()
            }
        }
    };

    let req_body = ChatRequest {
        model: cfg.model_name.trim(),
        messages: vec![
            ChatMsg {
                role: "system",
                content: &system_prompt,
            },
            ChatMsg {
                role: "user",
                content: text,
            },
        ],
        temperature: 0.1,
    };

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(2))
        .timeout(Duration::from_secs(12))
        .build();

    let resp = agent
        .post(cfg.endpoint_url.trim())
        .set("Content-Type", "application/json")
        .send_json(serde_json::to_value(&req_body).map_err(|e| e.to_string())?)
        .map_err(|e| format!("Локальный ИИ недоступен: {e}"))?;

    let parsed: ChatResponse = resp
        .into_json()
        .map_err(|e| format!("Некорректный ответ локального ИИ: {e}"))?;

    let content = parsed
        .choices
        .into_iter()
        .next()
        .map(|c| c.message.content.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Локальный ИИ вернул пустой ответ".to_string())?;

    Ok(content)
}

pub fn test_local_ai_connection(cfg: &LocalAiConfig) -> Result<String, String> {
    let out = refine_with_local_ai(
        "Эээ, давай в пятницу, нет, в субботу в 10.",
        cfg,
        DictationProfile::Business,
    )?;
    Ok(format!("Локальный ИИ отвечает! Пример: «{out}»"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_whole_words_case_insensitive_cyrillic() {
        let rules = vec![
            ReplacementRule::new("гитеа", "Gitea"),
            ReplacementRule::new("гитхаб", "GitHub"),
        ];
        let out = apply_replacements("Залил код в ГИТЕА и гитхаб, привет!", &rules);
        assert_eq!(out, "Залил код в Gitea и GitHub, привет!");
    }

    #[test]
    fn does_not_replace_substrings_inside_words() {
        let rules = vec![ReplacementRule::new("кот", "CAT")];
        let out = apply_replacements("который кот и коты", &rules);
        assert_eq!(out, "который CAT и коты");
    }

    #[test]
    fn expands_multiline_voice_snippets() {
        let snippets = vec![VoiceSnippet::new(
            "моя почта",
            "ivan@example.com\nТел: +7 999 000-00-00",
        )];
        let out = apply_snippets("Пиши на моя почта завтра", &snippets);
        assert_eq!(out, "Пиши на ivan@example.com\nТел: +7 999 000-00-00 завтра");
    }

    #[test]
    fn voice_commands_format_paragraphs_and_bullets() {
        let out = apply_voice_commands(
            "Привет, новый абзац следующий пункт проверить почту следующий пункт позвонить.",
        );
        assert_eq!(out, "Привет\n\n• Проверить почту\n• Позвонить.");
    }

    #[test]
    fn removes_fillers_without_breaking_real_words() {
        let out = remove_fillers("Эээ, ну, привет, типа, проверь эмм энциклопедию.");
        assert_eq!(out, "Привет, проверь энциклопедию.");
    }

    #[test]
    fn formats_russian_numbers_currency_and_dates() {
        assert_eq!(
            format_russian_numbers_and_dates("Переведи двадцать пять тысяч рублей."),
            "Переведи 25 000 ₽."
        );
        assert_eq!(
            format_russian_numbers_and_dates("Скидка двадцать процентов и сто пятьдесят долларов."),
            "Скидка 20% и 150 $."
        );
        assert_eq!(
            format_russian_numbers_and_dates("Встреча пятнадцатое мая две тысячи двадцать седьмого года."),
            "Встреча 15.05.2027."
        );
    }

    #[test]
    fn cleans_spoken_self_corrections() {
        let out = apply_smart_self_correction("Давай встретимся в пятницу, нет, в субботу.");
        assert_eq!(out, "Давай встретимся в субботу.");
    }

    #[test]
    fn inline_undo_drops_previous_sentence() {
        let out = apply_inline_undo("Первая фраза. Ошибочная фраза. Отменить последнее. Новая фраза.");
        assert_eq!(out, "Первая фраза. Новая фраза.");
        assert!(is_standalone_undo_command("Отменить последнее."));
    }

    #[test]
    fn suggests_dictionary_rule_from_history_edit() {
        let suggestion = suggest_replacement_from_edit(
            "Я запушил код в гитеа сегодня",
            "Я запушил код в Gitea сегодня",
        );
        assert_eq!(suggestion, Some(("гитеа".into(), "Gitea".into())));
    }

    #[test]
    fn local_ai_enforces_localhost_only() {
        assert!(is_localhost_url("http://127.0.0.1:11434/v1/chat/completions"));
        assert!(is_localhost_url("http://localhost:1234/v1/chat/completions"));
        assert!(!is_localhost_url("https://api.openai.com/v1/chat/completions"));
    }

    #[test]
    fn full_pipeline_works_together() {
        let mut s = StoredSettings::default();
        s.remove_filler_words = true;
        s.voice_commands_enabled = true;
        s.strip_trailing_period = true;
        s.append_trailing_space = false;
        s.voice_snippets = vec![VoiceSnippet::new("подпись", "С уважением, Дмитрий")];
        let out = process_dictated_text("Эээ, привет, гитеа готов. Новый абзац подпись.", &s);
        assert_eq!(out, "Привет, Gitea готов.\n\nС уважением, Дмитрий");
    }
}
