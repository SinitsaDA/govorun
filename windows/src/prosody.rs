//! Lightweight on-device acoustic prosody analyzer (0 extra MB, < 2 ms).
//! Uses raw 16 kHz PCM samples + per-word timestamps from `tinyasr` to detect:
//! 1. Rising pitch contour at sentence end -> `?`
//! 2. Elevated loudness / vocal energy vs adaptive speaker baseline -> `!`
//! 3. Sharp single-word vocal emphasis spike -> UPPERCASE word

use crate::settings::ProsodyConfig;

pub const SAMPLE_RATE: f32 = 16_000.0;

#[derive(Debug, Clone)]
pub struct TimedWord {
    pub text: String,
    pub start: f32,
    pub end: f32,
    pub join: bool,
}

#[derive(Debug, Clone)]
pub struct SpeakerBaseline {
    pub avg_rms: f32,
    pub avg_pitch_hz: f32,
    pub utterances: u32,
}

impl Default for SpeakerBaseline {
    fn default() -> Self {
        Self {
            avg_rms: 0.0,
            avg_pitch_hz: 0.0,
            utterances: 0,
        }
    }
}

impl SpeakerBaseline {
    pub fn is_calibrated(&self) -> bool {
        self.utterances >= 2 && self.avg_rms > 0.005
    }

    pub fn update(&mut self, utterance_rms: f32, median_pitch: Option<f32>) {
        if !(0.006..=0.65).contains(&utterance_rms) {
            return;
        }
        if self.utterances == 0 {
            self.avg_rms = utterance_rms;
        } else {
            // Clamp extreme spikes so shouting doesn't ruin the calm baseline
            let clamped = utterance_rms.clamp(self.avg_rms * 0.45, self.avg_rms * 1.65);
            let alpha = if self.utterances < 4 { 0.35 } else { 0.18 };
            self.avg_rms = self.avg_rms * (1.0 - alpha) + clamped * alpha;
        }
        if let Some(p) = median_pitch {
            if (65.0..=380.0).contains(&p) {
                if self.avg_pitch_hz <= 0.0 {
                    self.avg_pitch_hz = p;
                } else {
                    self.avg_pitch_hz = self.avg_pitch_hz * 0.8 + p * 0.2;
                }
            }
        }
        self.utterances = self.utterances.saturating_add(1);
    }
}

