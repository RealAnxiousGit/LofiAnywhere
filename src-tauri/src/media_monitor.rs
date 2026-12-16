use crate::audio::AudioHost;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use windows::core::{Interface, PWSTR};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{
    eCommunications, eConsole, eRender, AudioSessionStateActive, IAudioSessionControl2,
    IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

const BUILTIN_COMMS_EXES: &[&str] = &[
    "discord.exe",
    "discordptb.exe",
    "discordcanary.exe",
    "vesktop.exe",
    "zoom.exe",
    "ts3client_win64.exe",
    "ts3client_win32.exe",
    "teamspeak.exe",
    "telegram.exe",
    "ms-teams.exe",
    "teams.exe",
    "slack.exe",
    "skype.exe",
    "mumble.exe",
    "guilded.exe",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaPauseAction {
    NoChange,
    AutoPause,
    AutoResume,
}

pub fn is_comms_exe(exe_name: &str, custom_apps: &[String]) -> bool {
    let lower = exe_name.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return false;
    }
    if BUILTIN_COMMS_EXES.iter().any(|&c| c == lower) {
        return true;
    }
    custom_apps.iter().any(|entry| {
        let mut norm = entry.trim().to_ascii_lowercase();
        if norm.is_empty() {
            return false;
        }
        if !norm.ends_with(".exe") {
            norm.push_str(".exe");
        }
        norm == lower || entry.trim().eq_ignore_ascii_case(exe_name.trim())
    })
}

pub fn compute_attenuation_gain(active: bool, strength: f32) -> f32 {
    if !active {
        return 1.0;
    }
    let s = strength.clamp(0.0, 1.0);
    (1.0 - s * 0.95).clamp(0.05, 1.0)
}

pub fn next_media_pause_state(
    other_media_playing: bool,
    enabled: bool,
    currently_playing: bool,
    auto_paused: bool,
    quiet_ms: u64,
) -> MediaPauseAction {
    if !enabled {
        return if auto_paused {
            MediaPauseAction::AutoResume
        } else {
            MediaPauseAction::NoChange
        };
    }

    if other_media_playing {
        if currently_playing {
            MediaPauseAction::AutoPause
        } else {
            MediaPauseAction::NoChange
        }
    } else if auto_paused && !currently_playing && quiet_ms >= 1500 {
        MediaPauseAction::AutoResume
    } else {
        MediaPauseAction::NoChange
    }
}

fn process_exe_basename(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if !ok || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        Path::new(&full)
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
    }
}

fn device_id_string(dev: &IMMDevice) -> Option<String> {
    unsafe {
        let pw = dev.GetId().ok()?;
        let s = pw.to_string().ok();
        CoTaskMemFree(Some(pw.0 as *const _));
        s
    }
}

fn check_endpoint_speech(
    dev: &IMMDevice,
    is_dedicated_comm_device: bool,
    own_pid: u32,
    custom_apps: &[String],
) -> bool {
    unsafe {
        let Ok(mgr) = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
            return false;
        };
        let Ok(enum_sessions) = mgr.GetSessionEnumerator() else {
            return false;
        };
        let Ok(count) = enum_sessions.GetCount() else {
            return false;
        };
        for i in 0..count {
            let Ok(ctrl) = enum_sessions.GetSession(i) else {
                continue;
            };
            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            if ctrl2.GetState().ok() != Some(AudioSessionStateActive) {
                continue;
            }
            let pid = ctrl2.GetProcessId().unwrap_or(0);
            if pid == 0 || pid == own_pid {
                continue;
            }
            let matches = if is_dedicated_comm_device {
                true
            } else if let Some(exe) = process_exe_basename(pid) {
                is_comms_exe(&exe, custom_apps)
            } else {
                false
            };
            if !matches {
                continue;
            }
            if let Ok(meter) = ctrl.cast::<IAudioMeterInformation>() {
                if let Ok(peak) = meter.GetPeakValue() {
                    if peak > 0.018 {
                        return true;
                    }
                }
            }
        }
        false
    }
}

fn detect_comms_speech(enumerator: &IMMDeviceEnumerator, custom_apps: &[String]) -> bool {
    let own_pid = std::process::id();
    let console_dev = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok() };
    let comm_dev = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eCommunications).ok() };

    let console_id = console_dev.as_ref().and_then(device_id_string);
    let comm_id = comm_dev.as_ref().and_then(device_id_string);
    let comm_distinct = comm_id.is_some() && comm_id != console_id;

    if let Some(ref dev) = console_dev {
        if check_endpoint_speech(dev, false, own_pid, custom_apps) {
            return true;
        }
    }
    if comm_distinct {
        if let Some(ref dev) = comm_dev {
            if check_endpoint_speech(dev, true, own_pid, custom_apps) {
                return true;
            }
        }
    }
    false
}

