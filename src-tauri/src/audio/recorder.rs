use chrono::{DateTime, Local, TimeZone};
use crossbeam_channel::{bounded, Sender};
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

pub struct ActiveRecording {
    pub started_at: DateTime<Local>,
    pub armed_started_ms: Arc<AtomicI64>,
    pub sample_rate: u32,
    pub pcm_path: PathBuf,
    tx: Option<Sender<[f32; 2]>>,
    writer_handle: Option<JoinHandle<()>>,
    is_active: Arc<AtomicBool>,
}

impl ActiveRecording {
    pub fn start(sample_rate: u32, start_immediately: bool) -> Result<(Self, Sender<[f32; 2]>, Arc<AtomicI64>), String> {
        let started_at = Local::now();
        let initial_ms = if start_immediately {
            started_at.timestamp_millis()
        } else {
            0
        };
        let armed_started_ms = Arc::new(AtomicI64::new(initial_ms));
        let stamp = started_at.format("%Y%m%d_%H%M%S_%3f").to_string();
        let pcm_path = std::env::temp_dir().join(format!("lofianywhere_session_{stamp}.pcm"));
        let file = File::create(&pcm_path).map_err(|e| format!("Failed to create recording buffer: {e}"))?;
        let (tx, rx) = bounded::<[f32; 2]>(8192);
        let is_active = Arc::new(AtomicBool::new(true));

        let handle = thread::spawn(move || {
            let mut writer = BufWriter::with_capacity(65536, file);
            while let Ok([l, r]) = rx.recv() {
                let _ = writer.write_all(&l.to_le_bytes());
                let _ = writer.write_all(&r.to_le_bytes());
            }
            let _ = writer.flush();
        });

        let tap_tx = tx.clone();
        let ms_clone = Arc::clone(&armed_started_ms);
        Ok((
            Self {
                started_at,
                armed_started_ms,
                sample_rate,
                pcm_path,
                tx: Some(tx),
                writer_handle: Some(handle),
                is_active,
            },
            tap_tx,
            ms_clone,
        ))
    }

    pub fn effective_started_at(&self) -> DateTime<Local> {
        let ms = self.armed_started_ms.load(Ordering::Acquire);
        if ms > 0 {
            Local
                .timestamp_millis_opt(ms)
                .single()
                .unwrap_or(self.started_at)
        } else {
            self.started_at
        }
    }

    pub fn elapsed_secs(&self) -> u64 {
        let ms = self.armed_started_ms.load(Ordering::Acquire);
        if ms <= 0 {
            return 0;
        }
        let now_ms = Local::now().timestamp_millis();
        ((now_ms - ms).max(0) / 1000) as u64
    }

    pub fn stop(mut self) -> (DateTime<Local>, u32, PathBuf) {
        let effective = self.effective_started_at();
        self.is_active.store(false, Ordering::Release);
        self.tx.take();
        if let Some(h) = self.writer_handle.take() {
            let _ = h.join();
        }
        (effective, self.sample_rate, self.pcm_path)
    }
}

pub fn build_default_export_path(
    started_at: DateTime<Local>,
    dir: &str,
    default_format: &str,
) -> PathBuf {
    let ext = match default_format.to_ascii_lowercase().as_str() {
        "mp3" => "mp3",
        "ogg" => "ogg",
        "m4a" => "m4a",
        _ => "flac",
    };
    let exported_at = Local::now();
    let filename = format!(
        "Untitled Session {} {}.{}",
        started_at.format("%Y-%m-%d"),
        exported_at.format("%H-%M-%S"),
        ext
    );
    PathBuf::from(dir).join(filename)
}

fn read_pcm_stereo_f32(pcm_path: &Path) -> Result<(Vec<f32>, Vec<f32>), String> {
    let file = File::open(pcm_path).map_err(|e| format!("Failed to open recording buffer: {e}"))?;
    let meta_len = file.metadata().map(|m| m.len() as usize).unwrap_or(0);
    let mut reader = BufReader::new(file);
    let mut bytes = Vec::with_capacity(meta_len);
    reader
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Failed to read recording buffer: {e}"))?;

    let frames = bytes.len() / 8;
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for chunk in bytes.chunks_exact(8) {
        let l = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let r = f32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
        left.push(if l.is_finite() { l.clamp(-1.0, 1.0) } else { 0.0 });
        right.push(if r.is_finite() { r.clamp(-1.0, 1.0) } else { 0.0 });
    }
    Ok((left, right))
}