/// Applies acoustic prosody cues (rising question `?`, loud exclamation `!`, emphatic CAPS)
/// to timed words from `tinyasr` using raw 16 kHz mono PCM samples.
/// Returns `(rejoined_text, optional_tone_hint)`.
pub fn apply_prosody(
    words: &[TimedWord],
    samples: &[f32],
    cfg: &ProsodyConfig,
    baseline: &mut SpeakerBaseline,
) -> (String, Option<String>) {
    if words.is_empty() {
        return (String::new(), None);
    }
    if !cfg.enabled || samples.len() < 1600 {
        return (join_timed_words(words), None);
    }

    let mut out_words = words.to_vec();
    let sentences = split_into_sentences(&out_words);
    let mut hints: Vec<String> = Vec::new();
    let mut overall_active_rms_vals: Vec<f32> = Vec::new();
    let mut overall_pitches: Vec<f32> = Vec::new();

    for (s_start_idx, s_end_idx) in sentences {
        let slice_words = &mut out_words[s_start_idx..=s_end_idx];
        if slice_words.is_empty() {
            continue;
        }

        let seg_start_sec = slice_words
            .iter()
            .map(|w| w.start)
            .fold(f32::INFINITY, f32::min)
            .max(0.0);
        let seg_end_sec = slice_words
            .iter()
            .map(|w| w.end)
            .fold(0.0f32, f32::max);
        if seg_end_sec <= seg_start_sec + 0.08 {
            continue;
        }

        let i0 = ((seg_start_sec * SAMPLE_RATE) as usize).min(samples.len());
        let i1 = ((seg_end_sec * SAMPLE_RATE) as usize).min(samples.len());
        if i1 <= i0 + 480 {
            continue;
        }
        let seg_pcm = &samples[i0..i1];

        let (frame_rms, raw_pitches) = analyze_frames(seg_pcm);
        let active_rms_list: Vec<f32> = frame_rms
            .iter()
            .copied()
            .filter(|&r| r >= 0.008)
            .collect();
        if active_rms_list.is_empty() {
            continue;
        }
        let sent_active_rms = percentile(&active_rms_list, 0.75);
        overall_active_rms_vals.push(sent_active_rms);

        let smooth_pitches = median_filter_3(&raw_pitches);
        let voiced: Vec<(usize, f32)> = smooth_pitches
            .iter()
            .enumerate()
            .filter_map(|(idx, &p)| p.map(|hz| (idx, hz)))
            .collect();
        for &(_, hz) in &voiced {
            overall_pitches.push(hz);
        }

        // Measure per-word RMS for emphasis detection
        let mut word_rms_values: Vec<(usize, f32, usize)> = Vec::new();
        for (local_i, w) in slice_words.iter().enumerate() {
            let letter_count = w.text.chars().filter(|c| c.is_alphabetic()).count();
            let wi0 = ((w.start.max(0.0) * SAMPLE_RATE) as usize).min(samples.len());
            let wi1 = ((w.end.max(w.start) * SAMPLE_RATE) as usize).min(samples.len());
            let rms = if wi1 > wi0 + 80 {
                compute_active_word_rms(&samples[wi0..wi1])
            } else {
                0.0
            };
            word_rms_values.push((local_i, rms, letter_count));
        }

        let ref_word_rms_samples: Vec<f32> = word_rms_values
            .iter()
            .filter(|&&(_, rms, letters)| letters >= 2 && rms >= 0.006)
            .map(|&(_, rms, _)| rms)
            .collect();
        let median_word_rms = if !ref_word_rms_samples.is_empty() {
            percentile(&ref_word_rms_samples, 0.50)
        } else {
            sent_active_rms
        };

        let db_above_baseline = if baseline.is_calibrated() {
            to_db(sent_active_rms / baseline.avg_rms.max(1e-5))
        } else {
            0.0
        };
        let whole_sentence_shouted = baseline.is_calibrated() && db_above_baseline >= 8.5;

        // 1. Per-word vocal emphasis -> CAPS (with strict anti-false-positive guards)
        let mut max_word_spike_db = 0.0f32;
        if cfg.emphasis_caps {
            let mut candidates: Vec<(usize, f32)> = Vec::new();
            let multi_word = ref_word_rms_samples.len() >= 3;
            for &(local_i, rms, letters) in &word_rms_values {
                if letters < 3 || rms < 0.015 {
                    continue;
                }
                let spike_db = if multi_word && median_word_rms > 0.005 {
                    to_db(rms / median_word_rms)
                } else if baseline.is_calibrated() {
                    to_db(rms / baseline.avg_rms.max(1e-5)) - 1.5
                } else {
                    0.0
                };
                if spike_db > max_word_spike_db {
                    max_word_spike_db = spike_db;
                }
                if spike_db >= 7.2 || whole_sentence_shouted {
                    candidates.push((local_i, spike_db));
                }
            }
            if !whole_sentence_shouted && candidates.len() > 2 {
                // Keep only the 2 strongest emphatic words to avoid accidental ALL CAPS
                candidates.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
                candidates.truncate(2);
            }
            for (local_i, _) in candidates {
                let w = &mut slice_words[local_i];
                let upper = uppercase_word_preserving_punct(&w.text);
                if upper != w.text {
                    w.text = upper;
                    hints.push(format!("акцент на слове «{}»", w.text.trim_matches(|c: char| !c.is_alphabetic())));
                }
            }
        }

        // 2. Rising pitch contour -> `?`
        let slice_word_count = slice_words.len();
        let last_word = slice_words.last_mut().unwrap();
        let last_trimmed = last_word.text.trim_end();
        let already_q_or_e = last_trimmed.ends_with('?') || last_trimmed.ends_with('!');
        let mut turned_question = false;

        if cfg.questions && !already_q_or_e && slice_word_count >= 2 && voiced.len() >= 6 {
            let split_at = (voiced.len() * 65 / 100).max(2).min(voiced.len() - 2);
            let body_hz: Vec<f32> = voiced[..split_at].iter().map(|&(_, h)| h).collect();
            let tail_hz: Vec<f32> = voiced[split_at..].iter().map(|&(_, h)| h).collect();

            let body_med = percentile(&body_hz, 0.50);
            let tail_high = percentile(&tail_hz, 0.80);
            let tail_first = tail_hz.first().copied().unwrap_or(body_med);
            let tail_last_avg = {
                let n = tail_hz.len().min(3);
                tail_hz[tail_hz.len() - n..].iter().sum::<f32>() / n as f32
            };

            let rise_st = semitones(tail_high, body_med);
            let end_rise_st = semitones(tail_last_avg, body_med);
            let positive_tail = tail_last_avg > tail_first * 1.05 || end_rise_st >= 2.5;

            if rise_st >= 2.7 && end_rise_st >= 2.0 && positive_tail {
                replace_or_append_terminal_punct(&mut last_word.text, '?');
                turned_question = true;
                hints.push("вопросительная интонация".into());
            }
        }

        // 3. Elevated loudness / dynamic energy -> `!`
        if cfg.exclamations && !already_q_or_e && !turned_question {
            let pitch_span_st = if voiced.len() >= 5 {
                let all_hz: Vec<f32> = voiced.iter().map(|&(_, h)| h).collect();
                semitones(percentile(&all_hz, 0.90), percentile(&all_hz, 0.20))
            } else {
                0.0
            };

            let is_loud_vs_baseline = baseline.is_calibrated() && db_above_baseline >= 5.2;
            let is_emphatic_uncalibrated =
                !baseline.is_calibrated() && sent_active_rms >= 0.16 && pitch_span_st >= 4.5;
            let has_sharp_emphasis = max_word_spike_db >= 7.5 && sent_active_rms >= 0.04;

            if is_loud_vs_baseline || is_emphatic_uncalibrated || has_sharp_emphasis {
                replace_or_append_terminal_punct(&mut last_word.text, '!');
                hints.push("эмоциональный/громкий тон".into());
            }
        }
    }

    // Update speaker baseline after processing so the current utterance is compared fairly
    let total_dur = samples.len() as f32 / SAMPLE_RATE;
    if total_dur >= 0.35 && !overall_active_rms_vals.is_empty() {
        let utt_rms = percentile(&overall_active_rms_vals, 0.50);
        let utt_pitch = if overall_pitches.len() >= 4 {
            Some(percentile(&overall_pitches, 0.50))
        } else {
            None
        };
        baseline.update(utt_rms, utt_pitch);
    }

    let hint = if hints.is_empty() {
        None
    } else {
        hints.dedup();
        Some(hints.join(", "))
    };
    (join_timed_words(&out_words), hint)
}

