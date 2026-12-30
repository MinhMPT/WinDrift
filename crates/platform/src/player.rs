//! Zero-external-crate local audio player using dynamically-loaded Windows Media Foundation
//! (`IMFSourceReader`) and event-driven WASAPI shared mode (`IAudioClient`).
//!
//! Lifecycle guarantees:
//! - Zero static imports of `mfplat.dll` or `mfreadwrite.dll` (loaded lazily on first play via `LoadLibraryExW`).
//! - Zero threads, zero DLLs, zero audio handles when idle.
//! - Auto-releases WASAPI and Media Foundation handles after 20s paused while retaining position in RAM.
//! - 8ms linear soft fade ramp on play/resume/pause/seek/mute/volume changes to prevent pops.
//! - Zero disk writes during playback or seeking.
use crate::image::Pixels;
use crate::media::Track;
use crate::Post;
use smooth_core::player::{should_release_idle, IDLE_RELEASE_SECS, LOCAL_PLAYER_APP};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::DeleteObject;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::StructuredStorage::{PropVariantToUInt64, PROPVARIANT};
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::Shell::*;

const TICKS_PER_SEC: f64 = 10_000_000.0;
const MF_VERSION: u32 = 0x0002_0070;
const MFSTARTUP_LITE: u32 = 1;
const BUFFER_HNS: i64 = 800_000; // 80 ms
const FADE_SECS: f32 = 0.008; // 8 ms linear ramp
const IDLE_RELEASE: Duration = Duration::from_secs(IDLE_RELEASE_SECS);
const COVER_MAX: i32 = 128;

// Shell property keys (from propkey.h).
const PKEY_TITLE: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xf29f85e0_4ff9_1068_ab91_08002b27b3d9), pid: 2 };
const PKEY_AUTHOR: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xf29f85e0_4ff9_1068_ab91_08002b27b3d9), pid: 4 };
const PKEY_MUSIC_ARTIST: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x56a3372e_ce9c_11d2_9f0e_006097c686f6), pid: 2 };
const PKEY_MEDIA_DURATION: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x64440490_4c8b_11d1_8b70_080036b11a03), pid: 3 };

/// Converts 100-nanosecond Media Foundation / Shell ticks to seconds.
pub fn ticks_to_secs(ticks: u64) -> f64 {
    (ticks as f64 / TICKS_PER_SEC).max(0.0)
}

/// Converts seconds to 100-nanosecond Media Foundation ticks.
pub fn secs_to_ticks(secs: f64) -> i64 {
    (secs.max(0.0) * TICKS_PER_SEC).round() as i64
}

