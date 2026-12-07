use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use ruffle_core::backend::audio::{
    AudioBackend, AudioMixer, DecodeError, RegisterError, SoundHandle, SoundInstanceHandle,
    SoundStreamInfo, SoundTransform, swf,
};
use ruffle_core::impl_audio_mixer_backend;

// 22050 Hz stereo keeps CPU cost down and matches most SWF content here.
const SAMPLE_RATE: u32 = 22_050;
const CHANNELS: u8 = 2;
// ~93ms per buffer: enough headroom to avoid underruns without adding much latency.
const FRAMES_PER_BUF: usize = 2048;

const NDSP_OUTPUT_STEREO: u32 = 1;
const NDSP_INTERP_LINEAR: u32 = 1;
const NDSP_FORMAT_STEREO_PCM16: u16 = 6; // NDSP_CHANNELS(2) | NDSP_ENCODING(PCM16)<<2
const NDSP_WBUF_DONE: u8 = 3;

#[repr(C)]
#[derive(Copy, Clone)]
struct NdspAdpcmData {
    index: u16,
    history0: i16,
    history1: i16,
}

#[repr(C)]
struct NdspWaveBuf {
    data_vaddr: *mut core::ffi::c_void,
    nsamples: u32,
    adpcm_data: *mut NdspAdpcmData,
    offset: u32, // used for capture
    looping: bool,
    status: u8,
    sequence_id: u16,
    next: *mut NdspWaveBuf,
}

unsafe extern "C" {
    fn ndspInit() -> i32;
    fn ndspExit();
    fn ndspSetOutputMode(mode: u32);
    fn ndspChnReset(id: i32);
    fn ndspChnSetInterp(id: i32, interp_type: u32);
    fn ndspChnSetFormat(id: i32, format: u16);
    fn ndspChnSetRate(id: i32, rate: f32);
    fn ndspChnSetMix(id: i32, mix: *mut f32);
    fn ndspChnWaveBufClear(id: i32);
    fn ndspChnWaveBufAdd(id: i32, buf: *mut NdspWaveBuf);
}

fn log(msg: &str) {
    let _ = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("/3ds/ruffle/run.log")
        .and_then(|mut f| {
            use std::io::Write;
            writeln!(f, "{msg}")
        });
}

struct NdspGuard;
impl Drop for NdspGuard {
    fn drop(&mut self) {
        unsafe {
            ndspChnWaveBufClear(0);
            ndspChnReset(0);
            ndspExit();
        }
    }
}

