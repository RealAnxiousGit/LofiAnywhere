pub mod ambience;
pub mod drum_sampler;
pub mod dsp;
pub mod dsp_primitives;
pub mod engine;
pub mod history;
pub mod loopback;
pub mod output;
pub mod radio;
pub mod recorder;
pub mod sequencer;
pub mod shake;
pub mod theory;
pub mod toy_sfx;
pub mod voices;

use crate::config::{load_config, needs_stream_rebuild, save_config, AppConfig, AudioOutputConfig};
use cpal::traits::{DeviceTrait, HostTrait};
use crossbeam_channel::{bounded, unbounded, Sender};
use dsp::{OSCILLOSCOPE_LEN, VISUALIZER_BINS};
use engine::{AudioEngine, KeyEventMsg, PlaybackSnapshot};
use loopback::{DesktopAudioManager, LoopbackBuffer};
use output::{enumerate_output_devices, AudioDeviceList, AudioEngineStatus, OutputManager};
use parking_lot::Mutex;
use recorder::ActiveRecording;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

enum OutputCmd {
    Rebuild(AudioOutputConfig, Sender<Result<AudioEngineStatus, String>>),
    SyncLoopback,
    Shutdown,
}

pub struct AudioHost {
    pub engine: Arc<Mutex<AudioEngine>>,
    pub status: Arc<Mutex<AudioEngineStatus>>,
    pub config: Arc<Mutex<AppConfig>>,
    pub cached_devices: Arc<Mutex<AudioDeviceList>>,
    pub key_tx: Sender<KeyEventMsg>,
    pub typing_enabled: Arc<AtomicBool>,
    pub recording: Arc<Mutex<Option<ActiveRecording>>>,
    pub loopback_buf: Arc<LoopbackBuffer>,
    pub loopback_vibe_active: Arc<AtomicBool>,
    pub toy_sfx_ctrl: Arc<toy_sfx::ToySfxControl>,
    device_changed_cb: Arc<Mutex<Option<Box<dyn Fn() + Send + Sync>>>>,
    out_tx: Sender<OutputCmd>,
}

