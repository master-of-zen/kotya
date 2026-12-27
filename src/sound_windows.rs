use crate::motion::Action;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
use windows::{
    Win32::{
        Media::Audio::{
            Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator, PlaySoundA,
            SND_MEMORY, SND_NODEFAULT, SND_SYNC, eMultimedia, eRender,
        },
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize,
        },
    },
    core::{PCSTR, Result},
};

fn output_level(devices: &IMMDeviceEnumerator) -> Result<(f32, bool)> {
    // SAFETY: The watcher owns all COM interfaces on its initialized thread.
    unsafe {
        let output = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let volume: IAudioEndpointVolume = output.Activate(CLSCTX_INPROC_SERVER, None)?;
        Ok((
            volume.GetMasterVolumeLevelScalar()?,
            volume.GetMute()?.as_bool(),
        ))
    }
}

/// Observe the default playback endpoint. No capture stream is opened.
pub fn watch_volume() -> Arc<AtomicBool> {
    let changed = Arc::new(AtomicBool::new(false));
    let flag = Arc::downgrade(&changed);
    thread::spawn(move || {
        // SAFETY: Balance each successful initialization after dropping the
        // enumerator, even if Windows has no audio service or output device.
        unsafe {
            if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
                return;
            }
            if let Ok(devices) = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER) {
                let mut previous = None;
                while let Some(flag) = flag.upgrade() {
                    // Resolve the current default again after device changes.
                    let current = output_level(&devices).ok();
                    if previous.is_some() && current.is_some() && current != previous {
                        flag.store(true, Ordering::Relaxed);
                    }
                    previous = current;
                    thread::sleep(Duration::from_millis(200));
                }
            }
            CoUninitialize();
        }
    });
    changed
}

// Both bundled clips are signed 16-bit PCM. Keep the RIFF metadata intact
// and adjust only this copy of the samples, leaving Windows' volume alone.
fn scaled_wav(wav: &[u8], gain: f64) -> Option<Vec<u8>> {
    let mut clip = wav.to_vec();
    let data = wav.windows(4).position(|tag| tag == b"data")? + 8;
    let len = u32::from_le_bytes(wav.get(data - 4..data)?.try_into().ok()?) as usize;
    let pcm = clip.get_mut(data..data + len)?;
    for sample in pcm.as_chunks_mut::<2>().0 {
        *sample = ((f64::from(i16::from_le_bytes(*sample)) * gain) as i16).to_le_bytes();
    }
    Some(clip)
}

pub fn play(action: Action, gain: f64) {
    let wav: &'static [u8] = match action {
        Action::Meow => include_bytes!("../assets/meow.wav"),
        Action::Purr => include_bytes!("../assets/purr.wav"),
        _ => return,
    };
    if !gain.is_finite() || gain <= 0. {
        return;
    }
    thread::spawn(move || {
        if let Some(clip) = scaled_wav(wav, gain.min(1.)) {
            // SAFETY: SND_MEMORY reads the complete bundled WAV. Synchronous
            // playback on this worker keeps the buffer alive until return.
            unsafe {
                let _ = PlaySoundA(
                    PCSTR(clip.as_ptr()),
                    None,
                    SND_MEMORY | SND_NODEFAULT | SND_SYNC,
                );
            }
        }
    });
}
#[test]
fn gain_preserves_format_and_only_scales_pcm() {
    for wav in [
        include_bytes!("../assets/meow.wav").as_slice(),
        include_bytes!("../assets/purr.wav").as_slice(),
    ] {
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(scaled_wav(wav, 1.).unwrap(), wav);
        let offset = wav.windows(4).position(|p| p == b"data").unwrap() + 8;
        let silent = scaled_wav(wav, 0.).unwrap();
        assert_eq!(&silent[..offset], &wav[..offset]);
        assert!(silent[offset..].iter().all(|&v| v == 0));
        let half = scaled_wav(wav, 0.5).unwrap();
        assert_eq!(&half[..offset], &wav[..offset]);
        assert_ne!(&half[offset..], &wav[offset..]);
        for (out, orig) in half[offset..]
            .as_chunks::<2>()
            .0
            .iter()
            .zip(wav[offset..].as_chunks::<2>().0)
        {
            assert_eq!(i16::from_le_bytes(*out), i16::from_le_bytes(*orig) / 2);
        }
        assert!(scaled_wav(&wav[..wav.len() - 1], 1.).is_none());
    }
}
