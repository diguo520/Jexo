//! Screen recording on Windows: ffmpeg's gdigrab captures a selected region and encodes MP4 or GIF.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme, Sizable, StyledExt, h_flex};
use gpui_kit::*;

use crate::i18n::tr;
use crate::settings::{self, RecordFormat};

const HUD_W: f32 = 300.;
const HUD_H: f32 = 44.;
const GAP: f32 = 10.;

struct Active {
    child: Child,
    path: PathBuf,
    audio: Option<crate::audio::Session>,
}

static ACTIVE: Mutex<Option<Active>> = Mutex::new(None);

#[derive(Clone, Copy)]
pub struct Region {
    pub display: u32,
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    /// Pixels per logical point on the selected display.
    pub scale: f32,
}

/// The folders Jexo checks, in order, for `ffmpeg.exe`.
pub fn ffmpeg_search_dirs() -> Vec<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .filter(|dir| !dir.as_os_str().is_empty())
        .collect()
}

pub fn ffmpeg_path() -> Option<PathBuf> {
    ffmpeg_search_dirs()
        .into_iter()
        .map(|dir| dir.join("ffmpeg.exe"))
        .find(|exe| exe.is_file())
}

fn ffmpeg() -> Result<PathBuf, String> {
    ffmpeg_path().ok_or_else(|| tr!("ffmpeg was not found in PATH. Install ffmpeg or add its folder to PATH.").to_string())
}

pub fn is_recording() -> bool {
    ACTIVE.lock().map(|a| a.is_some()).unwrap_or(false)
}

fn close_hud(cx: &mut App) {
    if let Some(handle) = cx.try_global::<RecordingHudWindow>().and_then(|w| w.0) {
        let _ = handle.update(cx, |_, window, _| window.remove_window());
    }
    cx.set_global(RecordingHudWindow(None));
}

/// Stops the current recording and keeps the file; returns false when nothing was recording.
pub fn stop(cx: &mut App) -> bool {
    let active = ACTIVE.lock().ok().and_then(|mut a| a.take());
    close_hud(cx);
    let Some(active) = active else { return false };
    finish_async(active, None, cx);
    true
}

pub fn stop_quiet() {
    let active = ACTIVE.lock().ok().and_then(|mut a| a.take());
    if let Some(active) = active {
        let _ = finish(active, None);
    }
}

fn take_finished() -> Option<(Active, bool)> {
    let mut guard = ACTIVE.lock().ok()?;
    let status = guard.as_mut()?.child.try_wait().ok()??;
    let active = guard.take()?;
    Some((active, status.success()))
}

fn finish_async(active: Active, status: Option<bool>, cx: &mut App) {
    cx.spawn(async move |cx| {
        let result = cx.background_executor().spawn(async move { finish(active, status) }).await;
        cx.update(|cx| match result {
            Some(path) => crate::toast::saved(path, cx),
            None => crate::toast::show(tr!("Recording failed"), cx),
        });
    })
    .detach();
}

/// Ends the video and audio captures, then muxes the mixed WAV into the MP4.
fn finish(mut active: Active, status: Option<bool>) -> Option<PathBuf> {
    if status.is_none()
        && let Some(mut stdin) = active.child.stdin.take()
    {
        let _ = stdin.write_all(b"q");
    }
    let ok = match status {
        Some(ok) => ok,
        None => active.child.wait().map(|s| s.success()).unwrap_or(false),
    };
    let wav = active.audio.take().map(|audio| {
        let wav = audio.wav.clone();
        audio.stop();
        wav
    });
    let video_ok = ok && active.path.is_file();
    if video_ok
        && active.path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("mp4"))
        && let Some(wav) = wav.as_ref().filter(|wav| wav.is_file())
    {
        if !mux(&active.path, wav) {
            eprintln!("jexo: could not mux recorded audio");
        }
    }
    if let Some(wav) = wav {
        let _ = std::fs::remove_file(wav);
    }
    video_ok.then_some(active.path)
}

