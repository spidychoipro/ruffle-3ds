use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread::JoinHandle;
use std::time::Instant;

use ruffle_core::FloatDuration;
use ruffle_core::backend::audio::{
    AudioBackend, AudioMixer, DecodeError, RegisterError, SoundHandle, SoundInstanceHandle,
    SoundStreamInfo, SoundTransform, Substream, swf,
};

const SAMPLE_RATE: u32 = 22_050;
const CHANNELS: u8 = 2;
const RING_FRAMES: usize = 22_050; // 1.0s planar stereo ring buffer
const CHUNK_FRAMES: usize = 512;   // ~23ms refill chunk
const TARGET_AHEAD_FRAMES: usize = 4096; // ~185ms lead

// CSND hardware channel 8 (Left) & 9 (Right)
const CSND_CH_L: u32 = 8;
const CSND_CH_R: u32 = 9;
const SOUND_CHANNEL_8: u32 = 1 << 8;
const SOUND_CHANNEL_9: u32 = 1 << 9;

// libctru <3ds/services/csnd.h> flags
const SOUND_FORMAT_16BIT: u32 = 1 << 12;
const SOUND_REPEAT: u32 = 1 << 10;
const SOUND_LINEAR_INTERP: u32 = 1 << 6;
const SOUND_ENABLE: u32 = 1 << 15;

#[inline]
fn csnd_vol(lvol: f32, rvol: f32) -> u32 {
    let l = (lvol.clamp(0.0, 1.0) * 32768.0) as u32;
    let r = (rvol.clamp(0.0, 1.0) * 32768.0) as u32;
    l | (r << 16)
}

unsafe extern "C" {
    fn csndInit() -> i32;
    fn csndExit();
    fn csndPlaySound(
        channel: i32,
        flags: u32,
        sample_rate: u32,
        vol: f32,
        pan: f32,
        data0: *mut core::ffi::c_void,
        data1: *mut core::ffi::c_void,
        size: u32,
    ) -> i32;
    fn CSND_SetPlayState(channel: u32, value: u32);
    fn CSND_SetVol(channel: u32, chn_volumes: u32, cap_volumes: u32);
    fn CSND_UpdateInfo(wait_done: bool) -> i32;
}

fn log(msg: &str) {
    // Share the app's buffered log handle. Opening/appending/closing
    // the SD file per line blocked the mixer thread in filesystem
    // HLE (register/start/csnd lines), delaying ring refills.
    crate::app::log_to_file(msg);
}

static REGISTER_CALLS: AtomicU32 = AtomicU32::new(0);
static REGISTER_MP3_CALLS: AtomicU32 = AtomicU32::new(0);
static START_CALLS: AtomicU32 = AtomicU32::new(0);
static START_ERRORS: AtomicU32 = AtomicU32::new(0);
static STREAM_CALLS: AtomicU32 = AtomicU32::new(0);
static SUBSTREAM_CALLS: AtomicU32 = AtomicU32::new(0);
static STOP_ALL_CALLS: AtomicU32 = AtomicU32::new(0);
static TRANSFORM_CALLS: AtomicU32 = AtomicU32::new(0);

fn should_log(counter: &AtomicU32, every: u32) -> bool {
    const HEAD: u32 = 40;
    let n = counter.fetch_add(1, Ordering::Relaxed) + 1;
    n <= HEAD || n % every == 0
}

struct CsndGuard;
impl Drop for CsndGuard {
    fn drop(&mut self) {
        unsafe {
            CSND_SetPlayState(CSND_CH_L, 0);
            CSND_SetPlayState(CSND_CH_R, 0);
            let _ = CSND_UpdateInfo(true);
            csndExit();
        }
    }
}