pub struct NdspAudioBackend {
    _guard: NdspGuard,
    mixer: AudioMixer,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl NdspAudioBackend {
    pub fn new() -> Result<Self, i32> {
        let rc = unsafe { ndspInit() };
        if rc != 0 {
            return Err(rc);
        }

        unsafe {
            ndspSetOutputMode(NDSP_OUTPUT_STEREO);
            ndspChnReset(0);
            ndspChnSetInterp(0, NDSP_INTERP_LINEAR);
            ndspChnSetRate(0, SAMPLE_RATE as f32);
            ndspChnSetFormat(0, NDSP_FORMAT_STEREO_PCM16);
            // Stereo: front L full on left, front R full on right.
            let mut mix = [0.0f32; 12];
            mix[0] = 1.0; // front left
            mix[1] = 1.0; // front right
            // aux0/aux1 mirrors (some setups read them)
            mix[4] = 1.0;
            mix[5] = 1.0;
            mix[8] = 1.0;
            mix[9] = 1.0;
            ndspChnSetMix(0, mix.as_mut_ptr());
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
            log("audio: failed to spawn mixer thread, running silent");
        } else {
            log(&format!(
                "audio: ndsp ready ({} Hz, stereo, {} frames/buf)",
                SAMPLE_RATE, FRAMES_PER_BUF
            ));
        }

        Ok(Self {
            _guard: NdspGuard,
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
        // NdspGuard drops after thread is gone.
    }
}

impl AudioBackend for NdspAudioBackend {
    impl_audio_mixer_backend!(mixer);

    fn play(&mut self) {}

    fn pause(&mut self) {
        // Mixer keeps state; ndsp keeps playing buffers we've queued.
        // A full pause would need channel pause + draining; keep simple.
    }
}

fn audio_thread(proxy: ruffle_core::backend::audio::AudioMixerProxy, stop: Arc<AtomicBool>) {
    unsafe {
        let bytes = FRAMES_PER_BUF * 2 * core::mem::size_of::<i16>();
        let buf0 = ctru_sys::linearAlloc(bytes) as *mut i16;
        let buf1 = ctru_sys::linearAlloc(bytes) as *mut i16;
        if buf0.is_null() || buf1.is_null() {
            if !buf0.is_null() {
                ctru_sys::linearFree(buf0 as *mut _);
            }
            if !buf1.is_null() {
                ctru_sys::linearFree(buf1 as *mut _);
            }
            log("audio: linearAlloc failed");
            return;
        }

        core::ptr::write_bytes(buf0, 0, FRAMES_PER_BUF * 2);
        core::ptr::write_bytes(buf1, 0, FRAMES_PER_BUF * 2);

        let mut wave0: NdspWaveBuf = core::mem::zeroed();
        let mut wave1: NdspWaveBuf = core::mem::zeroed();
        wave0.data_vaddr = buf0 as *mut core::ffi::c_void;
        wave0.nsamples = FRAMES_PER_BUF as u32;
        wave1.data_vaddr = buf1 as *mut core::ffi::c_void;
        wave1.nsamples = FRAMES_PER_BUF as u32;

        let bufs: [*mut i16; 2] = [buf0, buf1];
        let waves: [*mut NdspWaveBuf; 2] = [
            &mut wave0 as *mut NdspWaveBuf,
            &mut wave1 as *mut NdspWaveBuf,
        ];

        // Prime both buffers so ndsp has something to play immediately.
        for i in 0..2 {
            fill_and_queue(&proxy, bufs[i], waves[i]);
        }

        while !stop.load(Ordering::Relaxed) {
            let mut queued_any = false;
            for i in 0..2 {
                let status = core::ptr::read_volatile(&(*waves[i]).status);
                // DONE or FREE means ndsp finished with it; refill and requeue.
                if status == NDSP_WBUF_DONE || status == 0 {
                    fill_and_queue(&proxy, bufs[i], waves[i]);
                    queued_any = true;
                }
            }
            if !queued_any {
                // Both buffers still playing/queued; wait a bit.
                ctru_sys::svcSleepThread(5_000_000); // 5ms
            } else {
                // Yield so the game thread keeps running smoothly.
                ctru_sys::svcSleepThread(1_000_000); // 1ms
            }
        }

        ndspChnWaveBufClear(0);
        // Give DSP a moment to stop reading before freeing linear buffers.
        ctru_sys::svcSleepThread(10_000_000);
        ctru_sys::linearFree(buf0 as *mut _);
        ctru_sys::linearFree(buf1 as *mut _);
    }
}

unsafe fn fill_and_queue(
    proxy: &ruffle_core::backend::audio::AudioMixerProxy,
    buf: *mut i16,
    wave: *mut NdspWaveBuf,
) {
    unsafe {
        let samples = core::slice::from_raw_parts_mut(buf, FRAMES_PER_BUF * 2);
        // Silence first so underrun/mixer gaps are silent, not stale audio.
        for s in samples.iter_mut() {
            *s = 0;
        }
        proxy.mix::<i16>(samples);

        // Ensure DSP sees the mixed samples.
        let _ =
            ctru_sys::GSPGPU_FlushDataCache(samples.as_ptr() as *mut _, (samples.len() * 2) as u32);

        (*wave).nsamples = FRAMES_PER_BUF as u32;
        (*wave).status = 0;
        (*wave).looping = false;
        ndspChnWaveBufAdd(0, wave);
    }
}
