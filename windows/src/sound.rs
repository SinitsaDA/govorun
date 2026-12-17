use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy)]
pub enum SoundCue {
    Start,
    Stop,
    Cancel,
    Error,
}

static MUTED_BY_GOVORUN: AtomicBool = AtomicBool::new(false);

fn synth_wav(notes: &[(f32, u32)], volume: f32) -> Vec<u8> {
    const SAMPLE_RATE: u32 = 22_050;
    let mut pcm: Vec<i16> = Vec::new();
    for &(freq, ms) in notes {
        let count = (SAMPLE_RATE * ms / 1000) as usize;
        let fade = (count / 5).max(1);
        for i in 0..count {
            let t = i as f32 / SAMPLE_RATE as f32;
            let env = if i < fade {
                i as f32 / fade as f32
            } else if i > count - fade {
                (count - i) as f32 / fade as f32
            } else {
                1.0
            };
            let s = (2.0 * std::f32::consts::PI * freq * t).sin() * env * volume;
            pcm.push((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16);
        }
    }

    let data_bytes = (pcm.len() * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for s in pcm {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    wav
}

fn wav_for(cue: SoundCue) -> &'static [u8] {
    static START: OnceLock<Vec<u8>> = OnceLock::new();
    static STOP: OnceLock<Vec<u8>> = OnceLock::new();
    static CANCEL: OnceLock<Vec<u8>> = OnceLock::new();
    static ERROR: OnceLock<Vec<u8>> = OnceLock::new();

    match cue {
        SoundCue::Start => START.get_or_init(|| synth_wav(&[(660.0, 55), (880.0, 75)], 0.22)),
        SoundCue::Stop => STOP.get_or_init(|| synth_wav(&[(820.0, 55), (620.0, 75)], 0.20)),
        SoundCue::Cancel => CANCEL.get_or_init(|| synth_wav(&[(440.0, 70), (330.0, 90)], 0.18)),
        SoundCue::Error => ERROR.get_or_init(|| synth_wav(&[(300.0, 90), (240.0, 120)], 0.24)),
    }
}

pub fn play(cue: SoundCue) {
    let data = wav_for(cue);
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Media::Audio::{
            PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT,
        };
        PlaySoundW(
            data.as_ptr() as *const u16,
            std::ptr::null_mut(),
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
        );
    }
    #[cfg(not(windows))]
    let _ = data;
}

/// Mutes default Windows speaker/headphone output while dictating (only if not already muted).
pub fn mute_output_if_needed() {
    #[cfg(windows)]
    {
        if MUTED_BY_GOVORUN.load(Ordering::SeqCst) {
            return;
        }
        if let Ok(was_muted) = set_endpoint_mute(true) {
            if !was_muted {
                MUTED_BY_GOVORUN.store(true, Ordering::SeqCst);
            }
        }
    }
}

/// Restores speaker/headphone output ONLY if Govorun was the one who muted it.
pub fn restore_output_mute_if_needed() {
    #[cfg(windows)]
    {
        if MUTED_BY_GOVORUN.swap(false, Ordering::SeqCst) {
            let _ = set_endpoint_mute(false);
        }
    }
}

#[cfg(windows)]
fn set_endpoint_mute(mute: bool) -> windows::core::Result<bool> {
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{
        IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender,
    };
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    };

    unsafe {
        let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        let should_uninit = hr.is_ok();
        let res = (|| -> windows::core::Result<bool> {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
            let was_muted = volume.GetMute()?.as_bool();
            if was_muted != mute {
                volume.SetMute(mute, std::ptr::null())?;
            }
            Ok(was_muted)
        })();
        if should_uninit {
            CoUninitialize();
        }
        res
    }
}