pub fn join_timed_words(words: &[TimedWord]) -> String {
    let mut output = String::new();
    for w in words {
        if !output.is_empty() && !w.join {
            output.push(' ');
        }
        output.push_str(&w.text);
    }
    output.trim().to_string()
}

fn split_into_sentences(words: &[TimedWord]) -> Vec<(usize, usize)> {
    let mut result = Vec::new();
    let mut start = 0usize;
    for (idx, w) in words.iter().enumerate() {
        let t = w.text.trim_end();
        let is_end = t.ends_with('.') || t.ends_with('!') || t.ends_with('?') || t.contains('\n');
        if is_end {
            result.push((start, idx));
            start = idx + 1;
        }
    }
    if start < words.len() {
        result.push((start, words.len() - 1));
    }
    result
}

fn replace_or_append_terminal_punct(word: &mut String, punct: char) {
    let trimmed_len = word.trim_end().len();
    let trailing_ws = word[trimmed_len..].to_string();
    word.truncate(trimmed_len);
    if word.ends_with('.') && !word.ends_with("..") {
        word.pop();
    } else if word.ends_with(',') || word.ends_with(';') || word.ends_with(':') {
        word.pop();
    }
    if !word.ends_with(punct) {
        word.push(punct);
    }
    word.push_str(&trailing_ws);
}

fn uppercase_word_preserving_punct(word: &str) -> String {
    word.chars()
        .flat_map(|c| {
            if c.is_alphabetic() {
                c.to_uppercase().collect::<Vec<char>>()
            } else {
                vec![c]
            }
        })
        .collect()
}

fn analyze_frames(pcm: &[f32]) -> (Vec<f32>, Vec<Option<f32>>) {
    const WIN: usize = 480; // 30 ms @ 16 kHz
    const HOP: usize = 160; // 10 ms @ 16 kHz
    if pcm.len() < WIN {
        let r = rms(pcm);
        return (vec![r], vec![None]);
    }
    let count = (pcm.len() - WIN) / HOP + 1;
    let mut rms_list = Vec::with_capacity(count);
    let mut pitch_list = Vec::with_capacity(count);

    for f in 0..count {
        let s = f * HOP;
        let frame = &pcm[s..s + WIN];
        let r = rms(frame);
        rms_list.push(r);
        if r >= 0.008 {
            pitch_list.push(estimate_pitch_hz(frame, SAMPLE_RATE));
        } else {
            pitch_list.push(None);
        }
    }
    (rms_list, pitch_list)
}