#[inline]
fn f32_to_i16(s: f32) -> i16 {
    (s.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

pub fn export_pcm_to_target(
    pcm_path: &Path,
    sample_rate: u32,
    target_path: &Path,
) -> Result<(), String> {
    if let Some(parent) = target_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create target folder: {e}"))?;
    }
    let (left, right) = read_pcm_stereo_f32(pcm_path)?;
    if left.is_empty() {
        return Err("Recording is empty.".to_string());
    }

    let ext = target_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("flac")
        .to_ascii_lowercase();

    match ext.as_str() {
        "flac" => encode_flac(target_path, sample_rate, &left, &right),
        "mp3" => encode_mp3(target_path, sample_rate, &left, &right),
        "ogg" => encode_ogg(target_path, sample_rate, &left, &right),
        "m4a" => encode_m4a(target_path, sample_rate, &left, &right),
        other => Err(format!("Unsupported audio format \".{other}\". Use flac, mp3, ogg, or m4a.")),
    }
}

fn encode_flac(path: &Path, sample_rate: u32, left: &[f32], right: &[f32]) -> Result<(), String> {
    use flacenc::bitsink::ByteSink;
    use flacenc::component::BitRepr;
    use flacenc::error::Verify;

    let mut interleaved = Vec::with_capacity(left.len() * 2);
    for (&l, &r) in left.iter().zip(right.iter()) {
        interleaved.push(f32_to_i16(l) as i32);
        interleaved.push(f32_to_i16(r) as i32);
    }

    let config = flacenc::config::Encoder::default()
        .into_verified()
        .map_err(|(_, e)| format!("FLAC config error: {e:?}"))?;
    let source = flacenc::source::MemSource::from_samples(&interleaved, 2, 16, sample_rate as usize);
    let stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size)
        .map_err(|e| format!("FLAC encode error: {e:?}"))?;
    let mut sink = ByteSink::new();
    stream
        .write(&mut sink)
        .map_err(|e| format!("FLAC write error: {e:?}"))?;
    fs::write(path, sink.as_slice()).map_err(|e| format!("Failed to save FLAC file: {e}"))
}

fn encode_mp3(path: &Path, sample_rate: u32, left: &[f32], right: &[f32]) -> Result<(), String> {
    use mp3lame_encoder::{Bitrate, Builder, DualPcm, FlushNoGap, Quality};
    use std::mem::MaybeUninit;

    let mut builder = Builder::new().ok_or_else(|| "Failed to allocate MP3 encoder".to_string())?;
    builder
        .set_num_channels(2)
        .map_err(|e| format!("MP3 channels error: {e:?}"))?;
    builder
        .set_sample_rate(sample_rate)
        .map_err(|e| format!("MP3 sample rate error: {e:?}"))?;
    builder
        .set_brate(Bitrate::Kbps320)
        .map_err(|e| format!("MP3 bitrate error: {e:?}"))?;
    builder
        .set_quality(Quality::Best)
        .map_err(|e| format!("MP3 quality error: {e:?}"))?;

    let mut encoder = builder.build().map_err(|e| format!("MP3 build error: {e:?}"))?;
    let pcm_l: Vec<i16> = left.iter().map(|&s| f32_to_i16(s)).collect();
    let pcm_r: Vec<i16> = right.iter().map(|&s| f32_to_i16(s)).collect();

    let mut mp3_out = Vec::with_capacity((left.len() / 2) + 8192);
    let chunk_size = 1152 * 16;
    let mut scratch: Vec<MaybeUninit<u8>> = vec![MaybeUninit::uninit(); chunk_size * 2 + 8192];

    for (cl, cr) in pcm_l.chunks(chunk_size).zip(pcm_r.chunks(chunk_size)) {
        let input = DualPcm { left: cl, right: cr };
        let written = encoder
            .encode(input, &mut scratch)
            .map_err(|e| format!("MP3 encode error: {e:?}"))?;
        for b in &scratch[..written] {
            mp3_out.push(unsafe { b.assume_init() });
        }
    }

    let flushed = encoder
        .flush::<FlushNoGap>(&mut scratch)
        .map_err(|e| format!("MP3 flush error: {e:?}"))?;
    for b in &scratch[..flushed] {
        mp3_out.push(unsafe { b.assume_init() });
    }

    fs::write(path, &mp3_out).map_err(|e| format!("Failed to save MP3 file: {e}"))
}

fn encode_ogg(path: &Path, sample_rate: u32, left: &[f32], right: &[f32]) -> Result<(), String> {
    use std::num::{NonZeroU32, NonZeroU8};
    use vorbis_rs::VorbisEncoderBuilder;

    let sr = NonZeroU32::new(sample_rate).ok_or_else(|| "Invalid sample rate".to_string())?;
    let ch = NonZeroU8::new(2).unwrap();
    let file = File::create(path).map_err(|e| format!("Failed to create OGG file: {e}"))?;
    let mut encoder = VorbisEncoderBuilder::new(sr, ch, file)
        .map_err(|e| format!("OGG init error: {e}"))?
        .build()
        .map_err(|e| format!("OGG build error: {e}"))?;

    let chunk_size = 4096;
    for (cl, cr) in left.chunks(chunk_size).zip(right.chunks(chunk_size)) {
        encoder
            .encode_audio_block([cl, cr])
            .map_err(|e| format!("OGG encode error: {e}"))?;
    }
    encoder
        .finish()
        .map_err(|e| format!("OGG finish error: {e}"))?;
    Ok(())
}