/// Fallback display title extracted from a file path stem.
pub fn fallback_title(path: &Path) -> String {
    path.file_stem().or_else(|| path.file_name()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Linear soft-fade gain ramp to prevent audible clicks/pops during transitions.
#[derive(Clone, Copy, Debug)]
struct FadeRamp {
    current: f32,
    target: f32,
    step: f32,
}

impl FadeRamp {
    fn new(sample_rate: u32, initial: f32, target: f32) -> Self {
        let frames = ((sample_rate as f32 * FADE_SECS).round()).max(1.0);
        Self { current: initial.clamp(0.0, 1.0), target: target.clamp(0.0, 1.0), step: 1.0 / frames }
    }

    fn set_target(&mut self, target: f32) {
        self.target = target.clamp(0.0, 1.0);
    }

    #[inline]
    fn next_gain(&mut self) -> f32 {
        let diff = self.target - self.current;
        if diff.abs() <= self.step {
            self.current = self.target;
        } else {
            self.current += self.step.copysign(diff);
        }
        self.current
    }

    fn at_target(&self) -> bool {
        (self.target - self.current).abs() <= f32::EPSILON
    }
}

/// Dynamically loaded Media Foundation entry points. Zero static imports from `mfplat.dll` / `mfreadwrite.dll`.
struct MfLib {
    plat: HMODULE,
    rw: HMODULE,
    shutdown: unsafe extern "system" fn() -> HRESULT,
    create_media_type: unsafe extern "system" fn(*mut Option<IMFMediaType>) -> HRESULT,
    create_reader: unsafe extern "system" fn(PCWSTR, *mut c_void, *mut Option<IMFSourceReader>) -> HRESULT,
    started: bool,
}

impl MfLib {
    unsafe fn load() -> Result<Self> {
        unsafe {
            let plat = LoadLibraryExW(w!("mfplat.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
            let rw = match LoadLibraryExW(w!("mfreadwrite.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) {
                Ok(h) => h,
                Err(e) => {
                    let _ = FreeLibrary(plat);
                    return Err(e);
                }
            };
            let lookup = |m: HMODULE, name: PCSTR| -> Result<*const ()> { GetProcAddress(m, name).map(|f| f as *const ()).ok_or_else(|| Error::from_hresult(E_FAIL)) };
            let res = (|| -> Result<Self> {
                let startup = std::mem::transmute::<*const (), unsafe extern "system" fn(u32, u32) -> HRESULT>(lookup(plat, s!("MFStartup"))?);
                let shutdown = std::mem::transmute::<*const (), unsafe extern "system" fn() -> HRESULT>(lookup(plat, s!("MFShutdown"))?);
                let create_media_type = std::mem::transmute::<*const (), unsafe extern "system" fn(*mut Option<IMFMediaType>) -> HRESULT>(lookup(plat, s!("MFCreateMediaType"))?);
                let create_reader =
                    std::mem::transmute::<*const (), unsafe extern "system" fn(PCWSTR, *mut c_void, *mut Option<IMFSourceReader>) -> HRESULT>(lookup(rw, s!("MFCreateSourceReaderFromURL"))?);
                let hr = startup(MF_VERSION, MFSTARTUP_LITE);
                hr.ok()?;
                Ok(Self { plat, rw, shutdown, create_media_type, create_reader, started: true })
            })();
            if res.is_err() {
                let _ = FreeLibrary(rw);
                let _ = FreeLibrary(plat);
            }
            res
        }
    }

    unsafe fn create_media_type(&self) -> Result<IMFMediaType> {
        unsafe {
            let mut mt = None;
            (self.create_media_type)(&mut mt).ok()?;
            mt.ok_or_else(|| Error::from_hresult(E_FAIL))
        }
    }

    unsafe fn create_reader(&self, path: &Path) -> Result<IMFSourceReader> {
        unsafe {
            let wide = HSTRING::from(path.as_os_str());
            let mut reader = None;
            (self.create_reader)(PCWSTR(wide.as_ptr()), std::ptr::null_mut(), &mut reader).ok()?;
            reader.ok_or_else(|| Error::from_hresult(E_FAIL))
        }
    }
}

impl Drop for MfLib {
    fn drop(&mut self) {
        unsafe {
            if self.started {
                let _ = (self.shutdown)();
            }
            let _ = FreeLibrary(self.rw);
            let _ = FreeLibrary(self.plat);
        }
    }
}

/// On-demand metadata for the single currently active track.
struct Meta {
    title: String,
    artist: String,
    duration: f64,
    cover: Option<Arc<Pixels>>,
}

fn prop_string(store: &IPropertyStore, key: &PROPERTYKEY) -> Option<String> {
    unsafe {
        let val = store.GetValue(key).ok()?;
        let s = val.to_string();
        let trimmed = s.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_string())
    }
}

fn read_meta(path: &Path) -> Meta {
    let mut title = String::new();
    let mut artist = String::new();
    let mut duration = 0.0;
    let wide = HSTRING::from(path.as_os_str());
    unsafe {
        let store: Result<IPropertyStore> = SHGetPropertyStoreFromParsingName(&wide, None, GPS_FASTPROPERTIESONLY).or_else(|_| SHGetPropertyStoreFromParsingName(&wide, None, GPS_DEFAULT));
        if let Ok(store) = store {
            if let Some(t) = prop_string(&store, &PKEY_TITLE) {
                title = t;
            }
            if let Some(a) = prop_string(&store, &PKEY_MUSIC_ARTIST).or_else(|| prop_string(&store, &PKEY_AUTHOR)) {
                artist = a;
            }
            if let Ok(v) = store.GetValue(&PKEY_MEDIA_DURATION) {
                if let Ok(ticks) = PropVariantToUInt64(&v) {
                    duration = ticks_to_secs(ticks);
                }
            }
        }
    }
    if title.is_empty() {
        title = fallback_title(path);
    }
    let cover = read_cover(&wide);
    Meta { title, artist, duration, cover }
}

fn read_cover(wide: &HSTRING) -> Option<Arc<Pixels>> {
    unsafe {
        let factory: IShellItemImageFactory = SHCreateItemFromParsingName(wide, None).ok()?;
        let bmp = factory.GetImage(SIZE { cx: COVER_MAX, cy: COVER_MAX }, SIIGBF_THUMBNAILONLY | SIIGBF_RESIZETOFIT).ok()?;
        let pixels = crate::image::from_hbitmap(bmp);
        let _ = DeleteObject(bmp.into());
        pixels.map(Arc::new)
    }
}

#[derive(Clone, Debug)]
struct SavedState {
    path: PathBuf,
    title: String,
    artist: String,
    cover: Option<Arc<Pixels>>,
    duration: f64,
    position: f64,
    playing: bool,
    volume: f32,
    muted: bool,
    can_prev: bool,
    can_next: bool,
}

impl SavedState {
    fn to_track(&self) -> Track {
        Track {
            app: LOCAL_PLAYER_APP.into(),
            title: self.title.clone(),
            artist: self.artist.clone(),
            cover: self.cover.clone(),
            playing: self.playing,
            position: self.position.clamp(0.0, if self.duration > 0.0 { self.duration } else { f64::MAX }),
            duration: self.duration.max(0.0),
            at: Instant::now(),
            can_next: self.can_next,
            can_prev: self.can_prev,
            can_seek: self.duration > 0.0,
            source: None,
            sources: 1,
        }
    }
}

#[derive(Clone, Debug)]
enum WorkerCmd {
    Play,
    Pause,
    Seek(f64),
    Volume(f32),
    Muted(bool),
    Nav(bool, bool),
    Stop,
}

struct Shared {
    saved: Option<SavedState>,
    queue: VecDeque<WorkerCmd>,
    volume: f32,
    muted: bool,
    worker_alive: bool,
}

struct EventHandle(HANDLE);
unsafe impl Send for EventHandle {}
unsafe impl Sync for EventHandle {}
impl Drop for EventHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// Lazy controller for the built-in local mini music player.
/// Spawns NO thread and loads NO Media Foundation DLLs until `open()` or `play()` is called.
pub struct Controller {
    shared: Arc<Mutex<Shared>>,
    cmd_event: Arc<EventHandle>,
    worker: Option<JoinHandle<()>>,
    post_track: Post<Option<Track>>,
    post_ended: Post<()>,
}

impl Controller {
    pub fn new(post_track: Post<Option<Track>>, post_ended: Post<()>, volume: f32, muted: bool) -> Self {
        let ev = unsafe { CreateEventW(None, false, false, None) }.unwrap_or(HANDLE::default());
        Self {
            shared: Arc::new(Mutex::new(Shared { saved: None, queue: VecDeque::new(), volume: volume.clamp(0.0, 1.0), muted, worker_alive: false })),
            cmd_event: Arc::new(EventHandle(ev)),
            worker: None,
            post_track,
            post_ended,
        }
    }

    pub fn has_worker(&self) -> bool {
        self.worker.is_some() && self.shared.lock().unwrap().worker_alive
    }

    pub fn open(&mut self, path: PathBuf, can_prev: bool, can_next: bool) {
        self.stop_worker();
        let (volume, muted) = {
            let s = self.shared.lock().unwrap();
            (s.volume, s.muted)
        };
        let state = SavedState { path: path.clone(), title: fallback_title(&path), artist: String::new(), cover: None, duration: 0.0, position: 0.0, playing: true, volume, muted, can_prev, can_next };
        {
            let mut s = self.shared.lock().unwrap();
            s.queue.clear();
            s.saved = Some(state.clone());
        }
        (self.post_track)(Some(state.to_track()));
        self.spawn_worker(state, true);
    }

    pub fn play(&mut self) {
        let spawn = {
            let mut s = self.shared.lock().unwrap();
            let alive = s.worker_alive;
            let Some(saved) = s.saved.as_mut() else { return };
            saved.playing = true;
            if saved.duration > 0.0 && saved.position >= (saved.duration - 0.1).max(0.0) {
                saved.position = 0.0;
            }
            if alive {
                s.queue.push_back(WorkerCmd::Play);
                self.signal();
                None
            } else {
                Some(saved.clone())
            }
        };
        if let Some(state) = spawn {
            self.reap_finished();
            (self.post_track)(Some(state.to_track()));
            self.spawn_worker(state, false);
        }
    }

    pub fn pause(&mut self) {
        let mut s = self.shared.lock().unwrap();
        let alive = s.worker_alive;
        let Some(saved) = s.saved.as_mut() else { return };
        saved.playing = false;
        let snap = if alive {
            s.queue.push_back(WorkerCmd::Pause);
            self.signal();
            None
        } else {
            Some(saved.to_track())
        };
        drop(s);
        if let Some(t) = snap {
            (self.post_track)(Some(t));
        }
    }

    pub fn toggle(&mut self) {
        let playing = self.shared.lock().unwrap().saved.as_ref().is_some_and(|s| s.playing);
        if playing {
            self.pause();
        } else {
            self.play();
        }
    }

    pub fn seek(&mut self, secs: f64) {
        let mut s = self.shared.lock().unwrap();
        let alive = s.worker_alive;
        let Some(saved) = s.saved.as_mut() else { return };
        let clamped = if saved.duration > 0.0 { secs.clamp(0.0, saved.duration) } else { secs.max(0.0) };
        saved.position = clamped;
        let snap = if alive {
            // Coalesce pending seeks so rapid scrubbing never stacks up.
            s.queue.retain(|c| !matches!(c, WorkerCmd::Seek(_)));
            s.queue.push_back(WorkerCmd::Seek(clamped));
            self.signal();
            None
        } else {
            Some(saved.to_track())
        };
        drop(s);
        if let Some(t) = snap {
            (self.post_track)(Some(t));
        }
    }

    pub fn set_volume(&mut self, volume: f32) {
        let v = volume.clamp(0.0, 1.0);
        let mut s = self.shared.lock().unwrap();
        s.volume = v;
        if let Some(saved) = s.saved.as_mut() {
            saved.volume = v;
        }
        if s.worker_alive {
            s.queue.retain(|c| !matches!(c, WorkerCmd::Volume(_)));
            s.queue.push_back(WorkerCmd::Volume(v));
            self.signal();
        }
    }

    pub fn set_muted(&mut self, muted: bool) {
        let mut s = self.shared.lock().unwrap();
        s.muted = muted;
        if let Some(saved) = s.saved.as_mut() {
            saved.muted = muted;
        }
        if s.worker_alive {
            s.queue.push_back(WorkerCmd::Muted(muted));
            self.signal();
        }
    }

    pub fn set_nav(&mut self, can_prev: bool, can_next: bool) {
        let mut s = self.shared.lock().unwrap();
        let alive = s.worker_alive;
        let snap = if let Some(saved) = s.saved.as_mut() {
            saved.can_prev = can_prev;
            saved.can_next = can_next;
            if alive {
                s.queue.push_back(WorkerCmd::Nav(can_prev, can_next));
                self.signal();
                None
            } else {
                Some(saved.to_track())
            }
        } else {
            None
        };
        drop(s);
        if let Some(t) = snap {
            (self.post_track)(Some(t));
        }
    }

    pub fn stop(&mut self) {
        self.stop_worker();
        self.shared.lock().unwrap().saved = None;
        (self.post_track)(None);
    }

    fn signal(&self) {
        if !self.cmd_event.0.is_invalid() {
            unsafe {
                let _ = SetEvent(self.cmd_event.0);
            }
        }
    }

    fn reap_finished(&mut self) {
        if self.worker.as_ref().is_some_and(JoinHandle::is_finished) {
            if let Some(h) = self.worker.take() {
                let _ = h.join();
            }
        }
    }

    fn stop_worker(&mut self) {
        {
            let mut s = self.shared.lock().unwrap();
            s.queue.clear();
            if s.worker_alive {
                s.queue.push_back(WorkerCmd::Stop);
                self.signal();
            }
        }
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }

    fn spawn_worker(&mut self, initial: SavedState, load_meta: bool) {
        self.reap_finished();
        let shared = self.shared.clone();
        let worker_shared = shared.clone();
        let cmd_event = self.cmd_event.clone();
        let post_track = self.post_track.clone();
        let post_ended = self.post_ended.clone();
        shared.lock().unwrap().worker_alive = true;
        let handle = std::thread::Builder::new().name("local-audio".into()).spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            run_worker(worker_shared.clone(), cmd_event, initial, load_meta, post_track, post_ended);
            worker_shared.lock().unwrap().worker_alive = false;
            unsafe { CoUninitialize() };
        });
        match handle {
            Ok(h) => self.worker = Some(h),
            Err(_) => {
                shared.lock().unwrap().worker_alive = false;
                (self.post_track)(None);
            }
        }
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        self.stop_worker();
    }
}

struct AudioOut {
    client: IAudioClient,
    render: IAudioRenderClient,
    event: EventHandle,
    buffer_frames: u32,
    channels: usize,
    sample_rate: u32,
    float_format: bool,
}

impl Drop for AudioOut {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}

unsafe fn open_wasapi() -> Result<AudioOut> {
    unsafe {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
        let fmt_ptr = client.GetMixFormat()?;
        let channels = (*fmt_ptr).nChannels as usize;
        let sample_rate = (*fmt_ptr).nSamplesPerSec;
        let bits = (*fmt_ptr).wBitsPerSample;
        let format_tag = (*fmt_ptr).wFormatTag;
        let float_format = format_tag == 0x0003u16 || (format_tag == 0xFFFE && bits == 32);
        let init_res = client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_EVENTCALLBACK, BUFFER_HNS, 0, fmt_ptr, None);
        CoTaskMemFree(Some(fmt_ptr as _));
        init_res?;
        if channels == 0 || sample_rate == 0 {
            return Err(Error::from_hresult(E_FAIL));
        }
        let event = EventHandle(CreateEventW(None, false, false, None)?);
        client.SetEventHandle(event.0)?;
        let buffer_frames = client.GetBufferSize()?;
        let render: IAudioRenderClient = client.GetService()?;
        Ok(AudioOut { client, render, event, buffer_frames, channels, sample_rate, float_format })
    }
}

unsafe fn configure_reader(mf: &MfLib, path: &Path, channels: usize, sample_rate: u32, float_format: bool) -> Result<(IMFSourceReader, f64, u32)> {
    unsafe {
        let reader = mf.create_reader(path)?;
        reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
        reader.SetStreamSelection(MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32, true)?;
        let mt = mf.create_media_type()?;
        mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        mt.SetGUID(&MF_MT_SUBTYPE, if float_format { &MFAudioFormat_Float } else { &MFAudioFormat_PCM })?;
        mt.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, channels as u32)?;
        mt.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, sample_rate)?;
        let bits = if float_format { 32u32 } else { 16u32 };
        mt.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, bits)?;
        reader.SetCurrentMediaType(MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32, None, &mt)?;
        let actual = reader.GetCurrentMediaType(MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32)?;
        let actual_bits = actual.GetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE).unwrap_or(bits);
        let duration = reader.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION).ok().and_then(|v| PropVariantToUInt64(&v).ok()).map_or(0.0, ticks_to_secs);
        Ok((reader, duration, actual_bits))
    }
}