impl AudioHost {
    pub fn start() -> Self {
        let cfg = load_config();
        let (key_tx, key_rx) = bounded::<KeyEventMsg>(128);
        let typing_enabled = Arc::new(AtomicBool::new(cfg.stems.typing.enabled));
        let eng = AudioEngine::new(48000.0, cfg.clone(), key_rx);
        let toy_sfx_ctrl = Arc::clone(&eng.toy_sfx_ctrl);
        let engine = Arc::new(Mutex::new(eng));
        let status = Arc::new(Mutex::new(AudioEngineStatus::default()));
        let cached_devices = Arc::new(Mutex::new(enumerate_output_devices()));
        let stream_error_flag = Arc::new(AtomicBool::new(false));
        let config = Arc::new(Mutex::new(cfg.clone()));
        let recording = Arc::new(Mutex::new(None));
        let device_changed_cb: Arc<Mutex<Option<Box<dyn Fn() + Send + Sync>>>> =
            Arc::new(Mutex::new(None));

        let (out_tx, out_rx) = unbounded::<OutputCmd>();
        let loopback_buf = Arc::new(LoopbackBuffer::new());
        let loopback_vibe_active = Arc::new(AtomicBool::new(false));

        let eng_thread = Arc::clone(&engine);
        let status_thread = Arc::clone(&status);
        let devs_thread = Arc::clone(&cached_devices);
        let cfg_thread = Arc::clone(&config);
        let flag_thread = Arc::clone(&stream_error_flag);
        let cb_thread = Arc::clone(&device_changed_cb);
        let lb_buf_thread = Arc::clone(&loopback_buf);
        let lb_vibe_thread = Arc::clone(&loopback_vibe_active);
        let initial_out = cfg.audio_output.clone();

        thread::spawn(move || {
            let mut out_mgr = OutputManager::new();
            let mut loopback_mgr = DesktopAudioManager::new();
            if let Ok(st) = out_mgr.build_stream(
                Arc::clone(&eng_thread),
                &initial_out,
                Arc::clone(&flag_thread),
            ) {
                *status_thread.lock() = st;
            } else {
                *status_thread.lock() = out_mgr.status.clone();
            }

            let mut last_default_check = Instant::now();

            loop {
                let sync_lb_now = |mgr: &mut DesktopAudioManager| {
                    let (lb_enabled, dev_name) = {
                        let c = cfg_thread.lock();
                        (
                            c.vibe.use_desktop_audio && lb_vibe_thread.load(Ordering::Acquire),
                            c.audio_output.device_name.clone(),
                        )
                    };
                    mgr.poll_error_and_resync(lb_enabled, dev_name.as_deref(), &lb_buf_thread);
                };

                if let Ok(cmd) = out_rx.recv_timeout(Duration::from_millis(300)) {
                    match cmd {
                        OutputCmd::Rebuild(new_out, reply) => {
                            let res = out_mgr.build_stream(
                                Arc::clone(&eng_thread),
                                &new_out,
                                Arc::clone(&flag_thread),
                            );
                            *status_thread.lock() = out_mgr.status.clone();
                            sync_lb_now(&mut loopback_mgr);
                            let _ = reply.send(res);
                        }
                        OutputCmd::SyncLoopback => {
                            sync_lb_now(&mut loopback_mgr);
                        }
                        OutputCmd::Shutdown => {
                            break;
                        }
                    }
                } else {
                    sync_lb_now(&mut loopback_mgr);
                }

                // Recover automatically if selected audio interface or headset disconnects.
                if flag_thread.swap(false, Ordering::AcqRel) {
                    let mut cur_cfg = cfg_thread.lock().clone();
                    if cur_cfg.audio_output.auto_fallback {
                        cur_cfg.audio_output.device_name = None;
                        cur_cfg.audio_output.channel_pair = 0;
                        *cfg_thread.lock() = cur_cfg.clone();
                        let _ = save_config(&cur_cfg);
                        let _ = out_mgr.build_stream(
                            Arc::clone(&eng_thread),
                            &cur_cfg.audio_output,
                            Arc::clone(&flag_thread),
                        );
                        *status_thread.lock() = out_mgr.status.clone();
                        *devs_thread.lock() = enumerate_output_devices();
                        sync_lb_now(&mut loopback_mgr);
                        if let Some(ref cb) = *cb_thread.lock() {
                            cb();
                        }
                    }
                }

                // Follow Windows System Default output changes live when device_name is None.
                if last_default_check.elapsed() >= Duration::from_millis(900) {
                    last_default_check = Instant::now();
                    let cur_out = cfg_thread.lock().audio_output.clone();
                    if cur_out.device_name.is_none() {
                        let win_default = cpal::default_host()
                            .default_output_device()
                            .and_then(|d| d.name().ok());
                        if let Some(ref sys_name) = win_default {
                            if sys_name != &out_mgr.status.active_device_name {
                                if let Ok(st) = out_mgr.build_stream(
                                    Arc::clone(&eng_thread),
                                    &cur_out,
                                    Arc::clone(&flag_thread),
                                ) {
                                    *status_thread.lock() = st;
                                    *devs_thread.lock() = enumerate_output_devices();
                                    sync_lb_now(&mut loopback_mgr);
                                    if let Some(ref cb) = *cb_thread.lock() {
                                        cb();
                                    }
                                }
                            }
                        }
                    }
                }
            }
        });

        Self {
            engine,
            status,
            config,
            cached_devices,
            key_tx,
            typing_enabled,
            recording,
            loopback_buf,
            loopback_vibe_active,
            toy_sfx_ctrl,
            device_changed_cb,
            out_tx,
        }
    }

    pub fn shutdown(&self) {
        let _ = self.out_tx.send(OutputCmd::Shutdown);
    }

    pub fn set_device_changed_callback<F>(&self, cb: F)
    where
        F: Fn() + Send + Sync + 'static,
    {
        *self.device_changed_cb.lock() = Some(Box::new(cb));
    }

    pub fn snapshot(&self) -> PlaybackSnapshot {
        self.engine.lock().snapshot()
    }

    pub fn visualizer_frame(&self) -> [f32; VISUALIZER_BINS] {
        self.engine.lock().visualizer_frame()
    }

    pub fn oscilloscope_frame_ms(&self, window_ms: f32, bass_boost: f32) -> [f32; OSCILLOSCOPE_LEN] {
        self.engine.lock().oscilloscope_frame_ms(window_ms, bass_boost)
    }

    pub fn vibe_energy(&self) -> (f32, f32) {
        self.engine.lock().vibe_energy()
    }

