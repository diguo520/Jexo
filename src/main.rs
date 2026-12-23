// A tray app; a console would open beside it. Redirected output still reaches a log.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(target_os = "macos")]
mod alloc;
mod audio;
mod backdrop;
mod doc;
mod editor;
mod export;
mod i18n;
mod inline;

#[cfg(target_os = "macos")]
mod mac;
mod ocr;
mod record;
mod secret;
mod translate;
mod onboarding;
mod overlay;
mod paint;
mod pin;
mod pixels;
mod preview;
mod scrolling;
mod settings;
mod settings_window;
mod single;
mod stitch;
mod text_edit;
mod tiled;
mod toast;
mod update;
#[cfg(target_os = "macos")]
mod window_capture;
#[cfg(windows)]
mod win;
#[cfg(target_os = "linux")]
mod linux;

// Windows and Linux answer to the macOS names, so the shared code calls one set of functions.
#[cfg(windows)]
use win::{self as mac, window_capture};
#[cfg(target_os = "linux")]
use linux::{self as mac, window_capture};

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::StreamExt;
use futures::channel::mpsc;
use global_hotkey::hotkey::{Code, HotKey};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use gpui_kit::component::Theme;
use gpui_kit::*;
use tray_icon::menu::{CheckMenuItem, IconMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{TrayIcon, TrayIconBuilder};

use crate::i18n::tr;
use crate::settings::Capture;
use crate::tiled::TiledImage;

gpui_kit::assets::icon_assets!(
    AppIcons,
    [
        ArrowLeftRight,
        Camera,
        Check,
        Circle,
        CircleDot,
        CircleStop,
        Command,
        Copy,
        Crop,
        Download,
        Eraser,
        Flashlight,
        Grid3x3,
        GripVertical,
        Highlighter,
        Image,
        Keyboard,
        Languages,
        Maximize2,
        Menu,
        Minimize2,
        MoveUpRight,
        Pen,
        Pencil,
        Pin,
        Redo2,
        Ruler,
        ScanLine,
        ScanText,
        Search,
        Settings,
        Shuffle,
        Slash,
        Square,
        SquareDashedMousePointer,
        Type,
        Undo2,
        Video,
        Wrench,
        X
    ]
);

#[cfg(target_os = "macos")]
#[global_allocator]
static ALLOCATOR: alloc::PixelAwareAlloc = alloc::PixelAwareAlloc;

struct JexoAssets;

/// Jexo's own icons, for style variants that have no Lucide icon.
const VARIANT_ICONS: &[(&str, &[u8])] = &[
    ("variants/arrow-block.svg", include_bytes!("variants/arrow-block.svg")),
    ("variants/arrow-bold.svg", include_bytes!("variants/arrow-bold.svg")),
    ("variants/arrow-double.svg", include_bytes!("variants/arrow-double.svg")),
    ("variants/arrow-thin.svg", include_bytes!("variants/arrow-thin.svg")),
    ("variants/counter-bubble.svg", include_bytes!("variants/counter-bubble.svg")),
    ("variants/counter-circle.svg", include_bytes!("variants/counter-circle.svg")),
    ("variants/line-dashed.svg", include_bytes!("variants/line-dashed.svg")),
    ("variants/line-solid.svg", include_bytes!("variants/line-solid.svg")),
    ("variants/oval-outline.svg", include_bytes!("variants/oval-outline.svg")),
    ("variants/oval-sketch.svg", include_bytes!("variants/oval-sketch.svg")),
    ("variants/oval-solid.svg", include_bytes!("variants/oval-solid.svg")),
    ("variants/oval-tinted.svg", include_bytes!("variants/oval-tinted.svg")),
    ("variants/pen-free.svg", include_bytes!("variants/pen-free.svg")),
    ("variants/pen-oval.svg", include_bytes!("variants/pen-oval.svg")),
    ("variants/pen-rect.svg", include_bytes!("variants/pen-rect.svg")),
    ("variants/rect-outline.svg", include_bytes!("variants/rect-outline.svg")),
    ("variants/rect-sketch.svg", include_bytes!("variants/rect-sketch.svg")),
    ("variants/rect-solid.svg", include_bytes!("variants/rect-solid.svg")),
    ("variants/rect-tinted.svg", include_bytes!("variants/rect-tinted.svg")),
    ("variants/round.svg", include_bytes!("variants/round.svg")),
    ("variants/square.svg", include_bytes!("variants/square.svg")),
    ("variants/text-label.svg", include_bytes!("variants/text-label.svg")),
    ("variants/text-plain.svg", include_bytes!("variants/text-plain.svg")),
];

impl AssetSource for JexoAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, bytes)) = VARIANT_ICONS.iter().find(|(p, _)| *p == path) {
            return Ok(Some(Cow::Borrowed(*bytes)));
        }
        match AppIcons.load(path)? {
            Some(bytes) => Ok(Some(bytes)),
            None => gpui_kit::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut all = gpui_kit::assets::Assets.list(path)?;
        all.extend(AppIcons.list(path)?);
        Ok(all)
    }
}

enum Command {
    Capture(Capture, Instant),
    Welcome,
    CheckForUpdates,
    Cancel,
    OpenFile,
    Open(PathBuf),
    CloseAllPins,
    /// A capture asked for by `jexo --capture`, which any local process can run.
    Automation(Capture, Option<single::Then>),
    ToggleLaunchAtLogin,
    Menu(String),
    Quit,
}

/// Tray and hotkeys stop working when these are dropped.
struct Resident {
    /// `None` with `--once`, which also leaves the hotkeys unbound.
    tray: Option<TrayIcon>,
    /// `None` on Wayland, where the portal binds Jexo's shortcuts.
    hotkeys: Option<GlobalHotKeyManager>,
    #[cfg(target_os = "linux")]
    portal_keys: Option<linux::portal::Shortcuts>,
    registered: Vec<HotKey>,
    bound: Arc<Mutex<HashMap<u32, Capture>>>,
    escape: HotKey,
    system_keys_off: Option<mac::SystemKeysOff>,
}

