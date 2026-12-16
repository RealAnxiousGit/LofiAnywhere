pub mod ambience;
pub mod dsp;
pub mod dsp_primitives;
pub mod engine;
pub mod history;
pub mod output;
pub mod radio;
pub mod sequencer;
pub mod theory;
pub mod voices;

use crate::config::{load_config, save_config, AppConfig, AudioOutputConfig};
use crossbeam_channel::{unbounded, Sender};
use dsp::VISUALIZER_BINS;
use engine::{AudioEngine, PlaybackSnapshot};
use output::{enumerate_output_devices, AudioDeviceList, AudioEngineStatus, OutputManager};
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

enum OutputCmd {
    Rebuild(AudioOutputConfig, Sender<Result<AudioEngineStatus, String>>),
}

/// Thread-safe handle held in Tauri state; keeps !Send cpal::Stream on a dedicated audio host thread.
pub struct AudioHost {
    pub engine: Arc<Mutex<AudioEngine>>,
    pub status: Arc<Mutex<AudioEngineStatus>>,
    pub config: Arc<Mutex<AppConfig>>,
    out_tx: Sender<OutputCmd>,
}

impl AudioHost {
    pub fn start() -> Self {
        let cfg = load_config();
        let engine = Arc::new(Mutex::new(AudioEngine::new(48000.0, cfg.clone())));
        let status = Arc::new(Mutex::new(AudioEngineStatus::default()));
        let stream_error_flag = Arc::new(AtomicBool::new(false));
        let config = Arc::new(Mutex::new(cfg.clone()));

        let (out_tx, out_rx) = unbounded::<OutputCmd>();

        let eng_thread = Arc::clone(&engine);
        let status_thread = Arc::clone(&status);
        let cfg_thread = Arc::clone(&config);
        let flag_thread = Arc::clone(&stream_error_flag);
        let initial_out = cfg.audio_output.clone();

        thread::spawn(move || {
            let mut out_mgr = OutputManager::new();
            if let Ok(st) = out_mgr.build_stream(
                Arc::clone(&eng_thread),
                &initial_out,
                Arc::clone(&flag_thread),
            ) {
                *status_thread.lock() = st;
            } else {
                *status_thread.lock() = out_mgr.status.clone();
            }

            loop {
                if let Ok(cmd) = out_rx.recv_timeout(Duration::from_millis(400)) {
                    match cmd {
                        OutputCmd::Rebuild(new_out, reply) => {
                            let res = out_mgr.build_stream(
                                Arc::clone(&eng_thread),
                                &new_out,
                                Arc::clone(&flag_thread),
                            );
                            *status_thread.lock() = out_mgr.status.clone();
                            let _ = reply.send(res);
                        }
                    }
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
                    }
                }
            }
        });

        Self {
            engine,
            status,
            config,
            out_tx,
        }
    }

    pub fn snapshot(&self) -> PlaybackSnapshot {
        self.engine.lock().snapshot()
    }

    pub fn visualizer_frame(&self) -> [f32; VISUALIZER_BINS] {
        self.engine.lock().visualizer_frame()
    }

    pub fn output_status(&self) -> AudioEngineStatus {
        self.status.lock().clone()
    }

    pub fn list_devices(&self) -> AudioDeviceList {
        enumerate_output_devices()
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
        self.engine.lock().sync_config(next_cfg.clone());
        let _ = save_config(&next_cfg);
        next_cfg
    }

    pub fn rebuild_audio_output(&self, new_out: AudioOutputConfig) -> Result<AudioEngineStatus, String> {
        let next_cfg = {
            let mut cfg = self.config.lock();
            cfg.audio_output = new_out.clone();
            cfg.clone()
        };
        self.engine.lock().sync_config(next_cfg.clone());
        let _ = save_config(&next_cfg);

        let (tx, rx) = unbounded();
        self.out_tx
            .send(OutputCmd::Rebuild(new_out, tx))
            .map_err(|_| "Audio output manager thread unavailable.".to_string())?;
        rx.recv_timeout(Duration::from_secs(5))
            .map_err(|_| "Timed out switching audio output device.".to_string())?
    }
}
