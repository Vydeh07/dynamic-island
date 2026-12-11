use windows::core::Result;

use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender};

use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;

use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};

use std::ptr::null;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioState {
    pub volume: u8,
    pub muted: bool,
}

struct ComGuard;

impl ComGuard {
    fn new() -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        }

        Ok(Self)
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

fn get_endpoint() -> Result<IAudioEndpointVolume> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;

        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;

        let endpoint: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;

        Ok(endpoint)
    }
}

pub fn get_audio_state() -> Result<AudioState> {
    let _com = ComGuard::new()?;

    let endpoint = get_endpoint()?;

    unsafe {
        let volume = endpoint.GetMasterVolumeLevelScalar()?;

        let muted = endpoint.GetMute()?.as_bool();

        Ok(AudioState {
            volume: (volume.clamp(0.0, 1.0) * 100.0).round() as u8,

            muted,
        })
    }
}

#[allow(dead_code)]
pub fn set_volume(volume: u8) -> Result<()> {
    let _com = ComGuard::new()?;

    let endpoint = get_endpoint()?;

    let scalar = volume.min(100) as f32 / 100.0;

    unsafe {
        endpoint.SetMasterVolumeLevelScalar(scalar, null())?;
    }

    Ok(())
}

#[allow(dead_code)]
pub fn set_muted(muted: bool) -> Result<()> {
    let _com = ComGuard::new()?;

    let endpoint = get_endpoint()?;

    unsafe {
        endpoint.SetMute(muted, null())?;
    }

    Ok(())
}

pub fn toggle_mute() -> Result<()> {
    let _com = ComGuard::new()?;

    let endpoint = get_endpoint()?;

    unsafe {
        let muted = endpoint.GetMute()?.as_bool();

        endpoint.SetMute(!muted, null())?;
    }

    Ok(())
}

thread_local! {
    static CACHED_AUDIO: std::cell::Cell<Option<AudioState>> =
        const { std::cell::Cell::new(None) };
}

// Retrieve the cached state without calling Windows.
pub fn cached_state() -> Option<AudioState> {
    CACHED_AUDIO.with(|state| state.get())
}

// Refresh the cache and report whether anything changed.
pub fn refresh_cached_state() -> bool {
    let updated = get_audio_state().ok();

    CACHED_AUDIO.with(|state| {
        let previous = state.get();

        state.set(updated);

        previous != updated
    })
}

// Change volume using the slider.
pub fn set_slider_volume(volume: u8) -> Result<()> {
    let volume = volume.min(100);

    if let Some(current) = cached_state() {
        if current.volume == volume && !current.muted {
            return Ok(());
        }
    }

    let _com = ComGuard::new()?;

    let endpoint = get_endpoint()?;

    unsafe {
        endpoint.SetMasterVolumeLevelScalar(volume as f32 / 100.0, null())?;

        if endpoint.GetMute()?.as_bool() {
            endpoint.SetMute(false, null())?;
        }

        let actual_volume = endpoint.GetMasterVolumeLevelScalar()?;

        let muted = endpoint.GetMute()?.as_bool();

        CACHED_AUDIO.with(|state| {
            state.set(Some(AudioState {
                volume: (actual_volume.clamp(0.0, 1.0) * 100.0).round() as u8,

                muted,
            }));
        });
    }

    Ok(())
}

pub fn toggle_cached_mute() -> Result<()> {
    toggle_mute()?;

    refresh_cached_state();

    Ok(())
}