impl Global for Resident {}

/// Whether this Jexo was started with `--once` and quits when it has nothing left to do.
pub fn once(cx: &App) -> bool {
    cx.global::<Resident>().tray.is_none()
}

static WORKING: AtomicUsize = AtomicUsize::new(0);

/// Keeps a `--once` Jexo running until dropped, for work that no open window stands for.
pub struct Working(());

impl Working {
    pub fn new() -> Self {
        WORKING.fetch_add(1, Ordering::SeqCst);
        Self(())
    }
}

impl Drop for Working {
    fn drop(&mut self) {
        WORKING.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Spawns `f` detached, as `Working` until it ends.
pub fn work(cx: &App, f: impl AsyncFnOnce(&mut AsyncApp) + 'static) {
    let working = Working::new();
    cx.spawn(async move |cx| {
        let _working = working;
        f(cx).await
    })
    .detach();
}

fn quit_when_done(cx: &App) {
    cx.spawn(async |cx| {
        loop {
            cx.background_executor().timer(Duration::from_millis(250)).await;
            let busy = WORKING.load(Ordering::SeqCst) > 0 || cx.update(|cx| !cx.windows().is_empty());
            // On Linux what was copied is gone once Jexo quits, so it stays until something else is copied.
            #[cfg(target_os = "linux")]
            let busy = busy || linux::holds_clipboard();
            if !busy {
                return cx.update(|cx| cx.quit());
            }
        }
    })
    .detach();
}

/// Bindings are written with `cmd`, which is Ctrl on Windows and Linux.
pub fn keys(keys: &'static str) -> &'static str {
    match !cfg!(target_os = "macos") {
        true => Box::leak(keys.replace("cmd", "ctrl").into_boxed_str()),
        false => keys,
    }
}

/// Binds Jexo's shortcuts. On Windows they follow the key whatever the layout, as they do on macOS.
pub fn bind_keys(cx: &mut App, bindings: impl IntoIterator<Item = KeyBinding>) {
    #[cfg(windows)]
    win::bind_keys(cx, bindings);
    #[cfg(not(windows))]
    cx.bind_keys(bindings);
}

/// The key a shortcut handler matches: on Windows the US key in its place, whatever the layout types.
pub fn shortcut_key(key: &str) -> &str {
    #[cfg(windows)]
    if let Some((name, _)) = win::physical_key(key) {
        return name;
    }
    key
}

/// `mac` on macOS and `windows` on Windows and Linux, for text that names keys or parts of the system.
pub const fn platform_text(mac: &'static str, windows: &'static str) -> &'static str {
    if cfg!(target_os = "macos") { mac } else { windows }
}

/// `platform_text` for the few names Linux doesn't share with Windows.
pub const fn os_text(mac: &'static str, windows: &'static str, linux: &'static str) -> &'static str {
    if cfg!(target_os = "linux") { linux } else { platform_text(mac, windows) }
}

/// Whether Jexo reads the screen and places its own windows. A Wayland session allows
/// neither, so there captures go through the desktop's screenshot portal and nothing floats.
pub fn direct_screen() -> bool {
    #[cfg(target_os = "linux")]
    return linux::direct();
    #[cfg(not(target_os = "linux"))]
    true
}

/// A focused overlay can still miss `Esc` while AppKit finishes closing the
/// previous one, so `Esc` is a global hotkey for exactly as long as an overlay is up.
pub fn grab_escape(on: bool, cx: &App) {
    let resident = cx.global::<Resident>();
    let Some(hotkeys) = &resident.hotkeys else { return };
    let result = if on { hotkeys.register(resident.escape) } else { hotkeys.unregister(resident.escape) };
    if let Err(err) = result {
        eprintln!("jexo: Esc hotkey: {err}");
    }
}

pub fn suspend_hotkeys(cx: &mut App) {
    let resident = cx.global_mut::<Resident>();
    if let Some(hotkeys) = &resident.hotkeys {
        let _ = hotkeys.unregister_all(&resident.registered);
    }
    resident.registered.clear();
    resident.bound.lock().unwrap().clear();
    resident.system_keys_off.get_or_insert_with(mac::SystemKeysOff::new);
}

/// Re-reads the capture hotkeys from settings. Returns the ones the system refused.
pub fn reload_hotkeys(cx: &mut App) -> Vec<String> {
    let wanted: Vec<(Capture, String)> = Capture::ALL
        .iter()
        .filter(|c| c.available() && !once(cx))
        .filter_map(|&c| settings::get(cx).hotkey(c).map(|k| (c, k)))
        .collect();
    #[cfg(target_os = "linux")]
    if !direct_screen() {
        bind_portal_keys(wanted, cx);
        return Vec::new();
    }
    let resident = cx.global_mut::<Resident>();
    resident.system_keys_off = None;
    let Some(hotkeys) = &resident.hotkeys else { return Vec::new() };
    let _ = hotkeys.unregister_all(&resident.registered);
    resident.registered.clear();
    let mut bound = resident.bound.lock().unwrap();
    bound.clear();
    let mut failed = Vec::new();
    for (capture, keys) in wanted {
        let Ok(hotkey) = keys.parse::<HotKey>() else {
            failed.push(keys);
            continue;
        };
        match hotkeys.register(hotkey) {
            Ok(()) => {
                bound.insert(hotkey.id(), capture);
                resident.registered.push(hotkey);
            }
            Err(_) => failed.push(keys),
        }
    }
    failed
}

/// Hands the shortcuts to the portal, which may ask the user and may bind other keys. The
/// session before is closed first, so the desktop sees one set from Jexo.
#[cfg(target_os = "linux")]
fn bind_portal_keys(wanted: Vec<(Capture, String)>, cx: &mut App) {
    use linux::portal::{Binding, bind, trigger};
    cx.global_mut::<Resident>().portal_keys = None;
    if wanted.is_empty() {
        return;
    }
    let bindings = wanted
        .iter()
        .map(|(c, keys)| Binding { id: c.cli_name(), description: c.label().trim_end_matches('…').to_string(), trigger: Some(trigger(keys)) })
        .collect();
    let (pressed, mut ids) = mpsc::unbounded();
    let (failed, why) = futures::channel::oneshot::channel();
    let (keys, run) = bind(bindings, pressed, failed);
    cx.global_mut::<Resident>().portal_keys = Some(keys);
    cx.background_executor().spawn(run).detach();
    cx.spawn(async move |cx| {
        static TOLD: AtomicBool = AtomicBool::new(false);
        if let Ok(why) = why.await {
            eprintln!("jexo: the desktop can't bind shortcuts: {why}");
            if !TOLD.swap(true, Ordering::Relaxed) {
                cx.update(|cx| toast::show(tr!("This desktop doesn't let apps set shortcuts. Add them in its keyboard settings, as jexo --capture area"), cx));
            }
        }
    })
    .detach();
    cx.spawn(async move |cx| {
        while let Some(id) = ids.next().await {
            if let Some(capture) = Capture::from_cli(&id) {
                cx.update(|cx| handle(Command::Capture(capture, Instant::now()), cx));
            }
        }
    })
    .detach();
}

/// `reload_hotkeys`, with one toast for the shortcuts the system refused.
pub fn rebind_hotkeys(cx: &mut App) {
    let failed: Vec<String> = reload_hotkeys(cx).iter().map(|keys| settings_window::pretty(keys)).collect();
    match &failed[..] {
        [] => {}
        [one] => toast::show(tr!("{keys} is taken by another app", keys = one), cx),
        all => toast::show(tr!("{keys} are taken by other apps", keys = all.join(", ")), cx),
    }
    refresh_tray(cx);
}

pub fn set_launch_at_login(on: bool, cx: &mut App) {
    if let Err(err) = settings::set_launch_at_login(on) {
        toast::show(tr!("Couldn't change login item: {err}", err = err), cx);
    }
    refresh_tray(cx);
}

fn load_theme(cx: &mut App) {
    let set: gpui_kit::component::theme::ThemeSet =
        serde_json::from_str(include_str!("theme.json")).expect("theme.json is valid");
    let theme = Theme::global_mut(cx);
    for config in set.themes {
        let config = std::rc::Rc::new(config);
        if config.mode.is_dark() {
            theme.dark_theme = config;
        } else {
            theme.light_theme = config;
        }
    }
    Theme::sync_system_appearance(None, cx);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    let open = arg("--open");
    let capture = match arg("--capture") {
        Some(name) => match Capture::from_cli(&name) {
            Some(c) => Some(c),
            None => {
                let names: Vec<String> = Capture::ALL.into_iter().map(Capture::cli_name).collect();
                eprintln!("jexo: unknown capture {name:?}; one of: {}", names.join(", "));
                std::process::exit(2);
            }
        },
        None => None,
    };
    let then = arg("--then").map(|list| {
        single::Then::parse(&list).unwrap_or_else(|word| {
            eprintln!("jexo: unknown --then {word:?}; a list of: {}", single::Then::WORDS.join(", "));
            std::process::exit(2);
        })
    });
    let capture = capture.map(|c| (c, then));
    let once = args.iter().any(|a| a == "--once");
    if once && open.is_none() && capture.is_none() {
        eprintln!("jexo: --once needs --capture or --open");
        std::process::exit(2);
    }
    if args.iter().any(|a| a == "--quit") {
        return single::quit();
    }
    #[cfg(windows)]
    win::dpi_aware();
    if single::forward(open.as_deref().map(std::path::Path::new), capture) {
        return;
    }
    gpui_kit::application().with_assets(JexoAssets).run(move |cx| {
        gpui_kit::init(cx);
        load_theme(cx);
        cx.set_activation_policy(ActivationPolicy::Accessory);
        // Jexo lives in the tray; off macOS GPUI would quit with the last window.
        cx.set_quit_mode(QuitMode::Explicit);
        let first_launch = !settings::path().exists();
        settings::load(cx);
        i18n::apply(cx);
        apply_appearance(cx);
        editor::bind_keys(cx);
        pin::bind_keys(cx);
        preview::bind_keys(cx);
        settings_window::bind_keys(cx);

        let (tx, mut rx) = mpsc::unbounded();
        if let Some(file) = open {
            let _ = tx.unbounded_send(Command::Open(file.into()));
        }
        // The welcome window walks through permissions and shortcuts.
        if first_launch && capture.is_none() && !once {
            let _ = tx.unbounded_send(Command::Welcome);
        }
        if let Some((capture, then)) = capture {
            let _ = tx.unbounded_send(Command::Automation(capture, then));
        }
        // The next launch starts its own Jexo, so one that is about to quit never gets its request.
        if !once {
            single::listen(tx.clone());
        }
        #[cfg(windows)]
        win::update::note_installed_version();
        #[cfg(target_os = "linux")]
        {
            linux::init(cx);
            linux::install_menu_entry();
        }
        let resident = install_resident(tx, once);
        cx.set_global(resident);
        for keys in reload_hotkeys(cx) {
            eprintln!("jexo: couldn't register {keys}");
        }
        refresh_tray(cx);
        if !once {
            ocr::warm_up(cx);
            update::start(cx);
        }

        cx.spawn(async move |cx| {
            while let Some(command) = rx.next().await {
                cx.update(|cx| handle(command, cx));
            }
        })
        .detach();
        if once {
            quit_when_done(cx);
        }
        eprintln!("jexo: ready");
    });
}

fn install_resident(tx: mpsc::UnboundedSender<Command>, once: bool) -> Resident {
    let hotkeys = direct_screen().then(|| GlobalHotKeyManager::new().expect("hotkey manager"));
    let escape = HotKey::new(None, Code::Escape);
    let escape_id = escape.id();
    let bound: Arc<Mutex<HashMap<u32, Capture>>> = Arc::default();
    let hotkey_tx = tx.clone();
    let lookup = bound.clone();
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if event.state != HotKeyState::Pressed {
            return;
        }
        let command = if event.id == escape_id {
            Command::Cancel
        } else {
            match lookup.lock().unwrap().get(&event.id) {
                Some(&capture) => Command::Capture(capture, Instant::now()),
                None => return,
            }
        };
        let _ = hotkey_tx.unbounded_send(command);
    }));

    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        let id = event.id.0.as_str();
        let command = match id {
            "open" => Command::OpenFile,
            "pins" => Command::CloseAllPins,
            "login" => Command::ToggleLaunchAtLogin,
            "quit" => Command::Quit,
            "update" => Command::CheckForUpdates,
            _ => match Capture::ALL.iter().find(|c| format!("{c:?}") == id) {
                Some(&capture) => Command::Capture(capture, Instant::now()),
                None => Command::Menu(id.to_string()),
            },
        };
        let _ = tx.unbounded_send(command);
    }));

    let tray = (!once).then(|| {
        let tray = TrayIconBuilder::new().with_menu(Box::new(tray_menu(&settings::Settings::default(), None, false)));
        #[cfg(target_os = "macos")]
        let tray = tray.with_icon_templated(tray_glyph(false));
        #[cfg(not(target_os = "macos"))]
        let tray = tray.with_icon(tray_jexo(false));
        tray.with_tooltip("Jexo").build().expect("tray icon")
    });

    Resident {
        tray,
        hotkeys,
        #[cfg(target_os = "linux")]
        portal_keys: None,
        registered: Vec::new(),
        bound,
        escape,
        system_keys_off: None,
    }
}