fn encode_m4a(path: &Path, sample_rate: u32, left: &[f32], right: &[f32]) -> Result<(), String> {
    use windows::core::HSTRING;
    use windows::Win32::Media::MediaFoundation::{
        IMFAttributes, IMFSample, IMFMediaBuffer, MFCreateAttributes, MFCreateMediaType,
        MFCreateMemoryBuffer, MFCreateSample, MFCreateSinkWriterFromURL, MFShutdown, MFStartup,
        MFAudioFormat_AAC, MFAudioFormat_PCM, MFMediaType_Audio,
        MFTranscodeContainerType_MPEG4, MF_MT_AUDIO_AVG_BYTES_PER_SECOND,
        MF_MT_AUDIO_BITS_PER_SAMPLE, MF_MT_AUDIO_BLOCK_ALIGNMENT, MF_MT_AUDIO_NUM_CHANNELS,
        MF_MT_AUDIO_SAMPLES_PER_SECOND, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE,
        MF_TRANSCODE_CONTAINERTYPE, MF_VERSION,
    };
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

    unsafe {
        let com_hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        let com_inited = com_hr.is_ok();
        MFStartup(MF_VERSION, 0).map_err(|e| format!("Media Foundation startup error: {e}"))?;

        let result = (|| -> Result<(), String> {
            let mut attrs: Option<IMFAttributes> = None;
            MFCreateAttributes(&mut attrs, 1).map_err(|e| format!("MFCreateAttributes failed: {e}"))?;
            let attrs = attrs.ok_or_else(|| "Missing MF attributes".to_string())?;
            attrs
                .SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)
                .map_err(|e| format!("SetGUID MPEG4 failed: {e}"))?;

            let url = HSTRING::from(path.to_string_lossy().as_ref());
            let writer = MFCreateSinkWriterFromURL(&url, None, &attrs)
                .map_err(|e| format!("MFCreateSinkWriterFromURL failed: {e}"))?;

            // Output AAC stream (44.1kHz or 48kHz - AAC encoder in MF requires 44100 or 48000 Hz)
            let target_sr = if sample_rate == 44100 { 44100 } else { 48000 };
            let out_type = MFCreateMediaType().map_err(|e| format!("MFCreateMediaType out failed: {e}"))?;
            out_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio).map_err(|e| e.to_string())?;
            out_type.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_AAC).map_err(|e| e.to_string())?;
            out_type.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16).map_err(|e| e.to_string())?;
            out_type.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, target_sr).map_err(|e| e.to_string())?;
            out_type.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2).map_err(|e| e.to_string())?;
            out_type.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 24000).map_err(|e| e.to_string())?;
            let stream_idx = writer
                .AddStream(&out_type)
                .map_err(|e| format!("AddStream AAC failed: {e}"))?;

            // Input 16-bit PCM stream
            let in_type = MFCreateMediaType().map_err(|e| format!("MFCreateMediaType in failed: {e}"))?;
            in_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio).map_err(|e| e.to_string())?;
            in_type.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM).map_err(|e| e.to_string())?;
            in_type.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16).map_err(|e| e.to_string())?;
            in_type.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, target_sr).map_err(|e| e.to_string())?;
            in_type.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2).map_err(|e| e.to_string())?;
            in_type.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4).map_err(|e| e.to_string())?;
            in_type.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, target_sr * 4).map_err(|e| e.to_string())?;
            writer
                .SetInputMediaType(stream_idx, &in_type, None)
                .map_err(|e| format!("SetInputMediaType PCM failed: {e}"))?;

            writer
                .BeginWriting()
                .map_err(|e| format!("BeginWriting M4A failed: {e}"))?;

            // Linearly resample if device ran at e.g. 88.2kHz or 96kHz into target_sr (48kHz/44.1kHz)
            let (res_l, res_r) = if sample_rate != target_sr {
                let ratio = sample_rate as f64 / target_sr as f64;
                let out_len = ((left.len() as f64) / ratio).round() as usize;
                let mut rl = Vec::with_capacity(out_len);
                let mut rr = Vec::with_capacity(out_len);
                for i in 0..out_len {
                    let src_pos = i as f64 * ratio;
                    let i0 = (src_pos as usize).min(left.len().saturating_sub(1));
                    let i1 = (i0 + 1).min(left.len().saturating_sub(1));
                    let frac = (src_pos - i0 as f64) as f32;
                    rl.push(left[i0] * (1.0 - frac) + left[i1] * frac);
                    rr.push(right[i0] * (1.0 - frac) + right[i1] * frac);
                }
                (rl, rr)
            } else {
                (left.to_vec(), right.to_vec())
            };

            let chunk_frames = 4096usize;
            let mut frame_cursor = 0u64;
            let total_frames = res_l.len();

            while frame_cursor < total_frames as u64 {
                let start = frame_cursor as usize;
                let end = (start + chunk_frames).min(total_frames);
                let count = end - start;
                let byte_len = (count * 4) as u32;

                let buffer: IMFMediaBuffer = MFCreateMemoryBuffer(byte_len)
                    .map_err(|e| format!("MFCreateMemoryBuffer failed: {e}"))?;
                let mut ptr: *mut u8 = std::ptr::null_mut();
                buffer
                    .Lock(&mut ptr, None, None)
                    .map_err(|e| format!("Buffer Lock failed: {e}"))?;
                let slice = std::slice::from_raw_parts_mut(ptr as *mut i16, count * 2);
                for idx in 0..count {
                    slice[idx * 2] = f32_to_i16(res_l[start + idx]);
                    slice[idx * 2 + 1] = f32_to_i16(res_r[start + idx]);
                }
                let _ = buffer.Unlock();
                buffer.SetCurrentLength(byte_len).map_err(|e| e.to_string())?;

                let sample: IMFSample = MFCreateSample().map_err(|e| e.to_string())?;
                sample.AddBuffer(&buffer).map_err(|e| e.to_string())?;

                let ts_100ns = (frame_cursor as i64 * 10_000_000) / target_sr as i64;
                let dur_100ns = (count as i64 * 10_000_000) / target_sr as i64;
                sample.SetSampleTime(ts_100ns).map_err(|e| e.to_string())?;
                sample.SetSampleDuration(dur_100ns).map_err(|e| e.to_string())?;

                writer
                    .WriteSample(stream_idx, &sample)
                    .map_err(|e| format!("WriteSample failed: {e}"))?;
                frame_cursor += count as u64;
            }

            writer
                .Finalize()
                .map_err(|e| format!("M4A Finalize failed: {e}"))?;
            Ok(())
        })();

        let _ = MFShutdown();
        if com_inited {
            CoUninitialize();
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    #[test]
    fn encodes_all_four_formats_with_valid_headers() {
        let sr = 48000u32;
        let frames = sr as usize / 2;
        let pcm_path = std::env::temp_dir().join("lofianywhere_test_rec.pcm");
        {
            let mut f = File::create(&pcm_path).unwrap();
            for i in 0..frames {
                let s = ((i as f32 / sr as f32) * 220.0 * TAU).sin() * 0.25;
                f.write_all(&s.to_le_bytes()).unwrap();
                f.write_all(&s.to_le_bytes()).unwrap();
            }
        }

        // 1. FLAC
        let flac_p = std::env::temp_dir().join("lofianywhere_test.flac");
        export_pcm_to_target(&pcm_path, sr, &flac_p).expect("FLAC encode should succeed");
        let flac_bytes = fs::read(&flac_p).unwrap();
        assert!(flac_bytes.starts_with(b"fLaC"));

        // 2. OGG
        let ogg_p = std::env::temp_dir().join("lofianywhere_test.ogg");
        export_pcm_to_target(&pcm_path, sr, &ogg_p).expect("OGG encode should succeed");
        let ogg_bytes = fs::read(&ogg_p).unwrap();
        assert!(ogg_bytes.starts_with(b"OggS"));

        // 3. MP3
        let mp3_p = std::env::temp_dir().join("lofianywhere_test.mp3");
        export_pcm_to_target(&pcm_path, sr, &mp3_p).expect("MP3 encode should succeed");
        let mp3_bytes = fs::read(&mp3_p).unwrap();
        assert!(mp3_bytes.len() > 2000);
        assert!(mp3_bytes[0] == 0xFF || mp3_bytes.starts_with(b"ID3"));

        // 4. M4A
        let m4a_p = std::env::temp_dir().join("lofianywhere_test.m4a");
        export_pcm_to_target(&pcm_path, sr, &m4a_p).expect("M4A encode should succeed");
        let m4a_bytes = fs::read(&m4a_p).unwrap();
        assert!(m4a_bytes.len() > 2000);
        assert_eq!(&m4a_bytes[4..8], b"ftyp");

        let _ = fs::remove_file(pcm_path);
        let _ = fs::remove_file(flac_p);
        let _ = fs::remove_file(ogg_p);
        let _ = fs::remove_file(mp3_p);
        let _ = fs::remove_file(m4a_p);
    }
}
