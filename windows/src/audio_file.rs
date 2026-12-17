use std::fs::File;
use std::path::Path;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

const TARGET_RATE: f64 = 16_000.0;
const MAX_DURATION_SECS: f64 = 3600.0; // 60 minutes safety cap

/// Decodes any supported audio file (.mp3, .wav, .ogg, .flac, .m4a, .aac, .mp4)
/// into 16 kHz mono f32 PCM samples suitable for `tinyasr`.
pub fn decode_audio_file_to_16k_mono(path: &Path) -> Result<(Vec<f32>, f64), String> {
    let file = File::open(path).map_err(|e| format!("Не удалось открыть файл: {e}"))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| {
            format!("Неподдерживаемый формат аудио (поддерживаются mp3, wav, ogg, flac, m4a, aac): {e}")
        })?;

    let mut format = probed.format;
    let track = format
        .default_track()
        .ok_or_else(|| "В файле не найдена аудиодорожка.".to_string())?;
    let track_id = track.id;
    let mut source_rate = track.codec_params.sample_rate.unwrap_or(16_000) as f64;

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Не удалось инициализировать декодер аудио: {e}"))?;

    let mut mono_raw: Vec<f32> = Vec::new();
    let max_raw_samples = (source_rate.max(8_000.0) * MAX_DURATION_SECS) as usize;

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(Error::IoError(_)) => break,
            Err(Error::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(e) => return Err(format!("Ошибка чтения аудио: {e}")),
        };
        if packet.track_id() != track_id {
            continue;
        }

        match decoder.decode(&packet) {
            Ok(decoded) => {
                let spec = *decoded.spec();
                if spec.rate > 0 {
                    source_rate = spec.rate as f64;
                }
                let channels = spec.channels.count().max(1);
                let mut sample_buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
                sample_buf.copy_interleaved_ref(decoded);
                let samples = sample_buf.samples();
                if channels == 1 {
                    mono_raw.extend_from_slice(samples);
                } else {
                    for frame in samples.chunks_exact(channels) {
                        let sum: f32 = frame.iter().sum();
                        mono_raw.push(sum / channels as f32);
                    }
                }
                if mono_raw.len() >= max_raw_samples {
                    break;
                }
            }
            Err(Error::DecodeError(_)) => continue,
            Err(Error::IoError(_)) => break,
            Err(e) => return Err(format!("Ошибка декодирования аудио: {e}")),
        }
    }

    if mono_raw.is_empty() {
        return Err("Аудиофайл пустой или не содержит звука.".into());
    }

    let pcm_16k = resample_to_16k(&mono_raw, source_rate);
    let duration_sec = pcm_16k.len() as f64 / TARGET_RATE;
    Ok((pcm_16k, duration_sec))
}

fn resample_to_16k(input: &[f32], source_rate: f64) -> Vec<f32> {
    if (source_rate - TARGET_RATE).abs() < 1.0 || input.len() < 2 {
        return input.to_vec();
    }
    let step = source_rate / TARGET_RATE;
    let out_len = ((input.len() as f64) / step).ceil() as usize;
    let mut out = Vec::with_capacity(out_len);
    let mut pos = 0.0f64;
    let last = input.len() - 1;
    while pos < input.len() as f64 {
        let i0 = (pos.floor() as usize).min(last);
        let i1 = (i0 + 1).min(last);
        let frac = (pos - i0 as f64) as f32;
        out.push(input[i0] + (input[i1] - input[i0]) * frac);
        pos += step;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resamples_48k_to_16k_accurately() {
        let input = vec![0.5f32; 48_000];
        let out = resample_to_16k(&input, 48_000.0);
        assert!((out.len() as i32 - 16_000).abs() <= 2);
        assert!((out[100] - 0.5).abs() < 1e-4);
    }
}