/// Same order as the alternative: the frequent captures on top, the rest under "More".
fn tray_menu(s: &settings::Settings, available: Option<&str>, installing: bool) -> Menu {
    let update = match available {
        _ if settings::dev() => IconMenuItem::with_id("update", "Jexo Dev", false, None, None),
        Some(version) if installing => IconMenuItem::with_id("update", tr!("Updating to Jexo {version}…", version = version), false, None, None),
        Some(version) => IconMenuItem::with_id("update", tr!("Update to Jexo {version}…", version = version), true, Some(red_dot()), None),
        None => IconMenuItem::with_id("update", tr!("Check for Updates…"), true, None, None),
    };
    // Windows menus show the keys after a tab, written here as Settings writes them.
    let labeled = |c: Capture, label: String| match s.hotkey(c) {
        Some(keys) if cfg!(windows) => MenuItem::with_id(format!("{c:?}"), format!("{label}	{}", settings_window::pretty(&keys)), true, None),
        keys => MenuItem::with_id(format!("{c:?}"), label, true, keys.and_then(|k| k.parse().ok())),
    };
    let item = |c: Capture| labeled(c, c.label().to_string());
    let more = Submenu::new(tr!("More"), true);
    let _ = more.append(&labeled(Capture::Delayed, tr!("Delayed Screenshot ({n}s)", n = s.delay_seconds)));
    let _ = more.append(&labeled(Capture::DelayedArea, tr!("Delayed Area Capture ({n}s)", n = s.delay_seconds)));
    // A Wayland session leaves out what needs Jexo's own selection or floating windows.
    for c in [Capture::RepeatArea, Capture::ActiveWindow, Capture::ScrollingUp].into_iter().filter(|c| c.available()) {
        let _ = more.append(&item(c));
    }
    let _ = more.append_items(&[
        &PredefinedMenuItem::separator(),
        &MenuItem::with_id("open", tr!("Open File…"), true, None),
        &item(Capture::Clipboard),
    ]);
    if direct_screen() {
        let _ = more.append(&MenuItem::with_id("pins", tr!("Close All Pins"), true, None));
    }
    let menu = Menu::new();
    let _ = menu.append_items(&[&item(Capture::Reopen), &PredefinedMenuItem::separator(), &item(Capture::Area), &item(Capture::Fullscreen)]);
    for c in [Capture::Scrolling].into_iter().filter(|c| c.available()) {
        let _ = menu.append(&item(c));
    }
    let _ = menu.append_items(&[
        &item(Capture::Text),
        &item(Capture::Record),
        &more,
        &PredefinedMenuItem::separator(),
        &CheckMenuItem::with_id("login", tr!("Launch at Login"), true, settings::launch_at_login(), None),
        &item(Capture::Settings),
        &update,
        &MenuItem::with_id("quit", tr!("Quit Jexo"), true, None),
    ]);
    menu
}