pub struct NdspAudioBackend {
    _guard: CsndGuard,
    mixer: AudioMixer,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl NdspAudioBackend {
    pub fn new() -> Result<Self, i32> {
        let rc = unsafe { csndInit() };
        if rc < 0 {
            log(&format!("audio: csndInit failed rc={rc:#x}"));
            return Err(rc);
        }

        let mixer = AudioMixer::new(CHANNELS, SAMPLE_RATE);
        let proxy = mixer.proxy();
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = Arc::clone(&stop);

        let thread = std::thread::Builder::new()
            .name("ruffle-audio".into())
            .spawn(move || audio_thread(proxy, stop2))
            .ok();

        if thread.is_none() {
            log("audio: failed to spawn csnd mixer thread, running silent");
        } else {
            log(&format!(
                "audio: csnd planar stereo ring ready ({} Hz, {} frames)",
                SAMPLE_RATE, RING_FRAMES
            ));
        }

        Ok(Self {
            _guard: CsndGuard,
            mixer,
            stop,
            thread,
        })
    }
}

impl Drop for NdspAudioBackend {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

impl AudioBackend for NdspAudioBackend {
    fn play(&mut self) {}
    fn pause(&mut self) {}

    fn register_sound(&mut self, swf_sound: &swf::Sound) -> Result<SoundHandle, RegisterError> {
        let result = self.mixer.register_sound(swf_sound);
        if should_log(&REGISTER_CALLS, 50) || result.is_err() {
            let f = &swf_sound.format;
            let body = format!(
                "id={} comp={:?} rate={} stereo={} len={}",
                swf_sound.id,
                f.compression,
                f.sample_rate,
                f.is_stereo,
                swf_sound.data.len()
            );
            match &result {
                Ok(_) => log(&format!("audio: register_sound {body} ok")),
                Err(e) => log(&format!("audio: register_sound {body} ERR {e:?}")),
            }
        }
        result
    }

    fn register_mp3(&mut self, data: &[u8]) -> Result<SoundHandle, DecodeError> {
        let result = self.mixer.register_mp3(data);
        if should_log(&REGISTER_MP3_CALLS, 50) || result.is_err() {
            match &result {
                Ok(_) => log(&format!("audio: register_mp3 len={} ok", data.len())),
                Err(e) => log(&format!("audio: register_mp3 len={} ERR {e}", data.len())),
            }
        }
        result
    }

    fn start_sound(
        &mut self,
        sound_handle: SoundHandle,
        settings: &swf::SoundInfo,
    ) -> Result<SoundInstanceHandle, DecodeError> {
        let result = self.mixer.start_sound(sound_handle, settings);
        if result.is_err() {
            START_ERRORS.fetch_add(1, Ordering::Relaxed);
        }
        if should_log(&START_CALLS, 25) || result.is_err() {
            let body = format!(
                "loops={} in={:?} out={:?} env={} errors={}",
                settings.num_loops,
                settings.in_sample,
                settings.out_sample,
                settings.envelope.is_some(),
                START_ERRORS.load(Ordering::Relaxed)
            );
            match &result {
                Ok(_) => log(&format!("audio: start_sound {body} ok")),
                Err(e) => log(&format!("audio: start_sound {body} ERR {e}")),
            }
        }
        result
    }

    fn start_stream(
        &mut self,
        clip_data: ruffle_core::tag_utils::SwfSlice,
        stream_info: &swf::SoundStreamHead,
    ) -> Result<SoundInstanceHandle, DecodeError> {
        let result = self.mixer.start_stream(clip_data, stream_info);
        if should_log(&STREAM_CALLS, 10) || result.is_err() {
            match &result {
                Ok(_) => log(&format!(
                    "audio: start_stream comp={:?} rate={} ok",
                    stream_info.stream_format.compression, stream_info.stream_format.sample_rate
                )),
                Err(e) => log(&format!(
                    "audio: start_stream comp={:?} rate={} ERR {e}",
                    stream_info.stream_format.compression, stream_info.stream_format.sample_rate
                )),
            }
        }
        result
    }

    fn start_substream(
        &mut self,
        stream_data: Substream,
        stream_info: &SoundStreamInfo,
    ) -> Result<SoundInstanceHandle, DecodeError> {
        let result = self.mixer.start_substream(stream_data, stream_info);
        if should_log(&SUBSTREAM_CALLS, 10) || result.is_err() {
            match &result {
                Ok(_) => log("audio: start_substream ok"),
                Err(e) => log(&format!("audio: start_substream ERR {e}")),
            }
        }
        result
    }

    fn stop_sound(&mut self, sound: SoundInstanceHandle) {
        self.mixer.stop_sound(sound);
    }

