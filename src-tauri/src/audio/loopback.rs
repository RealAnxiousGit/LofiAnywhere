use super::dsp::{snapshot_oscilloscope_ring, OSCILLOSCOPE_LEN, OSC_RAW_LEN};
use super::shake::{ShakeAnalyzer, ShakeSignal};
use crate::window::monotonic_ms_now;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, SampleFormat, Stream, StreamConfig};
use parking_lot::Mutex;
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

const SILENCE_TIMEOUT_MS: u64 = 140;

struct LoopbackState {
    ring: Vec<f32>,
    pos: usize,
    sr: f32,
    lp_state: f32,
    agc_gain: f32,
    vibe_rms: f32,
    vibe_kick_energy: f32,
    shake: ShakeAnalyzer,
}

pub struct LoopbackBuffer {
    inner: Mutex<LoopbackState>,
    last_packet_ms: AtomicU64,
}

impl LoopbackBuffer {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(LoopbackState {
                ring: vec![0.0; OSC_RAW_LEN],
                pos: 0,
                sr: 48000.0,
                lp_state: 0.0,
                agc_gain: 1.0,
                vibe_rms: 0.0,
                vibe_kick_energy: 0.0,
                shake: ShakeAnalyzer::new(48000.0),
            }),
            last_packet_ms: AtomicU64::new(0),
        }
    }

    pub fn clear(&self) {
        let mut st = self.inner.lock();
        st.ring.fill(0.0);
        st.pos = 0;
        st.lp_state = 0.0;
        st.agc_gain = 1.0;
        st.vibe_rms = 0.0;
        st.vibe_kick_energy = 0.0;
        st.shake.reset();
        self.last_packet_ms.store(0, Ordering::Release);
    }

    pub fn push_mono_samples(&self, samples: &[f32], sr: f32, now_ms: u64) {
        if samples.is_empty() {
            return;
        }
        let sr = sr.max(8000.0);
        let lp_alpha = 1.0 - (-TAU * 135.0 / sr).exp();
        let n = samples.len() as f32;

        let mut sq_sum = 0.0_f32;
        for &raw in samples {
            let s = if raw.is_finite() {
                raw.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            sq_sum += s * s;
        }
        let raw_rms = (sq_sum / n).sqrt();

        let mut st = self.inner.lock();
        if (st.sr - sr).abs() > 1.0 {
            st.shake.set_sample_rate(sr);
        }
        st.sr = sr;
        let target_gain = if raw_rms > 0.008 {
            (0.24 / raw_rms).clamp(1.0, 2.6)
        } else {
            1.0
        };
        st.agc_gain = if target_gain > st.agc_gain {
            st.agc_gain * 0.90 + target_gain * 0.10
        } else {
            st.agc_gain * 0.80 + target_gain * 0.20
        };
        let gain = st.agc_gain;

        let mut pos = st.pos;
        let mut lp = st.lp_state;
        let mut lf_sq_sum = 0.0_f32;
        for &raw in samples {
            let s = if raw.is_finite() {
                (raw * gain).clamp(-1.0, 1.0)
            } else {
                0.0
            };
            st.ring[pos] = s;
            pos = (pos + 1) % OSC_RAW_LEN;
            lp += (s - lp) * lp_alpha;
            lf_sq_sum += lp * lp;
            st.shake.process_sample(s);
        }
        st.pos = pos;
        st.lp_state = lp;

        let lf_rms = (lf_sq_sum / n).sqrt();
        let norm_rms = ((raw_rms * gain) * 2.8).min(1.0);
        let norm_kick = (lf_rms * 3.8).min(1.0);
        st.vibe_rms = st.vibe_rms * 0.65 + norm_rms * 0.35;
        st.vibe_kick_energy = if norm_kick > st.vibe_kick_energy {
            st.vibe_kick_energy * 0.35 + norm_kick * 0.65
        } else {
            st.vibe_kick_energy * 0.78 + norm_kick * 0.22
        };

        self.last_packet_ms.store(now_ms, Ordering::Release);
    }

    pub fn oscilloscope_snapshot_ms(
        &self,
        window_ms: f32,
        bass_boost: f32,
        now_ms: u64,
    ) -> [f32; OSCILLOSCOPE_LEN] {
        let last = self.last_packet_ms.load(Ordering::Acquire);
        if last == 0 || now_ms.saturating_sub(last) > SILENCE_TIMEOUT_MS {
            return [0.0; OSCILLOSCOPE_LEN];
        }
        let st = self.inner.lock();
        snapshot_oscilloscope_ring(&st.ring, st.pos, st.sr, window_ms, bass_boost)
    }

    pub fn vibe_energy(&self, now_ms: u64) -> (f32, f32) {
        let last = self.last_packet_ms.load(Ordering::Acquire);
        if last == 0 || now_ms.saturating_sub(last) > SILENCE_TIMEOUT_MS {
            return (0.0, 0.0);
        }
        let st = self.inner.lock();
        (st.vibe_rms, st.vibe_kick_energy)
    }

    pub fn shake_signal(&self, now_ms: u64) -> ShakeSignal {
        let last = self.last_packet_ms.load(Ordering::Acquire);
        if last == 0 || now_ms.saturating_sub(last) > SILENCE_TIMEOUT_MS {
            return ShakeSignal::default();
        }
        self.inner.lock().shake.snapshot()
    }
}