pub fn refresh_tray(cx: &mut App) {
    let update = cx.try_global::<update::Update>();
    let available = update.and_then(|u| u.available.as_ref()).map(|r| r.version.clone());
    let installing = update.is_some_and(|u| u.installing);
    let menu = tray_menu(settings::get(cx), available.as_deref(), installing);
    let Some(tray) = &cx.global::<Resident>().tray else { return };
    tray.set_menu(Some(Box::new(menu)));
    #[cfg(target_os = "macos")]
    if let Some(item) = tray.ns_status_item() {
        mac::set_tray_badge(&item, available.is_some());
    }
    #[cfg(not(target_os = "macos"))]
    let _ = tray.set_icon(Some(tray_jexo(available.is_some())));
}

pub fn open_file(cx: &mut App) {
    handle(Command::OpenFile, cx);
}

/// Captures an area into the editor in `editor` instead of opening a new one.
pub fn add_capture(editor: AnyWindowHandle, cx: &mut App) {
    #[cfg(target_os = "linux")]
    if !direct_screen() {
        return portal_shot(PortalShot::Area, Some(editor), cx);
    }
    if !mac::ensure_screen_access() {
        toast::show(tr!("Jexo needs Screen Recording permission"), cx);
        return;
    }
    start_overlay(overlay::Mode::Area, Instant::now(), Some(editor), cx);
}