    fn stop_all_sounds(&mut self) {
        self.mixer.stop_all_sounds();
        let n = STOP_ALL_CALLS.fetch_add(1, Ordering::Relaxed) + 1;
        if n <= 40 || n % 50 == 0 {
            log(&format!("audio: stop_all_sounds n={n}"));
        }
    }

    fn get_sound_position(&self, instance: SoundInstanceHandle) -> Option<f64> {
        self.mixer.get_sound_position(instance)
    }

    fn get_sound_duration(&self, sound: SoundHandle) -> Option<FloatDuration> {
        self.mixer.get_sound_duration(sound)
    }

    fn get_sound_size(&self, sound: SoundHandle) -> Option<u32> {
        self.mixer.get_sound_size(sound)
    }

    fn get_sound_format(&self, sound: SoundHandle) -> Option<&swf::SoundFormat> {
        self.mixer.get_sound_format(sound)
    }

    fn set_sound_transform(&mut self, instance: SoundInstanceHandle, transform: SoundTransform) {
        let n = TRANSFORM_CALLS.fetch_add(1, Ordering::Relaxed) + 1;
        if n <= 40 || n % 100 == 0 {
            log(&format!(
                "audio: set_sound_transform n={n} ll={} lr={} rl={} rr={}",
                transform.left_to_left,
                transform.left_to_right,
                transform.right_to_left,
                transform.right_to_right
            ));
        }
        self.mixer.set_sound_transform(instance, transform);
    }

    fn get_sound_peak(&mut self, instance: SoundInstanceHandle) -> Option<[f32; 2]> {
        self.mixer.get_sound_peak(instance)
    }

    fn volume(&self) -> f32 {
        self.mixer.volume()
    }

    fn set_volume(&mut self, volume: f32) {
        log(&format!("audio: set_volume {volume}"));
        self.mixer.set_volume(volume);
    }