fn compute_active_word_rms(pcm: &[f32]) -> f32 {
    const WIN: usize = 320; // 20 ms
    const HOP: usize = 160; // 10 ms
    if pcm.len() <= WIN {
        return rms(pcm);
    }
    let mut vals = Vec::new();
    let mut pos = 0;
    while pos + WIN <= pcm.len() {
        vals.push(rms(&pcm[pos..pos + WIN]));
        pos += HOP;
    }
    if vals.is_empty() {
        rms(pcm)
    } else {
        percentile(&vals, 0.75)
    }
}

fn rms(slice: &[f32]) -> f32 {
    if slice.is_empty() {
        return 0.0;
    }
    let sum_sq: f32 = slice.iter().map(|&x| x * x).sum();
    (sum_sq / slice.len() as f32).sqrt()
}

/// Normalized autocorrelation pitch estimator (60 Hz .. 420 Hz) with parabolic refinement.
fn estimate_pitch_hz(frame: &[f32], sample_rate: f32) -> Option<f32> {
    let n = frame.len();
    let min_lag = (sample_rate / 420.0) as usize; // ~38
    let max_lag = ((sample_rate / 60.0) as usize).min(n / 2); // ~240
    if max_lag <= min_lag + 2 {
        return None;
    }

    // Remove DC mean
    let mean = frame.iter().sum::<f32>() / n as f32;
    let mut centered = [0.0f32; 480];
    let len = n.min(centered.len());
    for i in 0..len {
        centered[i] = frame[i] - mean;
    }

    let mut corrs = [0.0f32; 256];
    let mut best_lag = 0usize;
    let mut best_corr = 0.0f32;

    for lag in min_lag..max_lag.min(corrs.len()) {
        let mut num = 0.0f32;
        let mut e1 = 0.0f32;
        let mut e2 = 0.0f32;
        let span = len - lag;
        for i in 0..span {
            let a = centered[i];
            let b = centered[i + lag];
            num += a * b;
            e1 += a * a;
            e2 += b * b;
        }
        let denom = (e1 * e2).sqrt();
        let c = if denom > 1e-8 { num / denom } else { 0.0 };
        corrs[lag] = c;
        if c > best_corr {
            best_corr = c;
            best_lag = lag;
        }
    }

    if best_corr < 0.52 || best_lag <= min_lag || best_lag + 1 >= max_lag.min(corrs.len()) {
        return None;
    }

    // Pick first strong peak >= 0.90 * best_corr to avoid sub-harmonic (octave-down) errors
    let threshold = best_corr * 0.90;
    let mut chosen_lag = best_lag;
    for lag in (min_lag + 1)..best_lag {
        let c = corrs[lag];
        if c >= threshold && c >= corrs[lag - 1] && c >= corrs[lag + 1] {
            chosen_lag = lag;
            break;
        }
    }

    // Parabolic interpolation around peak
    let y0 = corrs[chosen_lag - 1];
    let y1 = corrs[chosen_lag];
    let y2 = corrs[chosen_lag + 1];
    let denom = y0 - 2.0 * y1 + y2;
    let delta = if denom.abs() > 1e-6 {
        (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5)
    } else {
        0.0
    };
    let refined_lag = chosen_lag as f32 + delta;
    if refined_lag <= 0.0 {
        return None;
    }
    Some(sample_rate / refined_lag)
}

fn median_filter_3(values: &[Option<f32>]) -> Vec<Option<f32>> {
    let mut out = Vec::with_capacity(values.len());
    for i in 0..values.len() {
        let mut buf = Vec::with_capacity(3);
        let lo = i.saturating_sub(1);
        let hi = (i + 1).min(values.len().saturating_sub(1));
        for &v in &values[lo..=hi] {
            if let Some(hz) = v {
                buf.push(hz);
            }
        }
        if values[i].is_some() && !buf.is_empty() {
            buf.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            out.push(Some(buf[buf.len() / 2]));
        } else {
            out.push(None);
        }
    }
    out
}