/// Opens the image on the clipboard in a new editor.
pub fn open_clipboard(cx: &mut App) {
    let image = cx.read_from_clipboard().and_then(|item| {
        // gpui reports a copied file (Jexo's own copy carries one) as paths, without its image.
        item.entries().iter().find_map(|e| match e {
            ClipboardEntry::Image(img) => export::decode(img.bytes()),
            ClipboardEntry::ExternalPaths(paths) => {
                paths.paths().iter().find_map(|p| std::fs::read(p).ok().and_then(|b| export::decode(&b)))
            }
            _ => None,
        })
    });
    match image {
        Some((image, scale)) => editor::open(image, scale, None, None, cx),
        None => toast::show(tr!("No image on the clipboard"), cx),
    }
}

fn handle(command: Command, cx: &mut App) {
    match command {
        Command::Capture(capture, at) => {
            cx.set_global(NextThen(None));
            self::capture(capture, at, cx)
        }
        // Jexo holds the screen recording permission, so another app must not get captures silently.
        Command::Automation(capture, then) if settings::get(cx).automation => {
            cx.set_global(NextThen(then));
            self::capture(capture, Instant::now(), cx)
        }
        Command::Automation(capture, then) => toast::with_action(
            tr!("An app asked for {action}", action = capture.label().trim_end_matches('…')),
            tr!("Allow"),
            move |cx| {
                settings::update(cx, |s| s.automation = true);
                cx.set_global(NextThen(then));
                self::capture(capture, Instant::now(), cx);
            },
            cx,
        ),
        Command::Cancel => {
            overlay::escape(cx);
            scrolling::stop(cx);
        }
        Command::OpenFile => {
            let rx = cx.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: None,
            });
            cx.activate(true);
            cx.spawn(async move |cx| {
                if let Ok(Ok(Some(paths))) = rx.await
                    && let Some(path) = paths.into_iter().next()
                {
                    cx.update(|cx| handle(Command::Open(path), cx));
                }
            })
            .detach();
        }
        Command::Open(path) => match std::fs::read(&path).ok().and_then(|b| export::decode(&b)) {
            Some((image, scale)) => editor::open(image, scale, None, Some(path), cx),
            None => toast::show(tr!("Couldn't open that image"), cx),
        },
        Command::CloseAllPins => pin::close_all(cx),
        Command::ToggleLaunchAtLogin => set_launch_at_login(!settings::launch_at_login(), cx),
        Command::Menu(id) => pin::menu_event(&id, cx),
        Command::CheckForUpdates => match cx.default_global::<update::Update>().available.is_some() {
            true => update::install(cx),
            false => update::check(true, cx),
        },
        Command::Quit => {
            record::stop_quiet();
            cx.quit();
        }
        Command::Welcome => onboarding::open(cx),
    }
}

fn capture(capture: Capture, at: Instant, cx: &mut App) {
    match capture {
        Capture::Settings => return settings_window::open(cx),
        Capture::Record if record::is_recording() => {
            record::stop(cx);
            return;
        }
        Capture::Reopen => return editor::reopen_last(cx),
        Capture::Clipboard => return open_clipboard(cx),
        _ => {}
    }
    if !capture.available() {
        toast::show(tr!("{action} isn't available on Wayland", action = capture.label().trim_end_matches('…')), cx);
        return;
    }
    if !mac::ensure_screen_access() {
        toast::show(tr!("Jexo needs Screen Recording permission"), cx);
        return;
    }
    match capture {
        #[cfg(target_os = "linux")]
        Capture::Text if !direct_screen() => portal_shot(PortalShot::Text, None, cx),
        // The desktop's picker offers windows too.
        #[cfg(target_os = "linux")]
        Capture::Window if !direct_screen() => portal_shot(PortalShot::Area, None, cx),
        Capture::Area | Capture::Record | Capture::Text | Capture::Translate | Capture::Scrolling | Capture::ScrollingUp => {
            let mode = match capture {
                Capture::Record => overlay::Mode::Record,
                Capture::Text => overlay::Mode::Text,
                Capture::Translate => overlay::Mode::Translate,
                Capture::Scrolling => overlay::Mode::Scroll { up: false },
                Capture::ScrollingUp => overlay::Mode::Scroll { up: true },
                _ => return select_area(at, cx),
            };
            start_overlay(mode, at, None, cx);
        }
        Capture::Window => start_overlay(overlay::Mode::Window, at, None, cx),
        Capture::RepeatArea => match overlay::last_area(cx) {
            Some((display, area)) => work(cx, async move |cx| {
                if let Some(shot) = mac::capture_area(display, area).await {
                    cx.update(|cx| deliver_shot(shot, cx));
                }
            }),
            None => {
                toast::show(tr!("No area to repeat yet. Select one now"), cx);
                select_area(at, cx);
            }
        },
        Capture::Fullscreen => fullscreen(cx),
        Capture::Delayed | Capture::DelayedArea => {
            let seconds = settings::get(cx).delay_seconds.max(1);
            work(cx, async move |cx| {
                for n in (1..=seconds).rev() {
                    cx.update(|cx| toast::countdown(n, cx));
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                }
                cx.update(|cx| toast::hide(cx));
                // Lets the window server drop the countdown before the frame is taken.
                cx.background_executor().timer(Duration::from_millis(120)).await;
                match capture {
                    Capture::Delayed => cx.update(fullscreen),
                    _ => cx.update(|cx| select_area(Instant::now(), cx)),
                }
            });
        }
        Capture::ActiveWindow => {
            let (background, color) = window_style(cx);
            work(cx, async move |cx| {
                let shot = match window_capture::frontmost_window() {
                    Some(w) => window_capture::capture(w.id, background, color).await,
                    None => None,
                };
                cx.update(|cx| match shot {
                    Some(shot) => deliver_shot(shot, cx),
                    None => toast::show(tr!("No window to capture. Try Capture Screen instead"), cx),
                });
            });
        }
        Capture::Settings | Capture::Reopen | Capture::Clipboard => {}
    }
}

