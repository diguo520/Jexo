//! WASAPI capture for recordings: the speakers' loopback and an optional microphone, mixed to
//! 48 kHz stereo in a WAV file that ffmpeg muxes into the video.

#[cfg(windows)]
mod imp {
    use std::collections::VecDeque;
    use std::ffi::c_void;
    use std::fs::File;
    use std::io::{Seek, SeekFrom, Write};
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::Media::Audio::{
        AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
        DEVICE_STATE_ACTIVE, EDataFlow, IAudioCaptureClient, IAudioClient, IMMDevice,
        IMMDeviceEnumerator, MMDeviceEnumerator, WAVEFORMATEX,
        eCapture as E_CAPTURE, eConsole as E_CONSOLE, eRender as E_RENDER,
    };
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
        CoUninitialize, STGM_READ,
    };
    use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToStringAlloc};
    use windows::core::{GUID, IUnknown, PCWSTR};

    use crate::i18n::tr;

    pub const RATE: u32 = 48_000;
    const CHANNELS: u16 = 2;
    const BITS: u16 = 16;
    const WAVE_FORMAT_PCM: u16 = 1;
    const WAVE_FORMAT_IEEE_FLOAT: u16 = 3;
    const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;
    const KS_FLOAT: GUID = GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);
    const KS_PCM: GUID = GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71);

    #[derive(Clone, Debug)]
    pub struct Device {
        pub id: String,
        pub name: String,
    }

    pub struct Options {
        pub system: bool,
        pub mic: bool,
        pub system_device: Option<String>,
        pub mic_device: Option<String>,
        pub system_volume: u32,
        pub mic_volume: u32,
        pub wav: PathBuf,
    }

    pub struct Session {
        stop: Arc<AtomicBool>,
        thread: Option<std::thread::JoinHandle<()>>,
        pub wav: PathBuf,
    }

    impl Session {
        pub fn stop(mut self) {
            self.stop.store(true, Ordering::SeqCst);
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }
    }

    impl Drop for Session {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }
    }

    fn friendly_name(device: &IMMDevice) -> String {
        let key = PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };
        unsafe {
            if let Ok(store) = device.OpenPropertyStore(STGM_READ)
                && let Ok(mut value) = store.GetValue(&key)
            {
                let name = if let Ok(text) = PropVariantToStringAlloc(&value) {
                    let name = text.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(text.0 as *const c_void));
                    name
                } else {
                    String::new()
                };
                let _ = PropVariantClear(&mut value);
                if !name.is_empty() {
                    return name;
                }
            }
        }
        "Audio device".into()
    }

    fn enumerate(flow: EDataFlow) -> Vec<Device> {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut out = Vec::new();
        unsafe {
            let Ok(enumerator) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None::<&IUnknown>, CLSCTX_ALL) else {
                return out;
            };
            let Ok(collection) = enumerator.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) else {
                return out;
            };
            let count = collection.GetCount().unwrap_or(0);
            for i in 0..count {
                let Ok(device) = collection.Item(i) else { continue };
                let Ok(raw) = device.GetId() else { continue };
                let id = raw.to_string().unwrap_or_default();
                CoTaskMemFree(Some(raw.0 as *const c_void));
                if id.is_empty() {
                    continue;
                }
                out.push(Device { id, name: friendly_name(&device) });
            }
        }
        out
    }

    static CACHE: Mutex<Option<(Vec<Device>, Vec<Device>)>> = Mutex::new(None);

    pub fn refresh_devices() {
        let devices = (enumerate(E_RENDER), enumerate(E_CAPTURE));
        if let Ok(mut cache) = CACHE.lock() {
            *cache = Some(devices);
        }
    }

    fn cached() -> (Vec<Device>, Vec<Device>) {
        if CACHE.lock().is_ok_and(|cache| cache.is_some()) {
            return CACHE.lock().ok().and_then(|cache| cache.clone()).unwrap_or_default();
        }
        refresh_devices();
        CACHE.lock().ok().and_then(|cache| cache.clone()).unwrap_or_default()
    }

    pub fn output_devices() -> Vec<Device> {
        cached().0
    }

    pub fn input_devices() -> Vec<Device> {
        cached().1
    }

    struct Fmt {
        rate: u32,
        channels: usize,
        block: usize,
        bits: u16,
        float: bool,
    }

    fn read_format(mix: *const WAVEFORMATEX) -> Result<Fmt, String> {
        unsafe {
            let format = std::ptr::read_unaligned(mix);
            let tag = format.wFormatTag;
            let channels = format.nChannels;
            let rate = format.nSamplesPerSec;
            let block = format.nBlockAlign;
            let bits = format.wBitsPerSample;
            let sub = if tag == WAVE_FORMAT_EXTENSIBLE {
                Some(std::ptr::read_unaligned((mix as *const u8).add(24) as *const GUID))
            } else {
                None
            };
            let float = tag == WAVE_FORMAT_IEEE_FLOAT || sub == Some(KS_FLOAT);
            let pcm = tag == WAVE_FORMAT_PCM || sub == Some(KS_PCM);
            if !float && !pcm {
                return Err(format!("unsupported audio format {tag}"));
            }
            if !float && bits != 16 && bits != 24 && bits != 32 {
                return Err(format!("unsupported audio depth {bits}"));
            }
            Ok(Fmt {
                rate: rate.max(1),
                channels: (channels as usize).max(1),
                block: block.max(1) as usize,
                bits,
                float,
            })
        }
    }

    struct Source {
        client: IAudioClient,
        capture: IAudioCaptureClient,
        fmt: Fmt,
        volume: f32,
        ratio: f64,
        last: [f32; 2],
        seen: bool,
        frac: f64,
        pending: VecDeque<i16>,
    }

    impl Source {
        fn sample(&self, data: &[u8], channel: usize) -> f32 {
            let width = (self.fmt.bits / 8).max(1) as usize;
            let at = channel * width;
            if at + width > data.len() {
                return 0.;
            }
            match (self.fmt.float, width) {
                (true, 4) => f32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]).clamp(-1., 1.),
                (false, 2) => i16::from_le_bytes([data[at], data[at + 1]]) as f32 / 32768.,
                (false, 3) => {
                    let v = ((data[at] as i32) | ((data[at + 1] as i32) << 8) | ((data[at + 2] as i32) << 16)) << 8 >> 8;
                    v as f32 / 8_388_608.
                }
                (false, 4) => i32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]) as f32 / 2_147_483_648.,
                _ => 0.,
            }
        }

        fn feed(&mut self, frame: [f32; 2]) {
            if !self.seen {
                self.last = frame;
                self.seen = true;
                return;
            }
            let mut t = self.frac;
            while t < 1. {
                let l = self.last[0] * (1. - t as f32) + frame[0] * t as f32;
                let r = self.last[1] * (1. - t as f32) + frame[1] * t as f32;
                let scale = self.volume;
                self.pending.push_back((l * scale * 32767.).clamp(-32768., 32767.) as i16);
                self.pending.push_back((r * scale * 32767.).clamp(-32768., 32767.) as i16);
                t += self.ratio;
            }
            self.frac = t - 1.;
            self.last = frame;
        }

        fn silence(&mut self, frames: u32) {
            for _ in 0..frames {
                self.feed([0., 0.]);
            }
        }

        fn read(&mut self) -> Result<(), String> {
            loop {
                let frames = unsafe { self.capture.GetNextPacketSize().map_err(|e| e.message().to_string())? };
                if frames == 0 {
                    break;
                }
                let mut ptr = std::ptr::null_mut();
                let mut count = 0u32;
                let mut flags = 0u32;
                unsafe {
                    self.capture
                        .GetBuffer(&mut ptr, &mut count, &mut flags, None, None)
                        .map_err(|e| e.message().to_string())?;
                }
                if count > 0 {
                    if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || ptr.is_null() {
                        self.silence(count);
                    } else {
                        let bytes = unsafe { std::slice::from_raw_parts(ptr, count as usize * self.fmt.block) };
                        let channels = self.fmt.channels;
                        for frame in bytes.chunks_exact(self.fmt.block) {
                            let l = self.sample(frame, 0);
                            let r = if channels > 1 { self.sample(frame, 1) } else { l };
                            self.feed([l, r]);
                        }
                    }
                }
                unsafe {
                    self.capture.ReleaseBuffer(count).map_err(|e| e.message().to_string())?;
                }
            }
            Ok(())
        }
    }

    fn open_source(enumerator: &IMMDeviceEnumerator, flow: EDataFlow, id: Option<&str>, loopback: bool, volume: u32) -> Result<Source, String> {
        unsafe {
            let device = match id.filter(|id| !id.is_empty()) {
                Some(id) => {
                    let wide: Vec<u16> = id.encode_utf16().chain([0]).collect();
                    enumerator.GetDevice(PCWSTR(wide.as_ptr())).map_err(|e| e.message().to_string())?
                }
                None => enumerator.GetDefaultAudioEndpoint(flow, E_CONSOLE).map_err(|e| e.message().to_string())?,
            };
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None).map_err(|e| e.message().to_string())?;
            let mix = client.GetMixFormat().map_err(|e| e.message().to_string())?;
            let fmt = read_format(mix);
            let fmt = match fmt {
                Ok(fmt) => fmt,
                Err(err) => {
                    CoTaskMemFree(Some(mix as *const c_void));
                    return Err(err);
                }
            };
            let flags = if loopback { AUDCLNT_STREAMFLAGS_LOOPBACK } else { 0 };
            let result = client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 10_000_000, 0, mix, None);
            CoTaskMemFree(Some(mix as *const c_void));
            result.map_err(|e| e.message().to_string())?;
            let capture: IAudioCaptureClient = client.GetService().map_err(|e| e.message().to_string())?;
            client.Start().map_err(|e| e.message().to_string())?;
            Ok(Source {
                client,
                capture,
                ratio: fmt.rate as f64 / RATE as f64,
                volume: volume.min(100) as f32 / 100.,
                fmt,
                last: [0., 0.],
                seen: false,
                frac: 0.,
                pending: VecDeque::new(),
            })
        }
    }

    fn write_header(file: &mut File, data: u32) -> std::io::Result<()> {
        file.seek(SeekFrom::Start(0))?;
        let mut h = Vec::with_capacity(44);
        h.extend_from_slice(b"RIFF");
        h.extend_from_slice(&(36 + data).to_le_bytes());
        h.extend_from_slice(b"WAVEfmt ");
        h.extend_from_slice(&16u32.to_le_bytes());
        h.extend_from_slice(&1u16.to_le_bytes());
        h.extend_from_slice(&CHANNELS.to_le_bytes());
        h.extend_from_slice(&RATE.to_le_bytes());
        h.extend_from_slice(&(RATE * CHANNELS as u32 * (BITS as u32 / 8)).to_le_bytes());
        h.extend_from_slice(&(CHANNELS * (BITS / 8)).to_le_bytes());
        h.extend_from_slice(&BITS.to_le_bytes());
        h.extend_from_slice(b"data");
        h.extend_from_slice(&data.to_le_bytes());
        file.write_all(&h)
    }

    pub fn start(options: Options) -> Result<Session, String> {
        if let Some(dir) = options.wav.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = stop.clone();
        let wav = options.wav.clone();
        let (ready_tx, ready_rx) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let owned = com.is_ok();
            let run = || -> Result<(), String> {
                let enumerator: IMMDeviceEnumerator =
                    unsafe { CoCreateInstance(&MMDeviceEnumerator, None::<&IUnknown>, CLSCTX_ALL).map_err(|e| e.message().to_string())? };
                let mut sources = Vec::new();
                let mut errors = Vec::new();
                if options.system {
                    match open_source(&enumerator, E_RENDER, options.system_device.as_deref(), true, options.system_volume) {
                        Ok(source) => sources.push(source),
                        Err(err) => errors.push(format!("system: {err}")),
                    }
                }
                if options.mic {
                    match open_source(&enumerator, E_CAPTURE, options.mic_device.as_deref(), false, options.mic_volume) {
                        Ok(source) => sources.push(source),
                        Err(err) => errors.push(format!("microphone: {err}")),
                    }
                }
                if sources.is_empty() {
                    return Err(if errors.is_empty() { "no audio device".into() } else { errors.join("; ") });
                }
                let mut file = File::create(&options.wav).map_err(|e| e.to_string())?;
                write_header(&mut file, 0).map_err(|e| e.to_string())?;
                let started = Instant::now();
                let mut written = 0u32;
                let _ = ready_tx.send(Ok(()));
                while !stop_thread.load(Ordering::Relaxed) {
                    for source in &mut sources {
                        let _ = source.read();
                    }
                    let target = (started.elapsed().as_secs_f64() * RATE as f64) as u32;
                    let frames = target.saturating_sub(written).min(RATE / 10);
                    let mut out = Vec::with_capacity(frames as usize * 2);
                    for _ in 0..frames {
                        let mut l = 0i32;
                        let mut r = 0i32;
                        for source in &mut sources {
                            if let Some(lv) = source.pending.pop_front() {
                                l += lv as i32;
                            }
                            if let Some(rv) = source.pending.pop_front() {
                                r += rv as i32;
                            }
                        }
                        out.push(l.clamp(-32768, 32767) as i16);
                        out.push(r.clamp(-32768, 32767) as i16);
                    }
                    if !out.is_empty() {
                        let bytes = out.len() as u32 * 2;
                        file.write_all(unsafe { std::slice::from_raw_parts(out.as_ptr() as *const u8, bytes as usize) })
                            .map_err(|e| e.to_string())?;
                        written += frames;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                let target = (started.elapsed().as_secs_f64() * RATE as f64) as u32;
                let frames = target.saturating_sub(written);
                if frames > 0 {
                    let mut out = Vec::with_capacity(frames as usize * 2);
                    for _ in 0..frames {
                        let mut l = 0i32;
                        let mut r = 0i32;
                        for source in &mut sources {
                            if let Some(lv) = source.pending.pop_front() { l += lv as i32; }
                            if let Some(rv) = source.pending.pop_front() { r += rv as i32; }
                        }
                        out.push(l.clamp(-32768, 32767) as i16);
                        out.push(r.clamp(-32768, 32767) as i16);
                    }
                    let bytes = out.len() as u32 * 2;
                    file.write_all(unsafe { std::slice::from_raw_parts(out.as_ptr() as *const u8, bytes as usize) })
                        .map_err(|e| e.to_string())?;
                    written += frames;
                }
                for source in &sources {
                    unsafe {
                        let _ = source.client.Stop();
                    }
                }
                write_header(&mut file, written.saturating_mul(CHANNELS as u32 * (BITS as u32 / 8)))
                    .map_err(|e| e.to_string())?;
                file.flush().map_err(|e| e.to_string())?;
                Ok(())
            };
            if let Err(err) = run() {
                let _ = ready_tx.send(Err(err));
            }
            if owned {
                unsafe { CoUninitialize() };
            }
        });
        match ready_rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(())) => Ok(Session { stop, thread: Some(thread), wav }),
            Ok(Err(err)) => {
                let _ = thread.join();
                Err(err)
            }
            Err(_) => {
                stop.store(true, Ordering::SeqCst);
                Err(tr!("Couldn't open the audio device: {err}", err = "timeout").to_string())
            }
        }
    }
}

