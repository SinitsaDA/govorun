use crate::diag;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream};
use std::sync::{Arc, Mutex};

const TARGET_SAMPLE_RATE: f64 = 16_000.0;

struct CaptureBuffer {
    samples: Vec<f32>,
    source_rate: f64,
    channels: usize,
    resample_pos: f64,
    prev_mono: Option<f32>,
    smoothed_level: f32,
    peak_level: f32,
}

impl CaptureBuffer {
    fn new(source_rate: u32, channels: u16) -> Self {
        Self {
            samples: Vec::with_capacity(16_000 * 10),
            source_rate: source_rate.max(8_000) as f64,
            channels: (channels as usize).max(1),
            resample_pos: 0.0,
            prev_mono: None,
            smoothed_level: 0.0,
            peak_level: 0.0,
        }
    }

    fn push_interleaved(&mut self, data: &[f32]) -> f32 {
        let ch = self.channels;
        let frames = data.len() / ch;
        if frames == 0 {
            return self.smoothed_level;
        }

        let mut sum_sq = 0.0f32;
        let step = self.source_rate / TARGET_SAMPLE_RATE;

        // Downmix to mono
        let mut mono = Vec::with_capacity(frames);
        for f in 0..frames {
            let mut acc = 0.0f32;
            let base = f * ch;
            for c in 0..ch {
                acc += data[base + c];
            }
            let s = acc / (ch as f32);
            sum_sq += s * s;
            mono.push(s);
        }

        if (self.source_rate - TARGET_SAMPLE_RATE).abs() < 1.0 {
            self.samples.extend_from_slice(&mono);
        } else {
            // Streaming linear resampler from source_rate -> 16 kHz
            let prev = self.prev_mono.unwrap_or(mono[0]);
            let total_len = mono.len() as f64;
            while self.resample_pos < total_len {
                let idx = self.resample_pos.floor() as isize;
                let frac = (self.resample_pos - idx as f64) as f32;
                let s0 = if idx <= 0 {
                    prev
                } else {
                    mono[(idx - 1) as usize]
                };
                let s1 = mono[(idx.clamp(0, mono.len() as isize - 1)) as usize];
                self.samples.push(s0 + (s1 - s0) * frac);
                self.resample_pos += step;
            }
            self.resample_pos -= total_len;
            self.prev_mono = mono.last().copied();
        }

        let rms = (sum_sq / frames as f32).sqrt();
        // Map typical voice RMS (~0.01..0.25) to visually expressive [0..1]
        let normalized = (rms * 5.2).clamp(0.0, 1.0);
        self.smoothed_level = self.smoothed_level * 0.62 + normalized * 0.38;
        if normalized > self.peak_level {
            self.peak_level = normalized;
        }
        self.smoothed_level
    }
}

#[derive(Clone)]
pub struct SampleReader {
    buffer: Arc<Mutex<CaptureBuffer>>,
    cursor: usize,
}

impl SampleReader {
    pub fn take_new_samples(&mut self) -> Vec<f32> {
        if let Ok(guard) = self.buffer.lock() {
            if self.cursor < guard.samples.len() {
                let slice = guard.samples[self.cursor..].to_vec();
                self.cursor = guard.samples.len();
                return slice;
            }
        }
        Vec::new()
    }
}

pub struct AudioRecorder {
    stream: Option<Stream>,
    buffer: Arc<Mutex<CaptureBuffer>>,
}

impl AudioRecorder {
    pub fn new() -> Self {
        Self {
            stream: None,
            buffer: Arc::new(Mutex::new(CaptureBuffer::new(16_000, 1))),
        }
    }