pub fn window_style(cx: &App) -> (settings::WindowBackground, u32) {
    let s = settings::get(cx);
    (s.window_background, s.window_background_color)
}

fn select_area(at: Instant, cx: &mut App) {
    #[cfg(target_os = "linux")]
    if !direct_screen() {
        return portal_shot(PortalShot::Area, None, cx);
    }
    if settings::get(cx).jexo_selects() {
        return start_overlay(overlay::Mode::Area, at, None, cx);
    }
    static SELECTING: AtomicBool = AtomicBool::new(false);
    if SELECTING.swap(true, Ordering::SeqCst) {
        return;
    }
    // screencapture takes about 70 ms longer to write a PNG. BMP is as fast, but it comes converted to sRGB.
    let path = std::env::temp_dir().join(format!("jexo-area-{}.tiff", std::process::id()));
    work(cx, async move |cx| {
        let shot = cx
            .background_executor()
            .spawn(async move {
                let _ = std::process::Command::new("/usr/sbin/screencapture").args(["-xi", "-t", "tiff"]).arg(&path).status();
                // No file means the selection was cancelled.
                let bytes = std::fs::read(&path).ok();
                let _ = std::fs::remove_file(&path);
                bytes.and_then(|b| export::decode(&b))
            })
            .await;
        SELECTING.store(false, Ordering::SeqCst);
        if let Some((image, scale)) = shot {
            cx.update(|cx| deliver(image, scale, Some(mac::display_under_cursor()), None, cx));
        }
    });
}

fn start_overlay(mode: overlay::Mode, at: Instant, add_to: Option<AnyWindowHandle>, cx: &mut App) {
    let displays: Vec<u32> = cx.displays().iter().map(|d| u64::from(d.id()) as u32).collect();
    let s = settings::get(cx);
    // Editing in the selection needs a still: the overlay stays up, so a live capture would include it.
    let inline = ((s.inline_edit && mode == overlay::Mode::Area) || matches!(mode, overlay::Mode::Translate | overlay::Mode::Record)) && add_to.is_none() && s.jexo_selects();
    let freeze = (s.freeze_screen || inline) && s.jexo_selects();
    work(cx, async move |cx| {

        let windows = match mode {
            overlay::Mode::Window | overlay::Mode::Area | overlay::Mode::Record => window_capture::list_windows(),
            _ => Vec::new(),
        };
        let screens: Vec<_> = if freeze {
            let shots = futures::future::join_all(displays.into_iter().map(mac::capture_display)).await;
            let shots: Vec<_> = shots.into_iter().flatten().map(|s| (s.display, Some(s))).collect();
            eprintln!("jexo: captured {} display(s) in {} ms", shots.len(), at.elapsed().as_millis());
            shots
        } else {
            displays.into_iter().map(|d| (d, None)).collect()
        };
        cx.update(|cx| overlay::start(screens, mode, windows, at, add_to, inline, cx));
    });

}

/// What a capture through the screenshot portal is for.
#[cfg(target_os = "linux")]
#[derive(Clone, Copy, PartialEq)]
enum PortalShot {
    Area,
    Screen,
    Text,
}

/// A capture where Jexo can't read the screen itself. The desktop's own screenshot UI picks
/// the area, then the image goes where Jexo's own capture would.
#[cfg(target_os = "linux")]
fn portal_shot(shot: PortalShot, add_to: Option<AnyWindowHandle>, cx: &mut App) {
    static TAKING: AtomicBool = AtomicBool::new(false);
    if TAKING.swap(true, Ordering::SeqCst) {
        return;
    }
    let displays: f32 = cx.displays().iter().map(|d| d.bounds().size.width.as_f32()).sum();
    work(cx, async move |cx| {
        let taken = linux::portal::screenshot(shot != PortalShot::Screen).await;
        let image = cx.background_executor().spawn(async move { taken.map(|b| b.and_then(|b| export::decode_bgra(&b))) }).await;
        TAKING.store(false, Ordering::SeqCst);
        cx.update(|cx| {
            let (w, h, bgra) = match image {
                Ok(Some((w, h, bgra, _))) => (w, h, bgra),
                Ok(None) => return,
                Err(err) => return toast::show(tr!("Couldn't take a screenshot: {err}", err = err), cx),
            };
            if shot == PortalShot::Text {
                return ocr::recognize_and_copy(bgra, w, h, cx);
            }
            // The portal's image carries no scale. A whole screen gives it away; an area takes the windows'.
            let scale = match shot {
                PortalShot::Screen if displays > 0. => w as f32 / displays,
                _ => cx.windows().iter().find_map(|w| w.update(cx, |_, window, _| window.scale_factor()).ok()).unwrap_or(1.),
            };
            let (image, scale) = (TiledImage::from_bgra(w, h, &bgra), scale.clamp(1., 4.));
            match add_to {
                Some(editor) => editor::add_capture(editor, image, scale, cx),
                None => deliver(image, scale, None, None, cx),
            }
        });
    });
}

