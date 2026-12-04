use crate::settings::ReplacementRule;
use regex::RegexBuilder;

/// Applies enabled replacement rules with Unicode word-boundary guards
/// (does not match inside longer alphanumeric words).
pub fn apply_replacements(text: &str, rules: &[ReplacementRule]) -> String {
    let mut result = text.to_string();
    for rule in rules {
        if !rule.enabled {
            continue;
        }
        let pattern = rule.from.trim();
        if pattern.is_empty() {
            continue;
        }
        let escaped = regex::escape(pattern);
        let Ok(re) = RegexBuilder::new(&escaped)
            .case_insensitive(rule.case_insensitive)
            .build()
        else {
            continue;
        };

        let mut out = String::with_capacity(result.len());
        let mut last_end = 0;
        for m in re.find_iter(&result) {
            let before_ok = result[..m.start()]
                .chars()
                .next_back()
                .is_none_or(|c| !c.is_alphanumeric());
            let after_ok = result[m.end()..]
                .chars()
                .next()
                .is_none_or(|c| !c.is_alphanumeric());

            if before_ok && after_ok {
                out.push_str(&result[last_end..m.start()]);
                out.push_str(&rule.to);
                last_end = m.end();
            }
        }
        if last_end > 0 {
            out.push_str(&result[last_end..]);
            result = out;
        }
    }
    result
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
}