#[cfg(windows)]
pub use imp::*;

#[cfg(not(windows))]
mod fallback {
    use std::path::PathBuf;

    #[derive(Clone, Debug)]
    pub struct Device {
        pub id: String,
        pub name: String,
    }

    pub struct Options {
        pub system: bool,
        pub mic: bool,
        pub system_device: Option<String>,
        pub mic_device: Option<String>,
        pub system_volume: u32,
        pub mic_volume: u32,
        pub wav: PathBuf,
    }

    pub struct Session {
        pub wav: PathBuf,
    }

    impl Session {
        pub fn stop(self) {}
    }

    pub fn output_devices() -> Vec<Device> {
        Vec::new()
    }

    pub fn input_devices() -> Vec<Device> {
        Vec::new()
    }

    pub fn refresh_devices() {}

    pub fn start(_: Options) -> Result<Session, String> {
        Err("Audio recording is only available on Windows".into())
    }
}

#[cfg(not(windows))]
pub use fallback::*;

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn system_loopback_writes_a_wav() {
        let wav = std::env::temp_dir().join(format!("jexo-audio-test-{}.wav", std::process::id()));
        let options = Options {
            system: true,
            mic: false,
            system_device: None,
            mic_device: None,
            system_volume: 100,
            mic_volume: 100,
            wav: wav.clone(),
        };
        let Ok(session) = start(options) else { return };
        std::thread::sleep(std::time::Duration::from_millis(700));
        let wav = session.wav.clone();
        session.stop();
        let bytes = std::fs::read(&wav).unwrap_or_default();
        let _ = std::fs::remove_file(&wav);
        assert!(bytes.len() > 44, "missing WAV data");
        let data = u32::from_le_bytes([bytes[40], bytes[41], bytes[42], bytes[43]]) as usize;
        let seconds = data as f32 / (RATE as f32 * 4.);
        assert!(seconds > 0.3 && seconds < 2., "unexpected duration {seconds}");
    }
}