fn fullscreen(cx: &mut App) {
    #[cfg(target_os = "linux")]
    if !direct_screen() {
        return portal_shot(PortalShot::Screen, None, cx);
    }
    let display = mac::display_under_cursor();
    let all = settings::get(cx).fullscreen_all_displays;
    let displays: Vec<u32> = match all {
        true => cx.displays().iter().map(|d| u64::from(d.id()) as u32).collect(),
        false => vec![display],
    };
    work(cx, async move |cx| {
        let shot = if let [one] = displays[..] {
            // X11 has one display for every monitor, so Jexo finds the one under the pointer itself.
            #[cfg(target_os = "linux")]
            let monitor = linux::monitor_under_cursor().filter(|_| !all);
            #[cfg(not(target_os = "linux"))]
            let monitor: Option<(f32, f32, f32, f32)> = None;
            match monitor {
                Some(area) => mac::capture_area(one, area).await,
                None => mac::capture_display(one).await,
            }
        } else {
            let shots = futures::future::join_all(displays.into_iter().map(mac::capture_display)).await;
            let Some(shots) = shots.into_iter().collect::<Option<Vec<_>>>() else {
                cx.update(|cx| toast::show(tr!("Couldn't capture every display"), cx));
                return;
            };
            let placed = shots.into_iter().map(|s| (mac::display_origin(s.display), s)).collect();
            cx.background_executor().spawn(async move { pixels::stitch(placed, display) }).await
        };
        if let Some(shot) = shot {
            cx.update(|cx| deliver_shot(shot, cx));
        }
    });
}

/// `gpui_kit::open_window`, with the theme following the window, which follows the system
/// unless Settings picks a side.
pub fn open_window<V: Render>(
    options: WindowOptions,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
) -> gpui_kit::Result<(AnyWindowHandle, Entity<V>)> {
    open_root(options, false, cx, build)
}

/// `open_window` for a window that draws its own shape. The theme fills every
/// root, which shows as a rectangle around a rounded toast or the live screen.
pub fn open_clear_window<V: Render>(
    options: WindowOptions,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
) -> gpui_kit::Result<(AnyWindowHandle, Entity<V>)> {
    open_root(options, true, cx, build)
}

/// GPUI draws a window once while opening it, so a clear root must be clear before that.
fn open_root<V: Render>(
    #[cfg_attr(not(target_os = "linux"), allow(unused_mut))] mut options: WindowOptions,
    clear: bool,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
) -> gpui_kit::Result<(AnyWindowHandle, Entity<V>)> {
    // Jexo draws its own title bars, and the desktop finds the app's name and icon by the id.
    #[cfg(target_os = "linux")]
    {
        options.app_id.get_or_insert_with(|| linux::APP_ID.to_string());
        if options.kind == WindowKind::Normal {
            options.window_decorations.get_or_insert(WindowDecorations::Client);
        }
    }
    // The system may have switched while no window was open to notice.
    sync_theme(cx.window_appearance(), cx);
    let mut built = None;
    let handle = cx.open_window(options, |window, cx| {
        window
            .observe_window_appearance(|window, cx| {
                sync_theme(window.appearance(), cx);
                // GPUI sets the system's blur after telling Jexo.
                #[cfg(windows)]
                window.on_next_frame(|window, _| mac::theme_window(window));
            })
            .detach();
        #[cfg(windows)]
        mac::theme_window(window);
        let view = build(window, cx);
        built = Some(view.clone());
        cx.new(|cx| {
            let mut root = gpui_kit::base::Root::new(view, window, cx);
            if clear {
                root.style().refine(&StyleRefinement::default().bg(transparent_black()));
            }
            root
        })
    })?;
    Ok((handle.into(), built.expect("open_window ran its build closure")))
}

fn sync_theme(appearance: WindowAppearance, cx: &mut App) {
    #[cfg(not(target_os = "macos"))]
    let appearance = mac::appearance(appearance);
    let dark = matches!(appearance, WindowAppearance::Dark | WindowAppearance::VibrantDark);
    if Theme::global(cx).mode.is_dark() != dark {
        Theme::change(appearance, None, cx);
    }
}

pub fn apply_appearance(cx: &mut App) {
    mac::set_appearance(match settings::get(cx).appearance {
        settings::Appearance::System => None,
        settings::Appearance::Light => Some(false),
        settings::Appearance::Dark => Some(true),
    });
    sync_theme(cx.window_appearance(), cx);
    #[cfg(windows)]
    mac::set_menu_theme(Theme::global(cx).mode.is_dark());
    #[cfg(windows)]
    for window in cx.windows() {
        let _ = window.update(cx, |_, window, _| mac::theme_window(window));
    }
}

/// Shows the language from the settings everywhere at once. Open windows retranslate as they redraw.
pub fn apply_language(cx: &mut App) {
    i18n::apply(cx);
    settings_window::refresh_system_shortcuts(cx);
    editor::apply_language(cx);
    refresh_tray(cx);
    cx.refresh_windows();
}

pub fn deliver_shot(shot: mac::Shot, cx: &mut App) {
    let image = TiledImage::from_bgra(shot.width, shot.height, &shot.bgra);
    let (scale, display) = (shot.scale, (shot.display != 0).then_some(shot.display));
    drop(shot.bgra);
    deliver(image, scale, display, None, cx);
}

/// `--then` for the automated capture in progress. Any other capture clears it, so one
/// that was cancelled can't leak into the next.
#[derive(Default)]
struct NextThen(Option<single::Then>);

impl Global for NextThen {}