fn detect_other_media_playing(
    mgr_opt: &mut Option<GlobalSystemMediaTransportControlsSessionManager>,
) -> bool {
    if mgr_opt.is_none() {
        if let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() {
            if let Ok(mgr) = op.get() {
                *mgr_opt = Some(mgr);
            }
        }
    }
    let Some(ref mgr) = mgr_opt else {
        return false;
    };
    let Ok(sessions) = mgr.GetSessions() else {
        *mgr_opt = None;
        return false;
    };
    let count = sessions.Size().unwrap_or(0);
    for i in 0..count {
        let Ok(session) = sessions.GetAt(i) else {
            continue;
        };
        let app_id = session
            .SourceAppUserModelId()
            .map(|h| h.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if app_id.contains("lofianywhere") {
            continue;
        }
        if let Ok(info) = session.GetPlaybackInfo() {
            if let Ok(status) = info.PlaybackStatus() {
                if status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing {
                    return true;
                }
            }
        }
    }
    false
}

pub fn start_media_monitor(app: AppHandle) {
    thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }

        let mut enumerator: Option<IMMDeviceEnumerator> =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok() };
        let mut gsmtc_mgr: Option<GlobalSystemMediaTransportControlsSessionManager> = None;

        let mut last_speech_at: Option<Instant> = None;
        let mut last_media_at: Option<Instant> = None;
        let mut was_ducked = false;

        loop {
            thread::sleep(Duration::from_millis(120));

            let audio = app.state::<AudioHost>();
            let out_cfg = audio.config.lock().audio_output.clone();

            // 1. Communication App Attenuation (WASAPI peak metering)
            let speech_now = if out_cfg.comm_attenuation_enabled {
                if enumerator.is_none() {
                    enumerator = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok() };
                }
                enumerator
                    .as_ref()
                    .map(|e| detect_comms_speech(e, &out_cfg.comm_apps))
                    .unwrap_or(false)
            } else {
                false
            };

            if speech_now {
                last_speech_at = Some(Instant::now());
            }

            let hold_active = out_cfg.comm_attenuation_enabled
                && last_speech_at
                    .map(|t| t.elapsed() < Duration::from_millis(900))
                    .unwrap_or(false);
            let target_gain = compute_attenuation_gain(hold_active, out_cfg.comm_attenuation_strength);
            audio.set_comm_attenuation(hold_active, target_gain);
            if hold_active != was_ducked {
                was_ducked = hold_active;
                let _ = app.emit("playback:changed", ());
            }

            // 2. Pause on Other Media (WinRT GSMTC)
            let other_playing = if out_cfg.pause_on_other_media {
                detect_other_media_playing(&mut gsmtc_mgr)
            } else {
                false
            };

            if other_playing {
                last_media_at = Some(Instant::now());
            }
            let quiet_ms = last_media_at
                .map(|t| t.elapsed().as_millis() as u64)
                .unwrap_or(9999);

            let action = {
                let eng = audio.engine.lock();
                next_media_pause_state(
                    other_playing,
                    out_cfg.pause_on_other_media,
                    eng.seq.is_playing,
                    eng.paused_by_media,
                    quiet_ms,
                )
            };

            match action {
                MediaPauseAction::AutoPause => {
                    let mut eng = audio.engine.lock();
                    if eng.seq.is_playing {
                        eng.set_playing(false);
                        eng.paused_by_media = true;
                        drop(eng);
                        let _ = app.emit("playback:changed", ());
                    }
                }
                MediaPauseAction::AutoResume => {
                    let mut eng = audio.engine.lock();
                    if !eng.seq.is_playing && eng.paused_by_media {
                        eng.set_playing(true);
                        eng.paused_by_media = false;
                        drop(eng);
                        let _ = app.emit("playback:changed", ());
                    }
                }
                MediaPauseAction::NoChange => {}
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comms_exe_matching_covers_builtin_and_custom() {
        let custom = vec!["chatter".to_string(), "MyVoip.exe".to_string()];
        assert!(is_comms_exe("Discord.exe", &custom));
        assert!(is_comms_exe("Zoom.exe", &custom));
        assert!(is_comms_exe("ts3client_win64.exe", &custom));
        assert!(is_comms_exe("Telegram.exe", &custom));
        assert!(is_comms_exe("chatter.exe", &custom));
        assert!(is_comms_exe("myvoip.exe", &custom));
        assert!(!is_comms_exe("Spotify.exe", &custom));
    }

    #[test]
    fn attenuation_gain_scales_with_strength() {
        assert!((compute_attenuation_gain(false, 0.9) - 1.0).abs() < 1e-6);
        assert!((compute_attenuation_gain(true, 0.0) - 1.0).abs() < 1e-6);
        let mid = compute_attenuation_gain(true, 0.70);
        assert!(mid > 0.25 && mid < 0.40);
        assert!((compute_attenuation_gain(true, 1.0) - 0.05).abs() < 1e-6);
    }

    #[test]
    fn media_pause_respects_grace_delay_and_manual_pause() {
        // Auto-pauses when external media starts playing
        assert_eq!(
            next_media_pause_state(true, true, true, false, 0),
            MediaPauseAction::AutoPause
        );
        // Does not auto-resume before 1500ms quiet grace period
        assert_eq!(
            next_media_pause_state(false, true, false, true, 800),
            MediaPauseAction::NoChange
        );
        // Auto-resumes once quiet >= 1500ms if auto-paused
        assert_eq!(
            next_media_pause_state(false, true, false, true, 1600),
            MediaPauseAction::AutoResume
        );
        // Never overrides manual pause (auto_paused == false)
        assert_eq!(
            next_media_pause_state(false, true, false, false, 5000),
            MediaPauseAction::NoChange
        );
    }
}