fn percentile(vals: &[f32], q: f32) -> f32 {
    if vals.is_empty() {
        return 0.0;
    }
    let mut sorted = vals.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let idx = ((sorted.len() - 1) as f32 * q.clamp(0.0, 1.0)).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn to_db(ratio: f32) -> f32 {
    20.0 * ratio.max(1e-5).log10()
}

fn semitones(freq: f32, base_freq: f32) -> f32 {
    if freq <= 0.0 || base_freq <= 0.0 {
        return 0.0;
    }
    12.0 * (freq / base_freq).log2()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synth_tone(freq_start: f32, freq_end: f32, amp: f32, dur_sec: f32) -> Vec<f32> {
        let n = (dur_sec * SAMPLE_RATE) as usize;
        let mut out = Vec::with_capacity(n);
        let mut phase = 0.0f32;
        for i in 0..n {
            let u = i as f32 / n.max(1) as f32;
            let f = freq_start + (freq_end - freq_start) * u;
            phase += std::f32::consts::TAU * f / SAMPLE_RATE;
            out.push(amp * (phase.sin() + 0.35 * (2.0 * phase).sin()));
        }
        out
    }

    #[test]
    fn detects_rising_pitch_question() {
        // 0.6s steady 145 Hz body + 0.35s rising 145 -> 225 Hz tail
        let mut pcm = synth_tone(145.0, 145.0, 0.08, 0.60);
        pcm.extend(synth_tone(145.0, 225.0, 0.08, 0.35));
        let words = vec![
            TimedWord { text: "Ты".into(), start: 0.0, end: 0.25, join: false },
            TimedWord { text: "уже".into(), start: 0.25, end: 0.55, join: false },
            TimedWord { text: "вышел.".into(), start: 0.55, end: 0.95, join: false },
        ];
        let mut base = SpeakerBaseline::default();
        let (text, _) = apply_prosody(&words, &pcm, &ProsodyConfig::default(), &mut base);
        assert_eq!(text, "Ты уже вышел?");
    }

    #[test]
    fn keeps_flat_statement_as_period() {
        let pcm = synth_tone(150.0, 138.0, 0.08, 0.90);
        let words = vec![
            TimedWord { text: "Я".into(), start: 0.0, end: 0.25, join: false },
            TimedWord { text: "уже".into(), start: 0.25, end: 0.55, join: false },
            TimedWord { text: "вышел.".into(), start: 0.55, end: 0.90, join: false },
        ];
        let mut base = SpeakerBaseline::default();
        let (text, _) = apply_prosody(&words, &pcm, &ProsodyConfig::default(), &mut base);
        assert_eq!(text, "Я уже вышел.");
    }

    #[test]
    fn detects_loud_exclamation_against_baseline() {
        let mut base = SpeakerBaseline::default();
        base.update(0.05, Some(150.0));
        base.update(0.05, Some(150.0));

        // 2.6x louder (~+8.3 dB above baseline)
        let pcm = synth_tone(170.0, 155.0, 0.19, 0.70);
        let words = vec![
            TimedWord { text: "Отличная".into(), start: 0.0, end: 0.35, join: false },
            TimedWord { text: "новость.".into(), start: 0.35, end: 0.70, join: false },
        ];
        let mut cfg = ProsodyConfig::default();
        cfg.emphasis_caps = false;
        let (text, _) = apply_prosody(&words, &pcm, &cfg, &mut base);
        assert_eq!(text, "Отличная новость!");
    }

    #[test]
    fn uppercases_only_emphatically_louder_word() {
        let mut pcm = Vec::new();
        pcm.extend(synth_tone(140.0, 140.0, 0.05, 0.30)); // Я
        pcm.extend(synth_tone(140.0, 140.0, 0.05, 0.30)); // просил
        pcm.extend(synth_tone(175.0, 175.0, 0.17, 0.35)); // СРОЧНО (+10.6 dB)
        pcm.extend(synth_tone(140.0, 135.0, 0.05, 0.30)); // отправить.

        let words = vec![
            TimedWord { text: "Я".into(), start: 0.0, end: 0.30, join: false },
            TimedWord { text: "просил".into(), start: 0.30, end: 0.60, join: false },
            TimedWord { text: "срочно".into(), start: 0.60, end: 0.95, join: false },
            TimedWord { text: "отправить.".into(), start: 0.95, end: 1.25, join: false },
        ];
        let mut base = SpeakerBaseline::default();
        let (text, _) = apply_prosody(&words, &pcm, &ProsodyConfig::default(), &mut base);
        assert_eq!(text, "Я просил СРОЧНО отправить!");
    }
}