/// Where every capture ends: the after-capture settings, or `--then`, decide copy, save, and
/// what opens. Encoding runs off the main thread; the editor opens at once, the thumbnail once
/// the file exists. `note` is a toast about the capture itself, shown in place of "Saved".
pub fn deliver(image: TiledImage, scale: f32, display: Option<u32>, note: Option<&'static str>, cx: &mut App) {
    let s = settings::get(cx).clone();
    let mut then = cx.default_global::<NextThen>().0.take().unwrap_or_else(|| {
        let thumbnail = s.after_show && s.area_preview == settings::Preview::Thumbnail;
        single::Then { edit: s.after_show && !thumbnail, thumbnail, copy: s.after_copy, save: s.after_save }
    });
    // Wayland lets no window float where Jexo puts it, so the editor takes the thumbnail's place.
    if then.thumbnail && !direct_screen() {
        (then.thumbnail, then.edit) = (false, true);
    }
    let thumbnail = then.thumbnail;
    if then.edit {
        editor::open(image.clone(), scale, display, None, cx);
    }
    if let Some(note) = note {
        toast::show(note, cx);
    }
    if !(then.copy || then.save) {
        if thumbnail {
            preview::open(image, scale, display, None, cx);
        }
        return;
    }
    let save_to = then.save.then(|| s.save_path());
    let (format, copy, edit, name) = (s.save_format, then.copy, then.edit, s.file_name.clone());
    work(cx, async move |cx| {
        let shot = image.clone();
        let (png, temp, saved) = cx
            .background_executor()
            .spawn(async move {
                let png = copy.then(|| export::encode_bgra(shot.width, shot.height, shot.read(shot.full()), scale));
                let temp = png.as_ref().and_then(|png| editor::write_temp(png, &name));
                let saved = save_to.map(|path| export::save_capture(&shot, scale, path, format)).transpose();
                (png, temp, saved)
            })
            .await;
        cx.update(|cx| {
            if let Some(png) = png {
                mac::copy_png(&png, temp.as_deref());
            }
            let saved = saved.unwrap_or_else(|err| {
                toast::show(tr!("Couldn't save: {err}", err = err), cx);
                None
            });
            if thumbnail {
                preview::open(image, scale, display, saved, cx);
            } else if let Some(path) = saved.filter(|_| !edit && note.is_none()) {
                toast::saved(path, cx);
            }
        });
    });
}

/// The update item's mark, matching the dot on the menu bar icon.
fn red_dot() -> tray_icon::menu::Icon {
    let n = 32;
    let mut pixmap = tiny_skia::Pixmap::new(n, n).expect("dot pixmap");
    let mut paint = tiny_skia::Paint::default();
    paint.set_color_rgba8(255, 59, 48, 255);
    paint.anti_alias = true;
    if let Some(dot) = tiny_skia::PathBuilder::from_circle(16., 16., 7.) {
        pixmap.fill_path(&dot, &paint, tiny_skia::FillRule::Winding, tiny_skia::Transform::identity(), None);
    }
    tray_icon::menu::Icon::from_rgba(pixmap.take_demultiplied(), n, n).expect("dot icon")
}

/// The app icon reduced to a template, drawn at 2× for the 18 pt menu bar slot: a selection with
/// handles around a peak and the sun. `badge` marks an available update; macOS adds it as a
/// subview, since a template takes no color.
#[cfg(target_os = "macos")]
fn tray_glyph(badge: bool) -> tray_icon::Icon {
    use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform};
    let n = 36;
    let mut pixmap = Pixmap::new(n, n).expect("icon pixmap");
    let mut paint = Paint::default();
    // macOS tints the template itself; Windows and Linux show the pixels as drawn, and
    // GNOME's top bar, like most Linux panels, is dark.
    #[cfg(windows)]
    let ink = if mac::light_taskbar() { 0 } else { 255 };
    #[cfg(target_os = "linux")]
    let ink = 255;
    #[cfg(target_os = "macos")]
    let ink = 0;
    paint.set_color_rgba8(ink, ink, ink, 255);
    paint.anti_alias = true;
    // Drawn in a unit box, y up.
    let unit = Transform::from_row(n as f32, 0., 0., -(n as f32), 0., n as f32);
    let frame = PathBuilder::from_rect(Rect::from_ltrb(0.1, 0.16, 0.9, 0.84).expect("frame"));
    pixmap.stroke_path(&frame, &paint, &Stroke { width: 0.085, ..Stroke::default() }, unit, None);
    let mut pb = PathBuilder::new();
    for (x, y) in [(0.1, 0.16), (0.9, 0.16), (0.1, 0.84), (0.9, 0.84)] {
        pb.push_circle(x, y, 0.09);
    }
    pb.push_circle(0.67, 0.67, 0.07);
    pb.move_to(0.22, 0.27);
    for (x, y) in [(0.44, 0.58), (0.56, 0.43), (0.64, 0.51), (0.8, 0.27)] {
        pb.line_to(x, y);
    }
    pb.close();
    pixmap.fill_path(&pb.finish().expect("icon path"), &paint, FillRule::Winding, unit, None);
    if badge {
        paint.set_color_rgba8(255, 59, 48, 255);
        let dot = PathBuilder::from_circle(0.86, 0.82, 0.13).expect("badge");
        pixmap.fill_path(&dot, &paint, FillRule::Winding, unit, None);
    }
    tray_icon::Icon::from_rgba(pixmap.take_demultiplied(), n, n).expect("icon rgba")
}

/// Jexo's app icon as a color tray icon, so Windows and Linux show the real mark. `badge` paints
/// the update dot macOS adds as a subview.
#[cfg(not(target_os = "macos"))]
fn tray_jexo(badge: bool) -> tray_icon::Icon {
    use tiny_skia::{FillRule, FilterQuality, Paint, PathBuilder, Pixmap, PixmapPaint, Transform};
    let src = Pixmap::decode_png(include_bytes!("icon.png")).expect("tray icon png");
    let n = 32u32;
    let mut small = Pixmap::new(n, n).expect("tray pixmap");
    let (sx, sy) = (n as f32 / src.width() as f32, n as f32 / src.height() as f32);
    let paint = PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() };
    small.draw_pixmap(0, 0, src.as_ref(), &paint, Transform::from_scale(sx, sy), None);
    if badge {
        let mut paint = Paint::default();
        paint.set_color_rgba8(255, 59, 48, 255);
        paint.anti_alias = true;
        if let Some(dot) = PathBuilder::from_circle(n as f32 * 0.80, n as f32 * 0.20, n as f32 * 0.18) {
            small.fill_path(&dot, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }
    tray_icon::Icon::from_rgba(small.take_demultiplied(), n, n).expect("icon rgba")
}