    fn get_sample_history(&self) -> [[f32; 2]; 1024] {
        self.mixer.get_sample_history()
    }
}

fn audio_thread(proxy: ruffle_core::backend::audio::AudioMixerProxy, stop: Arc<AtomicBool>) {
    log("audio: csnd planar mixer thread started");
    unsafe {
        let ch_bytes = RING_FRAMES * core::mem::size_of::<i16>();
        let buf_l = ctru_sys::linearAlloc(ch_bytes) as *mut i16;
        let buf_r = ctru_sys::linearAlloc(ch_bytes) as *mut i16;
        if buf_l.is_null() || buf_r.is_null() {
            log("audio: linearAlloc failed for csnd buffers");
            if !buf_l.is_null() {
                ctru_sys::linearFree(buf_l as *mut _);
            }
            if !buf_r.is_null() {
                ctru_sys::linearFree(buf_r as *mut _);
            }
            return;
        }

        core::ptr::write_bytes(buf_l, 0, RING_FRAMES);
        core::ptr::write_bytes(buf_r, 0, RING_FRAMES);

        let mut scratch = [0i16; CHUNK_FRAMES * 2];
        let mut write_frame: usize = 0;
        let mut last_nz: u32 = 0;

        while write_frame < TARGET_AHEAD_FRAMES {
            last_nz = mix_planar_chunk(&proxy, &mut scratch, buf_l, buf_r, write_frame, CHUNK_FRAMES);
            write_frame = (write_frame + CHUNK_FRAMES) % RING_FRAMES;
        }

        let _ = ctru_sys::GSPGPU_FlushDataCache(buf_l as *const _, ch_bytes as u32);
        let _ = ctru_sys::GSPGPU_FlushDataCache(buf_r as *const _, ch_bytes as u32);

        let flags = SOUND_FORMAT_16BIT | SOUND_REPEAT | SOUND_LINEAR_INTERP | SOUND_ENABLE;
        let rc_l = csndPlaySound(
            CSND_CH_L as i32,
            flags,
            SAMPLE_RATE,
            1.0,
            -1.0,
            buf_l as *mut _,
            buf_l as *mut _,
            ch_bytes as u32,
        );
        let rc_r = csndPlaySound(
            CSND_CH_R as i32,
            flags,
            SAMPLE_RATE,
            1.0,
            1.0,
            buf_r as *mut _,
            buf_r as *mut _,
            ch_bytes as u32,
        );
        CSND_SetVol(SOUND_CHANNEL_8, csnd_vol(1.0, 0.0), 0);
        CSND_SetVol(SOUND_CHANNEL_9, csnd_vol(0.0, 1.0), 0);
        let rc_u = CSND_UpdateInfo(true);

        log(&format!(
            "audio: csndPlaySound started rc_l={rc_l:#x} rc_r={rc_r:#x} rc_u={rc_u:#x} bytes={ch_bytes} init_nz={last_nz}"
        ));

        let start_time = Instant::now();
        let mut tick: u32 = 0;
        let mut total_nz: u64 = 0;
        let mut chunks: u64 = 0;
        let mut saw_nz = false;

        while !stop.load(Ordering::Relaxed) {
            let elapsed_frames =
                ((start_time.elapsed().as_micros() as u64 * SAMPLE_RATE as u64) / 1_000_000) as usize;
            let play_frame = elapsed_frames % RING_FRAMES;
            let ahead = (write_frame + RING_FRAMES - play_frame) % RING_FRAMES;

            if ahead > RING_FRAMES / 2 {
                write_frame = (play_frame + CHUNK_FRAMES) % RING_FRAMES;
            } else if ahead < TARGET_AHEAD_FRAMES {
                let mut to_fill = TARGET_AHEAD_FRAMES - ahead;
                while to_fill >= CHUNK_FRAMES {
                    last_nz =
                        mix_planar_chunk(&proxy, &mut scratch, buf_l, buf_r, write_frame, CHUNK_FRAMES);
                    write_frame = (write_frame + CHUNK_FRAMES) % RING_FRAMES;
                    chunks += 1;
                    total_nz += last_nz as u64;
                    if last_nz > 0 && !saw_nz {
                        saw_nz = true;
                        log(&format!("audio: csnd first nonzero chunk tick={tick} nz={last_nz}"));
                    }
                    to_fill -= CHUNK_FRAMES;
                }
            }

            tick = tick.wrapping_add(1);
            if tick % 1000 == 0 {
                log(&format!(
                    "audio: csnd tick={tick} play={play_frame} write={write_frame} nz={last_nz} total_nz={total_nz} chunks={chunks}"
                ));
            }

            ctru_sys::svcSleepThread(4_000_000);
        }

        CSND_SetPlayState(CSND_CH_L, 0);
        CSND_SetPlayState(CSND_CH_R, 0);
        let _ = CSND_UpdateInfo(true);
        ctru_sys::linearFree(buf_l as *mut _);
        ctru_sys::linearFree(buf_r as *mut _);
    }
}

unsafe fn mix_planar_chunk(
    proxy: &ruffle_core::backend::audio::AudioMixerProxy,
    scratch: &mut [i16; CHUNK_FRAMES * 2],
    buf_l: *mut i16,
    buf_r: *mut i16,
    start_frame: usize,
    frames: usize,
) -> u32 {
    unsafe {
        let count = frames.min(CHUNK_FRAMES);
        let inter = &mut scratch[..count * 2];
        inter.fill(0);
        proxy.mix::<i16>(inter);

        let mut nz = 0u32;
        for f in 0..count {
            let idx = (start_frame + f) % RING_FRAMES;
            let l = inter[f * 2];
            let r = inter[f * 2 + 1];
            if l != 0 || r != 0 {
                nz += 1;
            }
            core::ptr::write_volatile(buf_l.add(idx), l);
            core::ptr::write_volatile(buf_r.add(idx), r);
        }

        let first = count.min(RING_FRAMES - start_frame);
        let _ = ctru_sys::GSPGPU_FlushDataCache(
            buf_l.add(start_frame) as *const _,
            (first * 2) as u32,
        );
        let _ = ctru_sys::GSPGPU_FlushDataCache(
            buf_r.add(start_frame) as *const _,
            (first * 2) as u32,
        );
        if first < count {
            let rem = count - first;
            let _ = ctru_sys::GSPGPU_FlushDataCache(buf_l as *const _, (rem * 2) as u32);
            let _ = ctru_sys::GSPGPU_FlushDataCache(buf_r as *const _, (rem * 2) as u32);
        }

        nz
    }
}