    pub fn vibe_audio_snapshot(
        &self,
        window_ms: f32,
        bass_boost: f32,
    ) -> ([f32; OSCILLOSCOPE_LEN], f32, f32, bool) {
        let eng = self.engine.lock();
        let wave = eng.oscilloscope_frame_ms(window_ms, bass_boost);
        let (energy, kick) = eng.vibe_energy();
        let audible = eng.is_audible();
        (wave, energy, kick, audible)
    }

    pub fn vibe_music_context(&self) -> engine::VibeMusicContext {
        self.engine.lock().vibe_music_context()
    }

    pub fn update_toy_sfx(&self, snap: &crate::vibe_toys::VibeToySnapshot) {
        self.toy_sfx_ctrl
            .pull_held
            .store(snap.pull_active, Ordering::Release);
        self.toy_sfx_ctrl
            .push_held
            .store(snap.push_active, Ordering::Release);
        self.toy_sfx_ctrl
            .magnetize_held
            .store(snap.magnetize_active, Ordering::Release);
        self.toy_sfx_ctrl
            .explode_seq
            .store(snap.explode_seq, Ordering::Release);
        self.toy_sfx_ctrl
            .strike_seq
            .store(snap.strike_seq, Ordering::Release);
    }

    pub fn desktop_oscilloscope_frame_ms(
        &self,
        window_ms: f32,
        bass_boost: f32,
    ) -> [f32; OSCILLOSCOPE_LEN] {
        self.loopback_buf
            .oscilloscope_snapshot_ms(window_ms, bass_boost, crate::window::monotonic_ms_now())
    }

    pub fn desktop_vibe_energy(&self) -> (f32, f32) {
        self.loopback_buf
            .vibe_energy(crate::window::monotonic_ms_now())
    }

    pub fn current_shake_signal(&self, use_desktop_audio: bool) -> shake::ShakeSignal {
        if use_desktop_audio {
            self.loopback_buf
                .shake_signal(crate::window::monotonic_ms_now())
        } else {
            let eng = self.engine.lock();
            if eng.is_audible() {
                eng.shake_signal()
            } else {
                shake::ShakeSignal::default()
            }
        }
    }

    pub fn sync_desktop_loopback(&self, vibe_active: bool) {
        self.loopback_vibe_active.store(vibe_active, Ordering::Release);
        let _ = self.out_tx.send(OutputCmd::SyncLoopback);
    }

    pub fn set_comm_attenuation(&self, ducked: bool, target_gain: f32) {
        self.engine.lock().set_comm_attenuation(ducked, target_gain);
    }

    pub fn output_status(&self) -> AudioEngineStatus {
        self.status.lock().clone()
    }

    pub fn cached_devices(&self) -> AudioDeviceList {
        self.cached_devices.lock().clone()
    }

    pub fn list_devices(&self) -> AudioDeviceList {
        let fresh = enumerate_output_devices();
        *self.cached_devices.lock() = fresh.clone();
        fresh
    }

    pub fn update_config_and_sync<F>(&self, mutator: F) -> AppConfig
    where
        F: FnOnce(&mut AppConfig),
    {
        let next_cfg = {
            let mut cfg = self.config.lock();
            mutator(&mut cfg);
            cfg.clone()
        };
        self.typing_enabled
            .store(next_cfg.stems.typing.enabled, Ordering::Release);
        self.engine.lock().sync_config(next_cfg.clone());
        let _ = save_config(&next_cfg);
        next_cfg
    }

    pub fn rebuild_audio_output(&self, new_out: AudioOutputConfig) -> Result<AudioEngineStatus, String> {
        let (prev_out, next_cfg) = {
            let mut cfg = self.config.lock();
            let prev = cfg.audio_output.clone();
            cfg.audio_output = new_out.clone();
            (prev, cfg.clone())
        };
        self.engine.lock().sync_config(next_cfg);
        let _ = save_config(&self.config.lock());

        // Never tear down and reopen WASAPI for DSP-only changes (stereo width, trim, mono, limiter).
        if !needs_stream_rebuild(&prev_out, &new_out) {
            return Ok(self.output_status());
        }

        let (tx, rx) = unbounded();
        self.out_tx
            .send(OutputCmd::Rebuild(new_out, tx))
            .map_err(|_| "Audio output manager thread unavailable.".to_string())?;
        rx.recv_timeout(Duration::from_secs(5))
            .map_err(|_| "Timed out switching audio output device.".to_string())?
    }
}