fn mux(video: &Path, wav: &Path) -> bool {
    let Ok(ffmpeg) = ffmpeg() else { return false };
    let stem = video.file_stem().unwrap_or_default().to_string_lossy();
    let tmp = video.with_file_name(format!("{stem}.mux.mp4"));
    let backup = video.with_file_name(format!("{stem}.silent.mp4"));
    let _ = std::fs::remove_file(&backup);
    let status = Command::new(ffmpeg)
        .args(["-y", "-hide_banner", "-loglevel", "error", "-i"])
        .arg(video)
        .arg("-i")
        .arg(wav)
        .args(["-map", "0:v:0", "-map", "1:a:0", "-c:v", "copy", "-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2", "-shortest", "-movflags", "+faststart"])
        .arg(&tmp)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if !status.is_ok_and(|s| s.success()) {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    if std::fs::rename(video, &backup).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    match std::fs::rename(&tmp, video) {
        Ok(()) => {
            let _ = std::fs::remove_file(&backup);
            true
        }
        Err(_) => {
            let _ = std::fs::rename(&backup, video);
            let _ = std::fs::remove_file(&tmp);
            false
        }
    }
}

/// Closes the selection overlay first, then starts recording its region and shows the stop bar.
pub fn begin_region(region: Region, cx: &mut App) {
    if is_recording() || region.width < 2. || region.height < 2. {
        return;
    }
    crate::work(cx, async move |cx| {
        cx.background_executor().timer(Duration::from_millis(160)).await;
        cx.update(|cx| {
            if is_recording() {
                return;
            }
            match start_process(&region, cx) {
                Ok(active) => {
                    *ACTIVE.lock().unwrap() = Some(active);
                    open_hud(&region, cx);
                }
                Err(err) => crate::toast::show(err, cx),
            }
        });
    });
}

fn start_process(region: &Region, cx: &App) -> Result<Active, String> {
    let exe = ffmpeg()?;
    let s = settings::get(cx);
    let dir = s.save_dir();
    let _ = std::fs::create_dir_all(&dir);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let path = dir.join(format!("Jexo Record {stamp}.{}", s.record_format.ext()));
    let x = (region.left * region.scale).round() as i32;
    let y = (region.top * region.scale).round() as i32;
    let w = ((region.width * region.scale).round() as u32).max(2);
    let h = ((region.height * region.scale).round() as u32).max(2);
    let mut cmd = Command::new(&exe);
    cmd.args([
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "gdigrab",
        "-framerate",
        "30",
        "-offset_x",
        &x.to_string(),
        "-offset_y",
        &y.to_string(),
        "-video_size",
        &format!("{w}x{h}"),
        "-i",
        "desktop",
    ]);
    let height = s.record_resolution.height();
    match s.record_format {
        RecordFormat::Mp4 => {
            let vf = match height {
                Some(h) => format!("scale=-2:{h}"),
                None => "scale=trunc(iw/2)*2:trunc(ih/2)*2".into(),
            };
            cmd.args(["-vf", &vf, "-c:v", "libx264", "-preset", "veryfast", "-crf", "23", "-pix_fmt", "yuv420p", "-movflags", "+faststart"]);
        }
        RecordFormat::Gif => {
            let scale = height.map(|h| format!("scale=-2:{h}:flags=lanczos,")).unwrap_or_default();
            cmd.args(["-vf", &format!("{scale}fps=15,split[a][b];[a]palettegen[p];[b][p]paletteuse")]);
        }
    }
    if s.record_max_seconds > 0 {
        cmd.args(["-t", &s.record_max_seconds.to_string()]);
    }
    cmd.arg(&path);
    cmd.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let child = cmd
        .spawn()
        .map_err(|e| tr!("Couldn't start recording: {err}", err = e.to_string()).to_string())?;
    let wav = std::env::temp_dir().join(format!("jexo-record-{}-{stamp}.wav", std::process::id()));
    let audio = (s.record_format == RecordFormat::Mp4 && (s.record_system_audio || s.record_mic))
        .then(|| {
            crate::audio::start(crate::audio::Options {
                system: s.record_system_audio,
                mic: s.record_mic,
                system_device: s.record_system_device.clone(),
                mic_device: s.record_mic_device.clone(),
                system_volume: s.record_system_volume,
                mic_volume: s.record_mic_volume,
                wav: wav.clone(),
            })
        })
        .and_then(|result| match result {
            Ok(session) => Some(session),
            Err(err) => {
                eprintln!("jexo: audio not recorded: {err}");
                let _ = std::fs::remove_file(&wav);
                None
            }
        });
    Ok(Active { child, path, audio })
}

#[derive(Default)]
struct RecordingHudWindow(Option<AnyWindowHandle>);

impl Global for RecordingHudWindow {}

struct Hud {
    started: Instant,
}

impl Render for Hud {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let secs = self.started.elapsed().as_secs();
        let clock = format!("{:02}:{:02}", secs / 60, secs % 60);
        div().size_full().flex().items_center().justify_center().child(
            h_flex()
                .gap_2()
                .pl_3()
                .pr_1p5()
                .py_1p5()
                .rounded_full()
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().border)
                .text_sm()
                .text_color(cx.theme().popover_foreground)
                .child(div().size(px(8.)).rounded_full().bg(hsla(0., 0.85, 0.55, 1.)))
                .child(div().font_medium().child(SharedString::from(clock)))
                .child(div().text_color(cx.theme().muted_foreground).child(tr!("Recording")))
                .child(
                    Button::new("stop-recording")
                        .label(tr!("Stop recording"))
                        .small()
                        .rounded_full()
                        .on_click(|_, window, cx| {
                            window.remove_window();
                            stop(cx);
                        }),
                ),
        )
    }
}

