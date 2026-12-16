use super::engine::AudioEngine;
use crate::config::AudioOutputConfig;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, Device, SampleFormat, Stream, StreamConfig, SupportedBufferSize};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub name: String,
    pub is_default: bool,
    pub max_channels: u16,
    pub default_sample_rate: u32,
    pub supported_sample_rates: Vec<u32>,
    pub min_buffer_size: Option<u32>,
    pub max_buffer_size: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceList {
    pub default_device_name: Option<String>,
    pub devices: Vec<AudioDeviceInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioEngineStatus {
    pub active_device_name: String,
    pub is_system_default: bool,
    pub sample_rate: u32,
    pub channels: u16,
    pub channel_pair: usize,
    pub buffer_size_label: String,
    pub fallback_warning: Option<String>,
}

impl Default for AudioEngineStatus {
    fn default() -> Self {
        Self {
            active_device_name: "System Default".to_string(),
            is_system_default: true,
            sample_rate: 48000,
            channels: 2,
            channel_pair: 0,
            buffer_size_label: "Auto".to_string(),
            fallback_warning: None,
        }
    }
}

/// Maps stereo (l, r) onto 1ch mono, 2ch stereo, or multi-channel interface pair.
#[inline]
pub fn write_routed_frame(out: &mut [f32], l: f32, r: f32, channel_pair: usize) {
    let ch = out.len();
    if ch == 0 {
        return;
    }
    if ch == 1 {
        out[0] = 0.5 * (l + r);
        return;
    }
    if ch == 2 {
        out[0] = l;
        out[1] = r;
        return;
    }
    for s in out.iter_mut() {
        *s = 0.0;
    }
    let base = (channel_pair * 2).min(ch.saturating_sub(2));
    out[base] = l;
    out[base + 1] = r;
}

pub fn enumerate_output_devices() -> AudioDeviceList {
    let host = cpal::default_host();
    let default_dev = host.default_output_device();
    let default_name = default_dev.as_ref().and_then(|d| d.name().ok());

    let mut devices = Vec::new();
    if let Ok(iter) = host.output_devices() {
        for dev in iter {
            let Ok(name) = dev.name() else { continue };
            let is_default = default_name.as_deref() == Some(name.as_str());
            let def_cfg = dev.default_output_config().ok();
            let mut max_channels = def_cfg.as_ref().map(|c| c.channels()).unwrap_or(2);
            let default_sample_rate = def_cfg.as_ref().map(|c| c.sample_rate().0).unwrap_or(48000);

            let mut rate_set = std::collections::BTreeSet::new();
            let mut min_buf: Option<u32> = None;
            let mut max_buf: Option<u32> = None;

            if let Ok(configs) = dev.supported_output_configs() {
                for range in configs {
                    max_channels = max_channels.max(range.channels());
                    for candidate in [44100_u32, 48000, 88200, 96000] {
                        if candidate >= range.min_sample_rate().0 && candidate <= range.max_sample_rate().0 {
                            rate_set.insert(candidate);
                        }
                    }
                    if let SupportedBufferSize::Range { min, max } = range.buffer_size() {
                        min_buf = Some(min_buf.map_or(*min, |m| m.min(*min)));
                        max_buf = Some(max_buf.map_or(*max, |m| m.max(*max)));
                    }
                }
            }
            if rate_set.is_empty() {
                rate_set.insert(default_sample_rate);
            }

            devices.push(AudioDeviceInfo {
                name,
                is_default,
                max_channels,
                default_sample_rate,
                supported_sample_rates: rate_set.into_iter().collect(),
                min_buffer_size: min_buf,
                max_buffer_size: max_buf,
            });
        }
    }

    devices.sort_by(|a, b| b.is_default.cmp(&a.is_default).then_with(|| a.name.cmp(&b.name)));
    AudioDeviceList {
        default_device_name: default_name,
        devices,
    }
}

fn resolve_device(requested_name: Option<&str>) -> (Option<Device>, bool, Option<String>) {
    let host = cpal::default_host();
    if let Some(target) = requested_name {
        if let Ok(mut iter) = host.output_devices() {
            if let Some(dev) = iter.find(|d| d.name().ok().as_deref() == Some(target)) {
                return (Some(dev), false, None);
            }
        }
        // Requested interface or headset disconnected: fall back to System Default cleanly.
        let warn = format!("Output device \"{}\" unavailable. Switched to System Default.", target);
        return (host.default_output_device(), true, Some(warn));
    }
    (host.default_output_device(), true, None)
}

fn negotiate_stream_config(
    device: &Device,
    requested: &AudioOutputConfig,
) -> Result<(StreamConfig, SampleFormat, String), String> {
    let default_cfg = device
        .default_output_config()
        .map_err(|e| format!("Failed to read device format: {e}"))?;
    let default_sr = default_cfg.sample_rate().0;
    let default_ch = default_cfg.channels();
    let default_fmt = default_cfg.sample_format();

    let mut chosen_sr = default_sr;
    let mut chosen_ch = default_ch;
    let mut chosen_fmt = default_fmt;
    let mut chosen_buf = BufferSize::Default;
    let mut buf_label = "Auto".to_string();

    if let Ok(configs) = device.supported_output_configs() {
        let all_ranges: Vec<_> = configs.collect();
        if let Some(req_sr) = requested.sample_rate {
            if let Some(matched) = all_ranges.iter().find(|r| {
                r.channels() == default_ch
                    && req_sr >= r.min_sample_rate().0
                    && req_sr <= r.max_sample_rate().0
            }) {
                chosen_sr = req_sr;
                chosen_fmt = matched.sample_format();
            } else if let Some(matched) = all_ranges
                .iter()
                .find(|r| req_sr >= r.min_sample_rate().0 && req_sr <= r.max_sample_rate().0)
            {
                chosen_sr = req_sr;
                chosen_ch = matched.channels();
                chosen_fmt = matched.sample_format();
            }
        }

        if let Some(req_buf) = requested.buffer_size {
            if let Some(range) = all_ranges
                .iter()
                .find(|r| chosen_sr >= r.min_sample_rate().0 && chosen_sr <= r.max_sample_rate().0)
            {
                if let SupportedBufferSize::Range { min, max } = range.buffer_size() {
                    let clamped = req_buf.clamp(*min, *max);
                    chosen_buf = BufferSize::Fixed(clamped);
                    buf_label = format!("{clamped} smp");
                }
            }
        }
    }

    let cfg = StreamConfig {
        channels: chosen_ch,
        sample_rate: cpal::SampleRate(chosen_sr),
        buffer_size: chosen_buf,
    };
    Ok((cfg, chosen_fmt, buf_label))
}

pub struct OutputManager {
    stream: Option<Stream>,
    pub status: AudioEngineStatus,
}

impl OutputManager {
    pub fn new() -> Self {
        Self {
            stream: None,
            status: AudioEngineStatus::default(),
        }
    }

    pub fn build_stream(
        &mut self,
        engine: Arc<Mutex<AudioEngine>>,
        out_cfg: &AudioOutputConfig,
        stream_error_flag: Arc<AtomicBool>,
    ) -> Result<AudioEngineStatus, String> {
        // Drop previous stream cleanly before opening the next one.
        self.stream = None;

        let (maybe_dev, is_default, mut warning) = resolve_device(out_cfg.device_name.as_deref());
        let Some(device) = maybe_dev else {
            let err = "No Windows audio output device detected.".to_string();
            self.status.fallback_warning = Some(err.clone());
            return Err(err);
        };

        let active_name = device.name().unwrap_or_else(|_| "Audio Device".to_string());
        let (stream_cfg, sample_fmt, buf_label) = negotiate_stream_config(&device, out_cfg)?;

        if let Some(req_sr) = out_cfg.sample_rate {
            if req_sr != stream_cfg.sample_rate.0 && warning.is_none() {
                warning = Some(format!(
                    "{} Hz is locked by Windows shared mode; running at {} Hz.",
                    req_sr, stream_cfg.sample_rate.0
                ));
            }
        }

        let channels = stream_cfg.channels as usize;
        let pair = out_cfg.channel_pair;
        {
            let mut eng = engine.lock();
            eng.set_sample_rate(stream_cfg.sample_rate.0 as f32);
            eng.dsp.transition_gain.snap(0.0);
            eng.dsp.transition_gain.set_target(1.0);
        }

        let err_flag = Arc::clone(&stream_error_flag);
        let err_cb = move |_err: cpal::StreamError| {
            err_flag.store(true, Ordering::Release);
        };

        let stream = match sample_fmt {
            SampleFormat::F32 => {
                let eng_ref = Arc::clone(&engine);
                device.build_output_stream(
                    &stream_cfg,
                    move |data: &mut [f32], _| {
                        let mut eng = eng_ref.lock();
                        for frame in data.chunks_mut(channels) {
                            let (l, r) = eng.render_stereo_frame();
                            write_routed_frame(frame, l, r, pair);
                        }
                    },
                    err_cb,
                    None,
                )
            }
            SampleFormat::I16 => {
                let eng_ref = Arc::clone(&engine);
                device.build_output_stream(
                    &stream_cfg,
                    move |data: &mut [i16], _| {
                        let mut eng = eng_ref.lock();
                        let mut scratch = [0.0_f32; 16];
                        let ch_clamped = channels.min(16);
                        for frame in data.chunks_mut(channels) {
                            let (l, r) = eng.render_stereo_frame();
                            write_routed_frame(&mut scratch[..ch_clamped], l, r, pair);
                            for (dst, src) in frame.iter_mut().zip(scratch.iter()) {
                                *dst = (src.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                            }
                        }
                    },
                    err_cb,
                    None,
                )
            }
            SampleFormat::U16 => {
                let eng_ref = Arc::clone(&engine);
                device.build_output_stream(
                    &stream_cfg,
                    move |data: &mut [u16], _| {
                        let mut eng = eng_ref.lock();
                        let mut scratch = [0.0_f32; 16];
                        let ch_clamped = channels.min(16);
                        for frame in data.chunks_mut(channels) {
                            let (l, r) = eng.render_stereo_frame();
                            write_routed_frame(&mut scratch[..ch_clamped], l, r, pair);
                            for (dst, src) in frame.iter_mut().zip(scratch.iter()) {
                                let norm = (src.clamp(-1.0, 1.0) * 0.5 + 0.5) * u16::MAX as f32;
                                *dst = norm as u16;
                            }
                        }
                    },
                    err_cb,
                    None,
                )
            }
            other => return Err(format!("Unsupported sample format: {other:?}")),
        }
        .map_err(|e| format!("Could not open audio stream on \"{active_name}\": {e}"))?;

        stream
            .play()
            .map_err(|e| format!("Failed to start audio stream on \"{active_name}\": {e}"))?;

        self.stream = Some(stream);
        self.status = AudioEngineStatus {
            active_device_name: active_name,
            is_system_default: is_default,
            sample_rate: stream_cfg.sample_rate.0,
            channels: stream_cfg.channels,
            channel_pair: if channels > 2 {
                pair.min((channels / 2).saturating_sub(1))
            } else {
                0
            },
            buffer_size_label: buf_label,
            fallback_warning: warning,
        };
        Ok(self.status.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multichannel_interface_routes_to_selected_pair_only() {
        let mut frame = [9.0_f32; 6];
        write_routed_frame(&mut frame, 0.42, -0.37, 1);
        assert_eq!(frame[0], 0.0);
        assert_eq!(frame[1], 0.0);
        assert!((frame[2] - 0.42).abs() < 1e-6);
        assert!((frame[3] + 0.37).abs() < 1e-6);
        assert_eq!(frame[4], 0.0);
        assert_eq!(frame[5], 0.0);
    }
}