    pub fn list_input_devices() -> Vec<String> {
        let host = cpal::default_host();
        let Ok(devices) = host.input_devices() else {
            return Vec::new();
        };
        let mut names = Vec::new();
        for dev in devices {
            if let Ok(name) = dev.name() {
                if !name.trim().is_empty() && !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        names
    }

    pub fn start(
        &mut self,
        preferred_mic_name: &str,
        on_level: Arc<dyn Fn(f32) + Send + Sync>,
    ) -> Result<(), String> {
        self.stop_and_discard();

        let host = cpal::default_host();
        let device = if !preferred_mic_name.trim().is_empty() {
            host.input_devices()
                .ok()
                .and_then(|mut it| {
                    it.find(|d| {
                        d.name()
                            .map(|n| n == preferred_mic_name)
                            .unwrap_or(false)
                    })
                })
                .or_else(|| host.default_input_device())
        } else {
            host.default_input_device()
        }
        .ok_or_else(|| "Не найден микрофон. Подключите микрофон и повторите попытку.".to_string())?;

        let dev_name = device.name().unwrap_or_else(|_| "unknown".into());
        let default_cfg = device
            .default_input_config()
            .map_err(|e| format!("Не удалось получить конфигурацию микрофона: {e}"))?;

        let sample_rate = default_cfg.sample_rate().0;
        let channels = default_cfg.channels();
        let sample_format = default_cfg.sample_format();
        let config: cpal::StreamConfig = default_cfg.into();

        diag::log(format!(
            "Audio start: mic='{dev_name}', rate={sample_rate}Hz, ch={channels}, fmt={sample_format:?}"
        ));

        let buffer = Arc::new(Mutex::new(CaptureBuffer::new(sample_rate, channels)));
        self.buffer = buffer.clone();

        let err_fn = |err| {
            diag::log(format!("ERROR: Audio input stream error: {err}"));
        };

        let stream = match sample_format {
            SampleFormat::F32 => {
                let buf = buffer.clone();
                let cb = on_level.clone();
                device.build_input_stream(
                    &config,
                    move |data: &[f32], _| {
                        if let Ok(mut guard) = buf.lock() {
                            let level = guard.push_interleaved(data);
                            cb(level);
                        }
                    },
                    err_fn,
                    None,
                )
            }
            SampleFormat::F64 => {
                let buf = buffer.clone();
                let cb = on_level.clone();
                device.build_input_stream(
                    &config,
                    move |data: &[f64], _| {
                        let floats: Vec<f32> = data.iter().map(|&s| s as f32).collect();
                        if let Ok(mut guard) = buf.lock() {
                            let level = guard.push_interleaved(&floats);
                            cb(level);
                        }
                    },
                    err_fn,
                    None,
                )
            }
            SampleFormat::I16 => {
                let buf = buffer.clone();
                let cb = on_level.clone();
                device.build_input_stream(
                    &config,
                    move |data: &[i16], _| {
                        let floats: Vec<f32> =
                            data.iter().map(|&s| s as f32 / i16::MAX as f32).collect();
                        if let Ok(mut guard) = buf.lock() {
                            let level = guard.push_interleaved(&floats);
                            cb(level);
                        }
                    },
                    err_fn,
                    None,
                )
            }
            SampleFormat::I32 => {
                let buf = buffer.clone();
                let cb = on_level.clone();
                device.build_input_stream(
                    &config,
                    move |data: &[i32], _| {
                        let floats: Vec<f32> =
                            data.iter().map(|&s| s as f32 / i32::MAX as f32).collect();
                        if let Ok(mut guard) = buf.lock() {
                            let level = guard.push_interleaved(&floats);
                            cb(level);
                        }
                    },
                    err_fn,
                    None,
                )
            }
            SampleFormat::I8 => {
                let buf = buffer.clone();
                let cb = on_level.clone();
                device.build_input_stream(
                    &config,
                    move |data: &[i8], _| {
                        let floats: Vec<f32> =
                            data.iter().map(|&s| s as f32 / i8::MAX as f32).collect();
                        if let Ok(mut guard) = buf.lock() {
                            let level = guard.push_interleaved(&floats);
                            cb(level);
                        }
                    },
                    err_fn,
                    None,
                )
            }
            SampleFormat::U16 => {
                let buf = buffer.clone();
                let cb = on_level.clone();
                device.build_input_stream(
                    &config,
                    move |data: &[u16], _| {
                        let floats: Vec<f32> = data
                            .iter()
                            .map(|&s| (s as f32 - 32768.0) / 32768.0)
                            .collect();
                        if let Ok(mut guard) = buf.lock() {
                            let level = guard.push_interleaved(&floats);
                            cb(level);
                        }
                    },
                    err_fn,
                    None,
                )
            }
            SampleFormat::U32 => {
                let buf = buffer.clone();
                let cb = on_level.clone();
                device.build_input_stream(
                    &config,
                    move |data: &[u32], _| {
                        let floats: Vec<f32> = data
                            .iter()
                            .map(|&s| (s as f64 - 2_147_483_648.0) as f32 / 2_147_483_648.0)
                            .collect();
                        if let Ok(mut guard) = buf.lock() {
                            let level = guard.push_interleaved(&floats);
                            cb(level);
                        }
                    },
                    err_fn,
                    None,
                )
            }
            SampleFormat::U8 => {
                let buf = buffer.clone();
                let cb = on_level.clone();
                device.build_input_stream(
                    &config,
                    move |data: &[u8], _| {
                        let floats: Vec<f32> = data
                            .iter()
                            .map(|&s| (s as f32 - 128.0) / 128.0)
                            .collect();
                        if let Ok(mut guard) = buf.lock() {
                            let level = guard.push_interleaved(&floats);
                            cb(level);
                        }
                    },
                    err_fn,
                    None,
                )
            }
            other => {
                return Err(format!("Неподдерживаемый формат аудио микрофона: {other:?}"));
            }
        }
        .map_err(|e| format!("Не удалось запустить запись с микрофона: {e}"))?;

        stream
            .play()
            .map_err(|e| format!("Не удалось активировать поток микрофона: {e}"))?;

        self.stream = Some(stream);
        Ok(())
    }

    /// Returns an independent reader handle for live streaming chunks while recording.
    pub fn sample_reader(&self) -> SampleReader {
        SampleReader {
            buffer: self.buffer.clone(),
            cursor: 0,
        }
    }

    pub fn stop_and_collect(&mut self) -> (Vec<f32>, f32) {
        self.stream.take();
        if let Ok(mut guard) = self.buffer.lock() {
            let peak = guard.peak_level;
            let samples = std::mem::take(&mut guard.samples);
            diag::log(format!(
                "Audio stop: {} samples ({:.2}s), peak_level={:.2}",
                samples.len(),
                samples.len() as f64 / 16_000.0,
                peak
            ));
            (samples, peak)
        } else {
            (Vec::new(), 0.0)
        }
    }

    pub fn stop_and_discard(&mut self) {
        self.stream.take();
        if let Ok(mut guard) = self.buffer.lock() {
            guard.samples.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resamples_48k_stereo_to_16k_mono() {
        let mut buf = CaptureBuffer::new(48_000, 2);
        // 4800 stereo frames = 0.1 s -> ~1600 mono frames at 16 kHz
        let input = vec![0.5f32; 4800 * 2];
        let level = buf.push_interleaved(&input);
        assert!((1595..=1605).contains(&buf.samples.len()));
        assert!(level > 0.0);
        assert!((buf.samples[100] - 0.5).abs() < 1e-4);
    }
}