/// Sits just outside the recorded region so the control bar never shows up in the video.
fn open_hud(region: &Region, cx: &mut App) -> Option<(AnyWindowHandle, Entity<Hud>)> {
    let target = cx
        .displays()
        .into_iter()
        .find(|d| u64::from(d.id()) as u32 == region.display)?;
    let (ox, oy) = crate::mac::display_origin(region.display);
    let (dw, dh) = crate::mac::display_points(region.display);
    let (x, y, w, h) = (region.left - ox, region.top - oy, region.width, region.height);
    let below = y + h + GAP + HUD_H <= dh;
    let above = y - GAP - HUD_H >= 0.;
    let top = if below {
        y + h + GAP
    } else if above {
        y - GAP - HUD_H
    } else {
        // Full-screen or nearly full-screen selection has no outside room; keep the stop button reachable.
        (y + GAP).clamp(GAP, (dh - HUD_H - GAP).max(GAP))
    };
    let left = (x + w / 2. - HUD_W / 2.).clamp(GAP, (dw - HUD_W - GAP).max(GAP));
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(left), px(top)),
            size(px(HUD_W), px(HUD_H)),
        ))),
        titlebar: None,
        kind: WindowKind::PopUp,
        focus: false,
        show: true,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        display_id: Some(target.id()),
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let (handle, hud) = crate::open_clear_window(options, cx, |_, cx| {
        cx.new(|_| Hud { started: Instant::now() })
    })
    .ok()?;
    let _ = handle.update(cx, |_, window, _| {
        crate::mac::make_floating(window, crate::mac::Level::Status, false, false)
    });
    cx.set_global(RecordingHudWindow(Some(handle)));
    let hud_for_task = hud.clone();
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(Duration::from_millis(250)).await;
            let keep = cx.update(|cx| {
                if let Some((active, ok)) = take_finished() {
                    close_hud(cx);
                    finish_async(active, Some(ok), cx);
                    return false;
                }
                if !is_recording() {
                    close_hud(cx);
                    return false;
                }
                let _ = hud_for_task.update(cx, |_, cx| cx.notify());
                true
            });
            if !keep {
                break;
            }
        }
    })
    .detach();
    Some((handle, hud))
}