unsafe fn seek_reader(reader: &IMFSourceReader, secs: f64) {
    unsafe {
        let pv = PROPVARIANT::from(secs_to_ticks(secs));
        let _ = reader.SetCurrentPosition(&GUID::zeroed(), &pv);
    }
}

fn read_more_pcm(reader: &IMFSourceReader, channels: usize, bits: u32, out: &mut VecDeque<f32>) -> Result<(bool, Option<f64>)> {
    unsafe {
        let mut flags = 0u32;
        let mut timestamp = 0i64;
        let mut sample: Option<IMFSample> = None;
        reader.ReadSample(MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32, 0, None, Some(&mut flags), Some(&mut timestamp), Some(&mut sample))?;
        let eof = flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0;
        let pos = (timestamp >= 0).then(|| ticks_to_secs(timestamp as u64));
        if let Some(s) = sample {
            let buf: IMFMediaBuffer = s.ConvertToContiguousBuffer()?;
            let mut ptr = std::ptr::null_mut();
            let mut cur_len = 0u32;
            buf.Lock(&mut ptr, None, Some(&mut cur_len))?;
            if !ptr.is_null() && cur_len > 0 {
                let bytes = std::slice::from_raw_parts(ptr, cur_len as usize);
                if bits == 32 {
                    let floats = bytes.as_chunks::<4>().0;
                    out.reserve(floats.len());
                    for c in floats {
                        out.push_back(f32::from_le_bytes(*c));
                    }
                } else if bits == 16 {
                    let ints = bytes.as_chunks::<2>().0;
                    out.reserve(ints.len());
                    for c in ints {
                        out.push_back(i16::from_le_bytes(*c) as f32 / 32768.0);
                    }
                }
            }
            let _ = buf.Unlock();
            let _ = channels;
        }
        Ok((eof, pos))
    }
}