fn push_interleaved_chunks<T>(
    data: &[T],
    channels: usize,
    sr: f32,
    buffer: &LoopbackBuffer,
    convert_frame: impl Fn(&[T]) -> f32,
) {
    let mut mono = [0.0_f32; 512];
    let now_ms = monotonic_ms_now();
    let mut frames_iter = data.chunks_exact(channels);
    loop {
        let mut count = 0;
        while count < mono.len() {
            let Some(frame) = frames_iter.next() else {
                break;
            };
            mono[count] = convert_frame(frame);
            count += 1;
        }
        if count == 0 {
            break;
        }
        buffer.push_mono_samples(&mono[..count], sr, now_ms);
    }
}

fn resolve_loopback_device(requested_name: Option<&str>) -> Option<Device> {
    let host = cpal::default_host();
    if let Some(target) = requested_name {
        if let Ok(mut iter) = host.output_devices() {
            if let Some(dev) = iter.find(|d| d.name().ok().as_deref() == Some(target)) {
                return Some(dev);
            }
        }
    }
    host.default_output_device()
}

pub struct DesktopAudioManager {
    stream: Option<Stream>,
    active_target_key: Option<String>,
    err_flag: Arc<AtomicBool>,
}

impl DesktopAudioManager {
    pub fn new() -> Self {
        Self {
            stream: None,
            active_target_key: None,
            err_flag: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn poll_error_and_resync(
        &mut self,
        enabled: bool,
        device_name: Option<&str>,
        buffer: &Arc<LoopbackBuffer>,
    ) {
        if self.err_flag.swap(false, Ordering::AcqRel) {
            self.stream = None;
            self.active_target_key = None;
        }
        self.sync(enabled, device_name, buffer);
    }

    pub fn sync(
        &mut self,
        enabled: bool,
        requested_name: Option<&str>,
        buffer: &Arc<LoopbackBuffer>,
    ) {
        if !enabled {
            if self.stream.is_some() {
                self.stream = None;
                self.active_target_key = None;
                buffer.clear();
            }
            return;
        }

        let Some(device) = resolve_loopback_device(requested_name) else {
            self.stream = None;
            self.active_target_key = None;
            buffer.clear();
            return;
        };

        let resolved_name = device.name().unwrap_or_else(|_| "Audio Device".to_string());
        if self.stream.is_some()
            && self.active_target_key.as_deref() == Some(resolved_name.as_str())
        {
            return;
        }

        self.stream = None;
        self.active_target_key = None;
        buffer.clear();

        let Ok(def_cfg) = device.default_output_config() else {
            return;
        };
        let sr = def_cfg.sample_rate().0 as f32;
        let channels = def_cfg.channels().max(1) as usize;
        let fmt = def_cfg.sample_format();
        let stream_cfg = StreamConfig {
            channels: def_cfg.channels(),
            sample_rate: def_cfg.sample_rate(),
            buffer_size: cpal::BufferSize::Default,
        };

        let err_flag = Arc::clone(&self.err_flag);
        let err_cb = move |_err: cpal::StreamError| {
            err_flag.store(true, Ordering::Release);
        };
        let inv_ch = 1.0 / channels as f32;

        let stream_res = match fmt {
            SampleFormat::F32 => {
                let buf_ref = Arc::clone(buffer);
                device.build_input_stream(
                    &stream_cfg,
                    move |data: &[f32], _| {
                        push_interleaved_chunks(data, channels, sr, &buf_ref, |f| {
                            f.iter().copied().sum::<f32>() * inv_ch
                        });
                    },
                    err_cb,
                    None,
                )
            }
            SampleFormat::I16 => {
                let buf_ref = Arc::clone(buffer);
                let scale = inv_ch / i16::MAX as f32;
                device.build_input_stream(
                    &stream_cfg,
                    move |data: &[i16], _| {
                        push_interleaved_chunks(data, channels, sr, &buf_ref, |f| {
                            f.iter().map(|&s| s as f32).sum::<f32>() * scale
                        });
                    },
                    err_cb,
                    None,
                )
            }
            SampleFormat::U16 => {
                let buf_ref = Arc::clone(buffer);
                device.build_input_stream(
                    &stream_cfg,
                    move |data: &[u16], _| {
                        push_interleaved_chunks(data, channels, sr, &buf_ref, |f| {
                            f.iter()
                                .map(|&s| (s as f32 / u16::MAX as f32) * 2.0 - 1.0)
                                .sum::<f32>()
                                * inv_ch
                        });
                    },
                    err_cb,
                    None,
                )
            }
            _ => return,
        };

        if let Ok(stream) = stream_res {
            if stream.play().is_ok() {
                self.stream = Some(stream);
                self.active_target_key = Some(resolved_name);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_buffer_captures_wave_and_energy() {
        let buf = LoopbackBuffer::new();
        let sr = 48000.0;
        let samples: Vec<f32> = (0..2048)
            .map(|i| ((i as f32 / sr) * 90.0 * TAU).sin() * 0.5)
            .collect();
        buf.push_mono_samples(&samples, sr, 1_000);

        let wave = buf.oscilloscope_snapshot_ms(60.0, 0.0, 1_020);
        let peak = wave.iter().map(|v| v.abs()).fold(0.0_f32, f32::max);
        assert!(peak > 0.15, "Expected visible loopback waveform, got peak {peak}");

        let (rms, kick) = buf.vibe_energy(1_020);
        assert!(rms > 0.2 && kick > 0.1, "Expected audible energy: rms={rms} kick={kick}");
    }

    #[test]
    fn loopback_buffer_returns_silence_after_timeout() {
        let buf = LoopbackBuffer::new();
        let samples = vec![0.45_f32; 1024];
        buf.push_mono_samples(&samples, 48000.0, 1_000);

        let wave_silent = buf.oscilloscope_snapshot_ms(60.0, 0.0, 1_500);
        assert!(wave_silent.iter().all(|&v| v == 0.0));
        assert_eq!(buf.vibe_energy(1_500), (0.0, 0.0));
        assert_eq!(buf.shake_signal(1_500), ShakeSignal::default());
    }

    #[test]
    fn shake_loopback_desktop_audio_responds_to_sub_and_silences_on_timeout() {
        let sr = 48000.0;
        let sub_buf = LoopbackBuffer::new();
        let mid_buf = LoopbackBuffer::new();
        let sub_samples: Vec<f32> = (0..16000)
            .map(|i| ((i as f32 / sr) * 40.0 * TAU).sin() * 0.45)
            .collect();
        let mid_samples: Vec<f32> = (0..16000)
            .map(|i| ((i as f32 / sr) * 440.0 * TAU).sin() * 0.45)
            .collect();
        sub_buf.push_mono_samples(&sub_samples, sr, 2_000);
        mid_buf.push_mono_samples(&mid_samples, sr, 2_000);

        let sub_sig = sub_buf.shake_signal(2_020);
        let mid_sig = mid_buf.shake_signal(2_020);
        assert!(
            sub_sig.weighted_energy > mid_sig.weighted_energy * 3.0,
            "Expected loopback 40Hz ({}) far stronger than 440Hz ({})",
            sub_sig.weighted_energy,
            mid_sig.weighted_energy
        );
        assert_eq!(sub_buf.shake_signal(2_500), ShakeSignal::default());
    }
}
