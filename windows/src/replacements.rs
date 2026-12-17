use crate::settings::{ReplacementRule, StoredSettings, VoiceSnippet};
use regex::RegexBuilder;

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

/// Removes common Russian/English spoken hesitation fillers while preserving sentence structure.
pub fn remove_fillers(text: &str) -> String {
    // 1. Always-safe hesitation sounds (never valid standalone words)
    const SAFE_FILLERS: &[&str] = &[
        "эээ", "ээ", "ммм", "мм", "ааа", "эм", "эмм", "хм", "хмм", "uh", "um", "umm", "erm",
    ];
    let mut out = text.to_string();
    for filler in SAFE_FILLERS {
        let pat = format!(r"(?i)(^|[^\p{{L}}\p{{N}}]){}(?:[,\s]+|$)", regex::escape(filler));
        if let Ok(re) = RegexBuilder::new(&pat).build() {
            out = re.replace_all(&out, "$1").into_owned();
        }
    }

    // 2. Conversational fillers ONLY when isolated by comma/start of phrase ("Ну, привет", ", типа, ", ", короче, ")
    for phrase in ["ну", "типа", "короче", "как бы"] {
        let pat = format!(
            r"(?i)(^|[.!?]\s+|,\s*){},\s*",
            regex::escape(phrase)
        );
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
        // Consume optional surrounding horizontal spaces and stray comma/period attached to the spoken command
        let pat = format!(
            r"(?i)[ \t,]*\b{}\b[.,!? \t]*",
            regex::escape(cmd)
        );
        if let Ok(re) = RegexBuilder::new(&pat).build() {
            out = re.replace_all(&out, *repl).into_owned();
        }
    }

    while out.contains("\n\n\n") {
        out = out.replace("\n\n\n", "\n\n");
    }

    // Capitalize first letter after paragraph / bullet break
    capitalize_after_breaks(&out)
}

fn capitalize_after_breaks(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut cap_next = true;
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '\n' {
            out.push(ch);
            cap_next = true;
        } else if cap_next && (ch == ' ' || ch == '•') {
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
        i += 1;
    }
    out
}

fn normalize_spacing(text: &str) -> String {
    // Collapse horizontal spaces while preserving newlines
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
    // Ensure first alphabetic character is capitalized if original text started cleanly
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

/// Full text post-processing pipeline used both on real dictations and in the Settings live preview.
pub fn process_dictated_text(raw: &str, settings: &StoredSettings) -> String {
    let mut text = raw.trim().to_string();
    if text.is_empty() {
        return String::new();
    }

    if settings.remove_filler_words {
        text = remove_fillers(&text);
    }

    if settings.voice_commands_enabled {
        text = apply_voice_commands(&text);
    }

    text = apply_snippets(&text, &settings.voice_snippets);
    text = apply_replacements(&text, &settings.replacements);

    if settings.strip_trailing_period {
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
    fn strips_single_trailing_period_but_keeps_ellipsis() {
        assert_eq!(strip_single_trailing_period("Привет."), "Привет");
        assert_eq!(strip_single_trailing_period("Привет..."), "Привет...");
        assert_eq!(strip_single_trailing_period("Привет!"), "Привет!");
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