fn target_gain(playing: bool, muted: bool, volume: f32) -> f32 {
    if playing && !muted {
        volume.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn run_worker(shared: Arc<Mutex<Shared>>, cmd_event: Arc<EventHandle>, mut state: SavedState, load_meta: bool, post_track: Post<Option<Track>>, post_ended: Post<()>) {
    if load_meta {
        let meta = read_meta(&state.path);
        state.title = meta.title;
        state.artist = meta.artist;
        state.cover = meta.cover;
        if meta.duration > 0.0 {
            state.duration = meta.duration;
        }
    }

    let Ok(mf) = (unsafe { MfLib::load() }) else {
        state.playing = false;
        shared.lock().unwrap().saved = Some(state.clone());
        post_track(Some(state.to_track()));
        return;
    };

    let mut out = match unsafe { open_wasapi() } {
        Ok(o) => o,
        Err(_) => {
            state.playing = false;
            shared.lock().unwrap().saved = Some(state.clone());
            post_track(Some(state.to_track()));
            return;
        }
    };

    let (mut reader, mf_dur, mut bits) = match unsafe { configure_reader(&mf, &state.path, out.channels, out.sample_rate, out.float_format) } {
        Ok(r) => r,
        Err(_) => {
            state.playing = false;
            shared.lock().unwrap().saved = Some(state.clone());
            post_track(Some(state.to_track()));
            return;
        }
    };
    if state.duration <= 0.0 && mf_dur > 0.0 {
        state.duration = mf_dur;
    }
    if state.position > 0.05 {
        unsafe { seek_reader(&reader, state.position) };
    }

    {
        let mut s = shared.lock().unwrap();
        s.saved = Some(state.clone());
    }
    post_track(Some(state.to_track()));

    let mut pcm: VecDeque<f32> = VecDeque::with_capacity(out.sample_rate as usize * out.channels / 5);
    let mut ramp = FadeRamp::new(out.sample_rate, 0.0, target_gain(state.playing, state.muted, state.volume));
    let mut eof = false;
    let mut paused_since: Option<Instant> = if state.playing { None } else { Some(Instant::now()) };
    let mut pending_seek: Option<f64> = None;
    let mut device_started = false;
    let mut last_post = Instant::now();

    if state.playing && unsafe { out.client.Start() }.is_ok() {
        device_started = true;
    }

    loop {
        // Drain pending commands.
        let cmds: Vec<WorkerCmd> = shared.lock().unwrap().queue.drain(..).collect();
        let mut stop_now = false;
        for cmd in cmds {
            match cmd {
                WorkerCmd::Stop => {
                    stop_now = true;
                    break;
                }
                WorkerCmd::Play => {
                    if eof && state.duration > 0.0 && state.position >= (state.duration - 0.1).max(0.0) {
                        state.position = 0.0;
                        eof = false;
                        pcm.clear();
                        unsafe { seek_reader(&reader, 0.0) };
                    }
                    state.playing = true;
                    paused_since = None;
                    ramp.set_target(target_gain(true, state.muted, state.volume));
                    if !device_started && unsafe { out.client.Start() }.is_ok() {
                        device_started = true;
                    }
                    shared.lock().unwrap().saved = Some(state.clone());
                    post_track(Some(state.to_track()));
                    last_post = Instant::now();
                }
                WorkerCmd::Pause => {
                    state.playing = false;
                    paused_since = Some(Instant::now());
                    ramp.set_target(0.0);
                    shared.lock().unwrap().saved = Some(state.clone());
                    post_track(Some(state.to_track()));
                    last_post = Instant::now();
                }
                WorkerCmd::Seek(secs) => {
                    let clamped = if state.duration > 0.0 { secs.clamp(0.0, state.duration) } else { secs.max(0.0) };
                    state.position = clamped;
                    if device_started && ramp.current > 0.01 {
                        pending_seek = Some(clamped);
                        ramp.set_target(0.0);
                    } else {
                        pcm.clear();
                        eof = false;
                        unsafe { seek_reader(&reader, clamped) };
                    }
                    shared.lock().unwrap().saved = Some(state.clone());
                    post_track(Some(state.to_track()));
                    last_post = Instant::now();
                }
                WorkerCmd::Volume(v) => {
                    state.volume = v.clamp(0.0, 1.0);
                    if pending_seek.is_none() {
                        ramp.set_target(target_gain(state.playing, state.muted, state.volume));
                    }
                    shared.lock().unwrap().saved = Some(state.clone());
                }
                WorkerCmd::Muted(m) => {
                    state.muted = m;
                    if pending_seek.is_none() {
                        ramp.set_target(target_gain(state.playing, state.muted, state.volume));
                    }
                    shared.lock().unwrap().saved = Some(state.clone());
                }
                WorkerCmd::Nav(can_prev, can_next) => {
                    state.can_prev = can_prev;
                    state.can_next = can_next;
                    shared.lock().unwrap().saved = Some(state.clone());
                    post_track(Some(state.to_track()));
                    last_post = Instant::now();
                }
            }
        }
        if stop_now {
            break;
        }

        // Release audio device + MF handles after staying paused for IDLE_RELEASE.
        if !state.playing && should_release_idle(paused_since, Instant::now(), IDLE_RELEASE) {
            break;
        }

        // If faded down while paused, stop device stream and wait lazily for next command or idle timeout.
        if !state.playing && ramp.at_target() && pending_seek.is_none() {
            if device_started {
                unsafe {
                    let _ = out.client.Stop();
                }
                device_started = false;
            }
            let remaining = paused_since.map_or(IDLE_RELEASE, |at| IDLE_RELEASE.saturating_sub(at.elapsed()));
            let timeout_ms = remaining.as_millis().min(u32::MAX as u128) as u32;
            unsafe {
                WaitForSingleObject(cmd_event.0, timeout_ms);
            }
            continue;
        }

        // Wait until either WASAPI needs more samples or a command arrives.
        let handles = [out.event.0, cmd_event.0];
        let wait = unsafe { WaitForMultipleObjects(&handles, false, 100) };
        if wait == WAIT_EVENT(WAIT_OBJECT_0.0 + 1) {
            continue;
        }

        // Refill WASAPI buffer.
        let padding = match unsafe { out.client.GetCurrentPadding() } {
            Ok(p) => p,
            Err(e) if e.code() == AUDCLNT_E_DEVICE_INVALIDATED => {
                // Output device changed (headphones plugged/unplugged); reopen seamlessly.
                let old_pos = state.position;
                if let Ok(new_out) = unsafe { open_wasapi() } {
                    let new_reader = unsafe { configure_reader(&mf, &state.path, new_out.channels, new_out.sample_rate, new_out.float_format) };
                    if let Ok((nr, _, nbits)) = new_reader {
                        out = new_out;
                        reader = nr;
                        bits = nbits;
                        pcm.clear();
                        unsafe { seek_reader(&reader, old_pos) };
                        ramp = FadeRamp::new(out.sample_rate, 0.0, target_gain(state.playing, state.muted, state.volume));
                        device_started = state.playing && unsafe { out.client.Start() }.is_ok();
                        continue;
                    }
                }
                break;
            }
            Err(_) => continue,
        };

        let avail = out.buffer_frames.saturating_sub(padding);
        if avail == 0 {
            continue;
        }
        let needed_samples = avail as usize * out.channels;
        while pcm.len() < needed_samples && !eof {
            match read_more_pcm(&reader, out.channels, bits, &mut pcm) {
                Ok((hit_eof, _)) => eof = hit_eof,
                Err(_) => {
                    eof = true;
                    break;
                }
            }
        }

        let buf_ptr = match unsafe { out.render.GetBuffer(avail) } {
            Ok(p) => p,
            Err(_) => continue,
        };
        let mut frames_written = 0u32;
        if out.float_format {
            let dst = unsafe { std::slice::from_raw_parts_mut(buf_ptr as *mut f32, needed_samples) };
            for f in 0..avail as usize {
                let g = ramp.next_gain();
                for ch in 0..out.channels {
                    let sample = pcm.pop_front().unwrap_or(0.0);
                    dst[f * out.channels + ch] = sample * g;
                }
                frames_written += 1;
            }
        } else {
            let dst = unsafe { std::slice::from_raw_parts_mut(buf_ptr as *mut i16, needed_samples) };
            for f in 0..avail as usize {
                let g = ramp.next_gain();
                for ch in 0..out.channels {
                    let sample = pcm.pop_front().unwrap_or(0.0) * g;
                    dst[f * out.channels + ch] = (sample.clamp(-1.0, 1.0) * 32767.0) as i16;
                }
                frames_written += 1;
            }
        }
        let _ = unsafe { out.render.ReleaseBuffer(frames_written, 0) };

        if state.playing {
            state.position += frames_written as f64 / out.sample_rate as f64;
            if state.duration > 0.0 {
                state.position = state.position.min(state.duration);
            }
        }

        // Complete deferred seek right after fading to zero to avoid pops.
        if let Some(target_pos) = pending_seek.filter(|_| ramp.at_target()) {
            pending_seek = None;
            pcm.clear();
            eof = false;
            unsafe { seek_reader(&reader, target_pos) };
            state.position = target_pos;
            ramp.set_target(target_gain(state.playing, state.muted, state.volume));
        }

        // Track finished.
        if eof && pcm.is_empty() && state.playing && pending_seek.is_none() {
            state.playing = false;
            if state.duration > 0.0 {
                state.position = state.duration;
            }
            paused_since = Some(Instant::now());
            ramp.set_target(0.0);
            shared.lock().unwrap().saved = Some(state.clone());
            post_track(Some(state.to_track()));
            post_ended(());
            continue;
        }

        if last_post.elapsed() >= Duration::from_secs(1) {
            shared.lock().unwrap().saved = Some(state.clone());
            post_track(Some(state.to_track()));
            last_post = Instant::now();
        }
    }

    // Final position persisted only in RAM.
    shared.lock().unwrap().saved = Some(state);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fade_ramp_is_smooth_bounded_and_hits_exact_endpoints() {
        let mut r = FadeRamp::new(48_000, 0.0, 0.8);
        let mut prev = 0.0;
        let expected_frames = (48_000.0 * FADE_SECS).round() as usize;
        for _ in 0..expected_frames {
            let g = r.next_gain();
            assert!(g >= prev && g <= 0.8 + 1e-6);
            prev = g;
        }
        assert!((r.current - 0.8).abs() < 1e-5);
        assert!(r.at_target());
        r.set_target(0.0);
        for _ in 0..expected_frames {
            r.next_gain();
        }
        assert_eq!(r.current, 0.0);
    }

    #[test]
    fn converts_ticks_and_seconds_and_extracts_fallback_title() {
        assert!((ticks_to_secs(125_000_000) - 12.5).abs() < 1e-9);
        assert_eq!(secs_to_ticks(12.5), 125_000_000);
        assert_eq!(secs_to_ticks(-3.0), 0);
        assert_eq!(fallback_title(Path::new(r"C:\Music\Rainy Night.flac")), "Rainy Night");
    }

    #[test]
    fn controller_spawns_no_worker_when_idle() {
        let mut c = Controller::new(Arc::new(|_| {}), Arc::new(|_| {}), 0.8, false);
        assert!(!c.has_worker());
        c.set_volume(0.5);
        c.set_muted(true);
        c.pause();
        assert!(!c.has_worker());
    }
}
