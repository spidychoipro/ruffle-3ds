use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::pointer_input::{Event as PointerEvent, Mode, Pointer, Sample};
use crate::renderer::{self, FramebufferRenderer};
use ctru::console::Console;
use ctru::os::MemRegion;
use ctru::prelude::*;
use ruffle_core::backend::locale::DeterministicLocaleBackend;
use ruffle_core::backend::log::LogBackend;
use ruffle_core::events::{GamepadButton, KeyCode, MouseButton, PlayerEvent};
use ruffle_core::tag_utils::SwfMovieData;
use ruffle_core::{FloatDuration, LoadBehavior, PlayerBuilder, TickMode};
use ruffle_render::backend::ViewportDimensions;

const SWF_DIR: &str = "/3ds/ruffle";
// Folders outside the launcher root where SWFs are commonly placed. The
// launcher root itself is scanned recursively, so `/3ds/ruffle/swf` and
// `/3ds/ruffle/flash` are already covered.
const EXTRA_SWF_DIRS: &[&str] = &["/3ds/flash", "/flash", "/3ds/swf", "/swf"];
const MAX_SWF_SCAN_DEPTH: usize = 4;
const MAX_SWF_ENTRIES: usize = 256;
const LOG_FILE: &str = "/3ds/ruffle/run.log";
const AUTO_FILE: &str = "/3ds/ruffle/auto";
const DEV_FLAG: &str = "/3ds/ruffle/dev";
const DIAG_FLAG: &str = "/3ds/ruffle/diag";
const PAGE_SIZE: usize = 7;
// Max movie frames executed in one host loop while catching up to the
// absolute schedule. This bounds input latency without ever discarding
// owed frames inside the cap: a slow host still advances the timeline by
// up to this many frames per loop, so scenes always reach later frames
// instead of nested clips repeating while the main timeline crawls.
// 4, not 12: the first loop (preload + first tessellation + sound
// registration) took 1.35s in the 고향만두 Azahar log, and a 12-frame
// catch-up burst then jumped frame 2 -> 13 in one loop and 13 -> 18
// in the next. Bursting a second of movie time into ~50ms of real
// time desyncs timeline/event audio (sounds start and are stopped
// or enveloped before the mixer thread ever mixes them: BGM silent)
// and skips the intro the user is watching. 4 frames still covers a
// 333ms host loop at 12fps; slower hosts run in slow motion but
// always progress, and excess debt is dropped below instead of
// being repaid as repeated bursts.
const MAX_CATCHUP_FRAMES: u32 = 4;
const VIEW_W: f64 = 400.0;
const VIEW_H: f64 = 240.0;

/// One gamepad button can be driven by several physical keys. State is tracked
/// per gamepad button so releasing one key does not release a button that is
/// still held by another key (for example D-Pad up + CirclePad up).
const BUTTON_KEYS: &[(GamepadButton, &[KeyPad])] = &[
    (GamepadButton::South, &[KeyPad::A]),
    (GamepadButton::East, &[KeyPad::B]),
    (GamepadButton::North, &[KeyPad::X]),
    (GamepadButton::West, &[KeyPad::Y]),
    (GamepadButton::LeftTrigger, &[KeyPad::L]),
    (GamepadButton::RightTrigger, &[KeyPad::R]),
    (GamepadButton::Select, &[KeyPad::SELECT]),
    (GamepadButton::Start, &[KeyPad::START]),
    (GamepadButton::DPadUp, &[KeyPad::DPAD_UP, KeyPad::CPAD_UP]),
    (
        GamepadButton::DPadDown,
        &[KeyPad::DPAD_DOWN, KeyPad::CPAD_DOWN],
    ),
    (
        GamepadButton::DPadLeft,
        &[KeyPad::DPAD_LEFT, KeyPad::CPAD_LEFT],
    ),
    (
        GamepadButton::DPadRight,
        &[KeyPad::DPAD_RIGHT, KeyPad::CPAD_RIGHT],
    ),
];

fn menu_combo(keys: KeyPad) -> bool {
    keys.contains(KeyPad::SELECT) && keys.contains(KeyPad::START)
}

fn pointer_click(keys: KeyPad) -> bool {
    keys.intersects(KeyPad::A | KeyPad::R)
}

type Cursor = Arc<Mutex<Option<(f32, f32)>>>;

struct InputState {
    buttons_down: [bool; BUTTON_KEYS.len()],
    blocked_keys: KeyPad,
    pointer: Pointer,
    click_watch: u8,
    last_click: bool,
}

impl InputState {
    fn new() -> Self {
        Self {
            buttons_down: [false; BUTTON_KEYS.len()],
            blocked_keys: KeyPad::empty(),
            pointer: Pointer::default(),
            click_watch: 0,
            last_click: false,
        }
    }
}

#[macro_export]
macro_rules! rlog {
    () => {{
        $crate::app::log_to_file("");
    }};
    ($($arg:tt)*) => {{
        let line = format!($($arg)*);
        $crate::app::log_to_file(&line);
    }};
}

/// Print to selected console and also mirror to file.
macro_rules! uilog {
    () => {{
        std::println!();
        $crate::app::log_to_file("");
    }};
    ($($arg:tt)*) => {{
        let line = format!($($arg)*);
        std::println!("{line}");
        $crate::app::log_to_file(&line);
    }};
}

struct FileLogBackend;

impl LogBackend for FileLogBackend {
    fn avm_trace(&self, message: &str) {
        rlog!("[avm] {message}");
    }

    fn avm_warning(&self, message: &str) {
        rlog!("[avm warn] {message}");
    }
}

pub fn run() {
    init_log_file();
    install_panic_hook();
    unsafe {
        // Enable New 3DS 804MHz mode when available (no-op on Old 3DS / emulator).
        let _ = ctru_sys::osSetSpeedupEnable(true);
    }
    let apt = Apt::new().expect("failed to initialize APT");
    let mut hid = Hid::new().expect("failed to initialize HID");
    let gfx = Gfx::new().expect("failed to initialize GFX");

    let mut app = App {
        apt: &apt,
        hid: &mut hid,
        gfx: &gfx,
        top_console: None,
        bottom_console: None,
        current_dir: PathBuf::from(SWF_DIR),
        entries: Vec::new(),
        cursor: 0,
        dev_mode: Path::new(DEV_FLAG).exists(),
        show_perf: false,
        fatal: None,
    };

    let _ = fs::create_dir_all(SWF_DIR);
    app.log_boot_info();

    // Diagnostic pattern: required before claiming SWF render success.
    // In normal user mode we go straight to file select; use sdmc:/3ds/ruffle/diag
    // or dev mode to show the pattern.
    if Path::new(DIAG_FLAG).exists() {
        if let Some(info) = renderer::draw_diagnostic_pattern() {
            rlog!("diagnostic pattern drawn: {info}");
            app.wait_for_diagnostic_ack();
        } else {
            rlog!("diagnostic pattern failed: no top framebuffer");
        }
    }

    app.enter_launcher_mode();
    app.refresh_entries();
    app.draw_launcher();

    // Auto-launch disabled: it caused accidental launches and made debugging confusing.
    if Path::new(AUTO_FILE).exists() {
        rlog!("auto file present but ignored (auto-launch disabled)");
    }

    // Ignore buttons held at boot/return so we never auto-select a file.
    let mut blocked_launcher: KeyPad = {
        app.hid.scan_input();
        app.hid.keys_held()
    };

    // Key repeat for list navigation: hold a direction to keep scrolling,
    // like the Homebrew Launcher. (key, frames held)
    let mut repeat: Option<(KeyPad, u32)> = None;

    while app.apt.main_loop() {
        if let Some(msg) = app.fatal.take() {
            app.show_fatal(&msg);
            app.enter_launcher_mode();
            app.draw_launcher();
            blocked_launcher = {
                app.hid.scan_input();
                app.hid.keys_held()
            };
            continue;
        }

        app.gfx.wait_for_vblank();
        app.hid.scan_input();
        let held = app.hid.keys_held();
        blocked_launcher &= held;
        let mut input = app.hid.keys_down() & !blocked_launcher;

        const REPEAT_KEYS: KeyPad = KeyPad::DPAD_UP
            .union(KeyPad::DPAD_DOWN)
            .union(KeyPad::DPAD_LEFT)
            .union(KeyPad::DPAD_RIGHT)
            .union(KeyPad::L)
            .union(KeyPad::R);
        let repeatable = held & REPEAT_KEYS & !blocked_launcher;
        match repeat {
            Some((key, frames)) if repeatable.contains(key) => {
                let frames = frames + 1;
                // ~0.3s initial delay, then repeat every ~4 frames.
                if frames >= 18 && (frames - 18) % 4 == 0 {
                    input |= key;
                }
                repeat = Some((key, frames));
            }
            _ => {
                repeat = [
                    KeyPad::DPAD_UP,
                    KeyPad::DPAD_DOWN,
                    KeyPad::DPAD_LEFT,
                    KeyPad::DPAD_RIGHT,
                    KeyPad::L,
                    KeyPad::R,
                ]
                .into_iter()
                .find(|key| repeatable.contains(*key))
                .map(|key| (key, 0));
            }
        }

        if input.contains(KeyPad::START) {
            break;
        } else if input.contains(KeyPad::DPAD_UP) {
            app.move_cursor(-1);
            app.draw_launcher();
        } else if input.contains(KeyPad::DPAD_DOWN) {
            app.move_cursor(1);
            app.draw_launcher();
        } else if input.contains(KeyPad::DPAD_LEFT) {
            app.move_cursor(-(PAGE_SIZE as isize));
            app.draw_launcher();
        } else if input.contains(KeyPad::DPAD_RIGHT) {
            app.move_cursor(PAGE_SIZE as isize);
            app.draw_launcher();
        } else if input.contains(KeyPad::L) {
            app.change_page(-1);
            app.draw_launcher();
        } else if input.contains(KeyPad::R) {
            app.change_page(1);
            app.draw_launcher();
        } else if input.contains(KeyPad::B) {
            app.go_up();
            app.draw_launcher();
        } else if input.contains(KeyPad::X) {
            app.refresh_entries();
            app.draw_launcher();
        } else if input.contains(KeyPad::Y) {
            app.dev_mode = !app.dev_mode || Path::new(DEV_FLAG).exists();
            app.show_perf = app.dev_mode && !app.show_perf;
            app.draw_launcher();
        } else if input.contains(KeyPad::A) {
            if let Some(entry) = app.selected_entry().cloned() {
                match entry.kind {
                    EntryKind::Dir => {
                        app.current_dir = entry.path;
                        app.cursor = 0;
                        app.refresh_entries();
                        app.draw_launcher();
                    }
                    EntryKind::Swf => {
                        let path = entry.path.clone();
                        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            app.run_swf(&path);
                        }));
                        if let Err(payload) = result {
                            let msg = if let Some(s) = payload.downcast_ref::<&str>() {
                                (*s).to_owned()
                            } else if let Some(s) = payload.downcast_ref::<String>() {
                                s.clone()
                            } else {
                                "panic while running SWF".to_owned()
                            };
                            rlog!("SWF panic: {msg}");
                            app.fatal = Some(format!("SWF crashed: {msg}"));
                        }
                        if let Some(msg) = app.fatal.take() {
                            app.show_fatal(&msg);
                        }
                        // Re-seed held keys after returning to launcher.
                        app.hid.scan_input();
                        blocked_launcher = app.hid.keys_held();
                        app.enter_launcher_mode();
                        app.draw_launcher();
                    }
                }
            }
        }
    }
}

struct App<'a> {
    apt: &'a Apt,
    hid: &'a mut Hid,
    gfx: &'a Gfx,
    top_console: Option<Console<'a>>,
    bottom_console: Option<Console<'a>>,
    current_dir: PathBuf,
    entries: Vec<FileEntry>,
    cursor: usize,
    dev_mode: bool,
    show_perf: bool,
    fatal: Option<String>,
}

#[derive(Clone)]
struct FileEntry {
    path: PathBuf,
    name: String,
    kind: EntryKind,
    /// Precomputed at refresh time so scrolling never touches the SD card.
    size: u64,
    sort_key: String,
    /// Cached SWF header summary, filled lazily on first selection.
    info: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EntryKind {
    Dir,
    Swf,
}

impl<'a> App<'a> {
    fn log_boot_info(&self) {
        rlog!("boot: ruffle_3ds starting");
        rlog!(
            "boot: dev_mode={} diag_flag={} auto_present={}",
            self.dev_mode,
            Path::new(DIAG_FLAG).exists(),
            Path::new(AUTO_FILE).exists()
        );
    }

    fn wait_for_diagnostic_ack(&mut self) {
        // Simple bottom screen prompt; top already has diagnostic pattern.
        unsafe {
            ctru_sys::gfxSetScreenFormat(ctru_sys::GFX_BOTTOM, ctru_sys::GSP_BGR8_OES);
            ctru_sys::gfxSetDoubleBuffering(ctru_sys::GFX_BOTTOM, false);
            ctru_sys::gfxScreenSwapBuffers(ctru_sys::GFX_BOTTOM, false);
        }
        if let Some(bottom) = renderer::bottom_framebuffer() {
            unsafe {
                let buf = bottom.as_mut_slice();
                let mut fb = crate::ui_text::FbTarget {
                    buf,
                    width: bottom.width,
                    height: bottom.height,
                    stride: bottom.stride_bytes,
                    bpp: bottom.bpp,
                    format: bottom.format,
                };
                fb.clear(12, 16, 24);
                crate::ui_text::draw_text(
                    &mut fb,
                    8.0,
                    8.0,
                    14.0,
                    "Framebuffer diagnostic",
                    (235, 235, 235),
                );
                crate::ui_text::draw_text(
                    &mut fb,
                    8.0,
                    34.0,
                    11.0,
                    "TL red, TR green, BL blue, BR white",
                    (190, 190, 190),
                );
                crate::ui_text::draw_text(
                    &mut fb,
                    8.0,
                    50.0,
                    11.0,
                    "Corners + asymmetric arrow",
                    (190, 190, 190),
                );
                crate::ui_text::draw_text(
                    &mut fb,
                    8.0,
                    74.0,
                    12.0,
                    "A: continue to launcher",
                    (180, 240, 180),
                );
                crate::ui_text::draw_text(&mut fb, 8.0, 90.0, 12.0, "START: exit", (240, 180, 180));
                let _ = ctru_sys::GSPGPU_FlushDataCache(buf.as_ptr() as *mut _, buf.len() as u32);
                ctru_sys::gfxScreenSwapBuffers(ctru_sys::GFX_BOTTOM, false);
            }
        }
        loop {
            if !self.apt.main_loop() {
                return;
            }
            self.gfx.wait_for_vblank();
            self.hid.scan_input();
            let keys = self.hid.keys_down();
            if keys.contains(KeyPad::A) {
                return;
            }
            if keys.contains(KeyPad::START) {
                std::process::exit(0);
            }
        }
    }

    fn ensure_top_console(&mut self) {
        // Legacy console mode only used for fatal/simple text if needed.
        if self.top_console.is_none() {
            renderer::configure_top_for_console();
            self.top_console = Some(Console::new(self.gfx.top_screen.borrow_mut()));
        }
    }

    fn ensure_bottom_console(&mut self) {
        if self.bottom_console.is_none() {
            self.bottom_console = Some(Console::new(self.gfx.bottom_screen.borrow_mut()));
        }
    }

    fn enter_launcher_mode(&mut self) {
        // Launcher uses font-backed software rendering for Unicode filenames.
        self.top_console = None;
        self.bottom_console = None;
    }

    fn enter_game_mode(&mut self) {
        // Drop consoles so they cannot reset top framebuffer format mid-game.
        self.top_console = None;
        self.bottom_console = None;
        let fb = renderer::configure_top_for_software();
        if let Some(fb) = fb {
            rlog!(
                "game mode fb: {}x{} bpp={} stride={} fmt={:?}",
                fb.width,
                fb.height,
                fb.bpp,
                fb.stride_bytes,
                fb.format
            );
        } else {
            rlog!("game mode: failed to acquire top framebuffer");
        }
        unsafe {
            ctru_sys::gfxSetScreenFormat(ctru_sys::GFX_BOTTOM, ctru_sys::GSP_BGR8_OES);
            ctru_sys::gfxSetDoubleBuffering(ctru_sys::GFX_BOTTOM, false);
            ctru_sys::gfxScreenSwapBuffers(ctru_sys::GFX_BOTTOM, false);
        }
    }

    fn refresh_entries(&mut self) {
        self.entries.clear();
        let root = Path::new(SWF_DIR);
        if self.current_dir == root {
            // Top-level launcher shows SWFs from the root, `swf`, `flash`, and
            // any other subfolder directly, plus browsable directories.
            match fs::read_dir(root) {
                Ok(entries) => {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.is_dir() {
                            let name = path
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_string();
                            let sort_key = name.to_lowercase();
                            self.entries.push(FileEntry {
                                path,
                                name,
                                kind: EntryKind::Dir,
                                size: 0,
                                sort_key,
                                info: None,
                            });
                        }
                    }
                }
                Err(error) => {
                    self.fatal = Some(format!("Cannot read {}: {error}", root.display()));
                    rlog!("{}", self.fatal.as_ref().unwrap());
                }
            }
            let mut seen = HashSet::new();
            collect_swfs(root, root, 0, &mut seen, &mut self.entries);
            for extra in EXTRA_SWF_DIRS {
                let extra_root = Path::new(extra);
                if extra_root.is_dir() {
                    collect_swfs(extra_root, extra_root, 0, &mut seen, &mut self.entries);
                }
            }
        } else {
            match fs::read_dir(&self.current_dir) {
                Ok(entries) => {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        let Ok(meta) = entry.metadata() else { continue };
                        if meta.is_dir() {
                            let name = path
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_string();
                            let sort_key = name.to_lowercase();
                            self.entries.push(FileEntry {
                                path,
                                name,
                                kind: EntryKind::Dir,
                                size: 0,
                                sort_key,
                                info: None,
                            });
                        } else if path
                            .extension()
                            .and_then(|e| e.to_str())
                            .is_some_and(|e| e.eq_ignore_ascii_case("swf"))
                        {
                            let name = path
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_string();
                            let sort_key = name.to_lowercase();
                            self.entries.push(FileEntry {
                                path,
                                name,
                                kind: EntryKind::Swf,
                                size: meta.len(),
                                sort_key,
                                info: None,
                            });
                        }
                    }
                }
                Err(error) => {
                    self.fatal = Some(format!(
                        "Cannot read {}: {error}",
                        self.current_dir.display()
                    ));
                    rlog!("{}", self.fatal.as_ref().unwrap());
                }
            }
        }
        self.entries.sort_by(|a, b| match (a.kind, b.kind) {
            (EntryKind::Dir, EntryKind::Swf) => std::cmp::Ordering::Less,
            (EntryKind::Swf, EntryKind::Dir) => std::cmp::Ordering::Greater,
            _ => a.sort_key.cmp(&b.sort_key),
        });
        self.cursor = self.cursor.min(self.entries.len().saturating_sub(1));
        rlog!(
            "launcher: {} entries in {}",
            self.entries.len(),
            self.current_dir.display()
        );
    }

    fn page_count(&self) -> usize {
        self.entries.len().div_ceil(PAGE_SIZE).max(1)
    }

    fn move_cursor(&mut self, delta: isize) {
        if self.entries.is_empty() {
            return;
        }
        let next = self.cursor as isize + delta;
        self.cursor = next.clamp(0, self.entries.len() as isize - 1) as usize;
    }

    fn change_page(&mut self, delta: isize) {
        if self.entries.is_empty() {
            return;
        }
        let page = self.cursor / PAGE_SIZE;
        let next = (page as isize + delta).clamp(0, self.page_count() as isize - 1) as usize;
        self.cursor = (next * PAGE_SIZE).min(self.entries.len() - 1);
    }

    fn selected_entry(&self) -> Option<&FileEntry> {
        self.entries.get(self.cursor)
    }

    fn go_up(&mut self) {
        let root = Path::new(SWF_DIR);
        if self.current_dir == root {
            return;
        }
        if let Some(parent) = self.current_dir.parent() {
            if parent.starts_with(root) {
                self.current_dir = parent.to_path_buf();
                self.cursor = 0;
                self.refresh_entries();
            }
        }
    }

    fn draw_launcher(&mut self) {
        // Launcher UI rendered directly to 400x240 top / 320x240 bottom framebuffers.
        // No intermediate scaling, integer pixel layout, font-backed Unicode text.
        self.top_console = None;
        self.bottom_console = None;
        let top = renderer::configure_top_for_software();
        unsafe {
            ctru_sys::gfxSetScreenFormat(ctru_sys::GFX_BOTTOM, ctru_sys::GSP_BGR8_OES);
            ctru_sys::gfxSetDoubleBuffering(ctru_sys::GFX_BOTTOM, false);
            ctru_sys::gfxScreenSwapBuffers(ctru_sys::GFX_BOTTOM, false);
        }
        let page = self.cursor / PAGE_SIZE;
        let page_start = page * PAGE_SIZE;

        // Fill the header-info cache for the selected SWF once; afterwards
        // scrolling back to it costs no SD I/O at all.
        let uncached_path = self.entries.get(self.cursor).and_then(|entry| {
            (entry.kind == EntryKind::Swf && entry.info.is_none()).then(|| entry.path.clone())
        });
        if let Some(path) = uncached_path {
            let info = self.describe_swf(&path);
            if let Some(entry) = self.entries.get_mut(self.cursor) {
                entry.info = Some(info);
            }
        }

        if let Some(top) = top {
            unsafe {
                let buf = top.as_mut_slice();
                let mut fb = crate::ui_text::FbTarget {
                    buf,
                    width: top.width,
                    height: top.height,
                    stride: top.stride_bytes,
                    bpp: top.bpp,
                    format: top.format,
                };
                fb.clear(18, 24, 38);
                crate::ui_text::draw_text(&mut fb, 12.0, 10.0, 20.0, "Ruffle 3DS", (245, 245, 245));
                crate::ui_text::draw_text(
                    &mut fb,
                    12.0,
                    36.0,
                    13.0,
                    "Unofficial experimental port",
                    (170, 180, 190),
                );
                fb.fill_rect(12, 58, 376, 1, 60, 80, 100);

                if let Some(entry) = self.selected_entry() {
                    crate::ui_text::draw_text(
                        &mut fb,
                        12.0,
                        68.0,
                        14.0,
                        &format!("Selected  {}/{}", self.cursor + 1, self.entries.len()),
                        (150, 190, 220),
                    );
                    crate::ui_text::draw_text_ellipsis(
                        &mut fb,
                        12.0,
                        88.0,
                        16.0,
                        &entry.name,
                        (240, 240, 240),
                        376.0,
                    );
                    crate::ui_text::draw_text_ellipsis(
                        &mut fb,
                        12.0,
                        112.0,
                        13.0,
                        &format!("Path: {}", entry.path.display()),
                        (170, 170, 170),
                        376.0,
                    );
                    match entry.kind {
                        EntryKind::Dir => {
                            crate::ui_text::draw_text(
                                &mut fb,
                                12.0,
                                136.0,
                                14.0,
                                "Type: directory",
                                (200, 200, 200),
                            );
                            crate::ui_text::draw_text(
                                &mut fb,
                                12.0,
                                160.0,
                                13.0,
                                "Press A to open",
                                (170, 220, 170),
                            );
                        }
                        EntryKind::Swf => {
                            let size = entry.size;
                            crate::ui_text::draw_text(
                                &mut fb,
                                12.0,
                                136.0,
                                14.0,
                                &format!("SWF  {} bytes", size),
                                (200, 200, 200),
                            );
                            let info = entry.info.as_deref().unwrap_or("");
                            crate::ui_text::draw_text_ellipsis(
                                &mut fb,
                                12.0,
                                160.0,
                                13.0,
                                info,
                                (170, 220, 170),
                                376.0,
                            );
                            crate::ui_text::draw_text(
                                &mut fb,
                                12.0,
                                184.0,
                                13.0,
                                "Press A to run",
                                (170, 220, 170),
                            );
                        }
                    }
                } else {
                    crate::ui_text::draw_text(
                        &mut fb,
                        12.0,
                        80.0,
                        16.0,
                        "No .swf files found",
                        (240, 200, 120),
                    );
                    crate::ui_text::draw_text_ellipsis(
                        &mut fb,
                        12.0,
                        106.0,
                        13.0,
                        &format!("Copy SWF files to sdmc:{SWF_DIR}/swf or sdmc:/flash"),
                        (190, 190, 190),
                        376.0,
                    );
                    crate::ui_text::draw_text(
                        &mut fb,
                        12.0,
                        128.0,
                        13.0,
                        "Press X to refresh",
                        (190, 190, 190),
                    );
                }

                if self.dev_mode {
                    crate::ui_text::draw_text_ellipsis(
                        &mut fb,
                        12.0,
                        220.0,
                        12.0,
                        &format!("Dev: perf={} mem={}", self.show_perf, memory_status()),
                        (150, 150, 150),
                        376.0,
                    );
                }
                let _ = ctru_sys::GSPGPU_FlushDataCache(buf.as_ptr() as *mut _, buf.len() as u32);
                ctru_sys::gfxScreenSwapBuffers(ctru_sys::GFX_TOP, false);
            }
        }

        if let Some(bottom) = renderer::bottom_framebuffer() {
            unsafe {
                let buf = bottom.as_mut_slice();
                let mut fb = crate::ui_text::FbTarget {
                    buf,
                    width: bottom.width,
                    height: bottom.height,
                    stride: bottom.stride_bytes,
                    bpp: bottom.bpp,
                    format: bottom.format,
                };
                fb.clear(12, 16, 24);
                crate::ui_text::draw_text(&mut fb, 8.0, 6.0, 16.0, "SWF files", (235, 235, 235));
                crate::ui_text::draw_text_ellipsis(
                    &mut fb,
                    8.0,
                    28.0,
                    12.0,
                    &format!(
                        "{}  {}/{}  page {}/{}",
                        self.current_dir.display(),
                        if self.entries.is_empty() {
                            0
                        } else {
                            self.cursor + 1
                        },
                        self.entries.len(),
                        page + 1,
                        self.page_count()
                    ),
                    (160, 170, 180),
                    304.0,
                );

                let list_y = 48usize;
                let row_h = 22usize;
                for i in 0..PAGE_SIZE {
                    let y = list_y + i * row_h;
                    let index = page_start + i;
                    let Some(entry) = self.entries.get(index) else {
                        continue;
                    };
                    let prefix = if entry.kind == EntryKind::Dir {
                        "[D] "
                    } else {
                        "    "
                    };
                    let label = format!("{prefix}{}", entry.name);
                    if index == self.cursor {
                        fb.fill_rect(4, y, 312, row_h - 2, 40, 120, 140);
                        crate::ui_text::draw_text_ellipsis(
                            &mut fb,
                            8.0,
                            y as f32 + 2.0,
                            16.0,
                            &label,
                            (255, 255, 255),
                            304.0,
                        );
                    } else {
                        crate::ui_text::draw_text_ellipsis(
                            &mut fb,
                            8.0,
                            y as f32 + 2.0,
                            16.0,
                            &label,
                            (210, 210, 210),
                            304.0,
                        );
                    }
                }

                fb.fill_rect(0, 204, 320, 1, 60, 80, 100);
                crate::ui_text::draw_text(
                    &mut fb,
                    8.0,
                    208.0,
                    14.0,
                    "A:Open  B:Up  X:Refresh",
                    (175, 175, 175),
                );
                crate::ui_text::draw_text(
                    &mut fb,
                    8.0,
                    224.0,
                    14.0,
                    "D-Pad:Move  L/R:Page  START:Exit",
                    (175, 175, 175),
                );
                let _ = ctru_sys::GSPGPU_FlushDataCache(buf.as_ptr() as *mut _, buf.len() as u32);
                ctru_sys::gfxScreenSwapBuffers(ctru_sys::GFX_BOTTOM, false);
            }
        }

        if Path::new("/3ds/ruffle/capture").exists() {
            let _ = renderer::capture_ppm(ctru_sys::GFX_TOP, "/3ds/ruffle/launcher-top.ppm");
            let _ = renderer::capture_ppm(ctru_sys::GFX_BOTTOM, "/3ds/ruffle/launcher-bottom.ppm");
        }
        if self.dev_mode {
            rlog!(
                "launcher: dir={} page={}/{} selected={}",
            self.current_dir.display(),
            page + 1,
            self.page_count(),
                self.selected_entry()
                    .map(|e| e.name.as_str())
                    .unwrap_or("<none>")
            );
        }
    }

    fn draw_details(&mut self) {
        // details are drawn in draw_launcher
    }

    fn describe_swf(&self, path: &Path) -> String {
        // Header-only: read just a prefix of the file. The stage size, frame
        // rate, frame count and FileAttributes tag all live at the very start
        // of the (de)compressed stream, so a truncated stream still parses
        // the header. Scrolling must never read/decompress a whole SWF.
        const HEADER_PREFIX_BYTES: u64 = 64 * 1024;
        let file = match fs::File::open(path) {
            Ok(file) => file,
            Err(error) => return format!("Could not read header: {error}"),
        };
        use std::io::Read as _;
        let mut bytes = Vec::new();
        if let Err(error) = file.take(HEADER_PREFIX_BYTES).read_to_end(&mut bytes) {
            return format!("Could not read header: {error}");
        }
        let buf = match swf::read::decompress_swf(&bytes[..]) {
            Ok(buf) => buf,
            Err(error) => return format!("Could not parse header: {error}"),
        };
        let header = buf.header;
        let width = header.stage_size().width().to_pixels();
        let height = header.stage_size().height().to_pixels();
        let script = if header.is_action_script_3() {
            "AS3"
        } else {
            "AS1/2"
        };
        format!(
            "SWF {} | {:.0}x{:.0} | {:.1} fps | {} frame(s) | {}",
            header.version(),
            width,
            height,
            header.frame_rate().to_f64(),
            header.num_frames(),
            script
        )
    }

    fn run_swf(&mut self, path: &Path) {
        self.enter_game_mode();
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        rlog!("Loading {name}...");

        let swf = match fs::read(path) {
            Ok(swf) => swf,
            Err(error) => {
                let msg = format!("Could not read {name}: {error}");
                rlog!("{msg}");
                self.fatal = Some(msg);
                return;
            }
        };

        let url = format!("file://{}", path.display().to_string().replace('\\', "/"));
        let movie = match SwfMovieData::from_data(&swf, url, None, None) {
            Ok(movie) => movie,
            Err(error) => {
                let msg = format!("Could not parse {name}: {error}");
                rlog!("{msg}");
                self.fatal = Some(msg);
                return;
            }
        };

        let cursor: Cursor = Arc::new(Mutex::new(None));
        let presents = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let mut builder = PlayerBuilder::new()
            .with_movie(movie)
            .with_log(FileLogBackend)
            .with_locale(DeterministicLocaleBackend::default())
            .with_renderer(FramebufferRenderer::new(
                ViewportDimensions {
                    width: VIEW_W as u32,
                    height: VIEW_H as u32,
                    scale_factor: 1.0,
                },
                Arc::clone(&cursor),
                Arc::clone(&presents),
            ))
            .with_viewport_dimensions(VIEW_W as u32, VIEW_H as u32, 1.0)
            .with_gamepad_button_mapping(gamepad_mapping())
            .with_tick_mode(TickMode::ConstantRate)
            // The whole SWF is already read from SD into memory, so there
            // is nothing to stream. Streaming preload spends a per-frame
            // budget parsing tags inside run_frame(); on a slow host that
            // inflates run_frame() timings, the core's max-frames-per-tick
            // heuristic drops to 1, and the timeline advances at host
            // loop rate instead of movie rate (intro clips loop in place
            // while the main timeline crawls). Blocking preloads once.
            .with_load_behavior(LoadBehavior::Blocking)
            .with_autoplay(true);
        match crate::audio::NdspAudioBackend::new() {
            Ok(audio) => {
                rlog!("audio: ndsp backend attached");
                builder = builder.with_audio(audio);
            }
            Err(rc) => {
                rlog!("audio: ndsp unavailable (rc=0x{rc:08x}), running silent");
            }
        }
        let player = builder.build();

        rlog!(
            "Parsed {} bytes; entering adaptive GPU/software rendering loop.",
            swf.len()
        );
        self.draw_bottom_game_ui(&name, false, Mode::Movement);
        self.run_player_loop(player.lock().unwrap(), cursor, presents, &name);
    }

    fn draw_bottom_game_ui(&mut self, name: &str, perf: bool, mode: Mode) {
        unsafe {
            ctru_sys::gfxSetScreenFormat(ctru_sys::GFX_BOTTOM, ctru_sys::GSP_BGR8_OES);
            ctru_sys::gfxSetDoubleBuffering(ctru_sys::GFX_BOTTOM, false);
            ctru_sys::gfxScreenSwapBuffers(ctru_sys::GFX_BOTTOM, false);
        }
        if let Some(bottom) = renderer::bottom_framebuffer() {
            unsafe {
                let buf = bottom.as_mut_slice();
                let mut fb = crate::ui_text::FbTarget {
                    buf,
                    width: bottom.width,
                    height: bottom.height,
                    stride: bottom.stride_bytes,
                    bpp: bottom.bpp,
                    format: bottom.format,
                };
                fb.clear(12, 16, 24);
                crate::ui_text::draw_text(&mut fb, 8.0, 8.0, 16.0, "Ruffle 3DS", (235, 235, 235));
                crate::ui_text::draw_text_ellipsis(
                    &mut fb,
                    8.0,
                    32.0,
                    13.0,
                    name,
                    (200, 220, 255),
                    304.0,
                );
                fb.fill_rect(8, 54, 304, 1, 60, 80, 100);
                crate::ui_text::draw_text(
                    &mut fb,
                    8.0,
                    66.0,
                    12.0,
                    if mode == Mode::Cursor {
                        "CURSOR: Circle Pad aims"
                    } else {
                        "MOVEMENT: Circle Pad moves"
                    },
                    (190, 190, 190),
                );
                crate::ui_text::draw_text(
                    &mut fb,
                    8.0,
                    84.0,
                    12.0,
                    "Touch: aim + press, release = click",
                    (190, 190, 190),
                );
                crate::ui_text::draw_text(
                    &mut fb,
                    8.0,
                    102.0,
                    13.0,
                    "A or R: click / hold to drag (stick aim)",
                    (235, 220, 120),
                );
                crate::ui_text::draw_text(
                    &mut fb,
                    8.0,
                    122.0,
                    13.0,
                    "SELECT: movement / hide cursor",
                    (190, 190, 190),
                );
                crate::ui_text::draw_text(
                    &mut fb,
                    8.0,
                    142.0,
                    12.0,
                    "SELECT+START: file list",
                    (190, 190, 190),
                );
                if self.dev_mode {
                    let status = if perf {
                        "Dev: perf overlay on (file log)"
                    } else {
                        "Dev: perf overlay off (file log)"
                    };
                    crate::ui_text::draw_text(&mut fb, 8.0, 166.0, 11.0, status, (150, 170, 150));
                }
                let _ = ctru_sys::GSPGPU_FlushDataCache(buf.as_ptr() as *mut _, buf.len() as u32);
                ctru_sys::gfxScreenSwapBuffers(ctru_sys::GFX_BOTTOM, false);
            }
        }
        rlog!(
            "game ui drawn for {name}, perf={perf}, dev={}",
            self.dev_mode
        );
    }

    fn run_player_loop(
        &mut self,
        mut player: std::sync::MutexGuard<'_, ruffle_core::Player>,
        cursor: Cursor,
        presents: Arc<std::sync::atomic::AtomicU32>,
        name: &str,
    ) {
        let started = Instant::now();
        // Prime the first tick with a full frame duration. Otherwise the
        // first dt (launcher->game transition, ~50ms) can fall short of a
        // low-fps movie's frame duration (12fps = 83ms), tick() runs no
        // frame, and the first render submits an empty stage: GPU draws
        // 0 vertices and the log looks like tessellation produced nothing.
        let frame_ms = 1000.0 / player.frame_rate().max(0.001);
        let mut last_frame = started - Duration::from_secs_f64(frame_ms / 1000.0);
        let mut window_start = started;
        let mut metrics = FrameMetrics::default();
        let mut input = InputState::new();
        let mut capture_done = !Path::new("/3ds/ruffle/capture").exists();

        #[cfg(feature = "pointer-test")]
        let mut test_capture = [false; 3];

        self.hid.scan_input();
        let held_at_launch = self.hid.keys_held();
        let mut menu_was_held = menu_combo(held_at_launch);
        // Seed input state so buttons held during launcher A press don't leak into game.
        seed_input_state(&mut input, held_at_launch);
        player.handle_event(PlayerEvent::FocusGained);
        rlog!("input: held-at-launch keys seeded without synthetic press events");
        let mut logged_first_tick = false;
        let mut renders_skipped_in_a_row = 0u32;
        // Absolute movie schedule: simulated time is tracked against the
        // wall clock from loop start, not derived from the previous
        // loop's duration. Deriving dt from the previous loop (and then
        // capping/budgeting it) permanently discards owed frames on a
        // slow host: every loop falls further behind, nested clips loop
        // visibly, and the main timeline never reaches the next scene.
        let mut sim_clock_ms = 0.0f64;
        let mut frames_since_render = 0u32;
        let mut loop_count = 0u64;
        // Render-bound escalation. Evidence (고향만두, Azahar App 4 FPS,
        // first render frame 8 -> 9 -> 10 across fixes, nested clip moving
        // while the main timeline crawls): the steady state is exactly
        // one movie frame per host loop. The guest clock under-reports
        // real loop duration when the loop blocks in HLE services
        // (C3D_FrameBegin sync, vblank wait, SD log opens, audio), so
        // owed_ms stays at one frame no matter how long the loop really
        // took, and every schedule-based fix only moved the first frame.
        // A fast host is distinguishable: it produces chunks==0 loops
        // between single-frame loops. If single-frame render loops repeat
        // with no idle loop between them, the host loop period is at
        // least one movie frame and the clock cannot be trusted to say
        // by how much, so escalate frames per loop until the timeline
        // actually progresses. Reaching later scenes beats exact speed
        // on a host that cannot render at movie rate anyway.
        let mut single_frame_render_loops = 0u32;
        let mut prev_loop_work_ms = 0.0f64;
        let max_min_chunks = ((250.0 / frame_ms).ceil() as u32).clamp(1, 12);
        let mut logged_first_render = false;
        // tick(0) service throttle. The 2026-12-27 log shows ~150
        // host loops/s with tick=5.6ms on every owed==0 loop: the
        // main thread burned most of the guest CPU calling
        // update_timers+tick(0) (sockets/workers/stream/audio-skew)
        // between movie frames, starving the csnd mixer thread --
        // timeline advanced but BGM never sounded. Service at most
        // every 16ms on idle loops; frame loops always service.
        let mut last_service = started;
        let mut timer_debt_ms = 0.0f64;

        loop {
            if !self.apt.main_loop() {
                release_input(&mut player, &mut input, &cursor);
                return;
            }

            let frame_start = Instant::now();
            let elapsed_ms = frame_start.duration_since(last_frame).as_secs_f64() * 1000.0;
            last_frame = frame_start;
            // Movie time that should have elapsed by now. The +frame_ms
            // primes frame 1 to run before the first render even for
            // low-fps movies (12fps = 83ms frame).
            let target_sim_ms =
                frame_start.duration_since(started).as_secs_f64() * 1000.0 + frame_ms;
            let owed_ms = target_sim_ms - sim_clock_ms;
            let dt_ms = owed_ms.max(0.0);

            self.hid.scan_input();
            let held = self.hid.keys_held();
            let down = self.hid.keys_down();
            if down.contains(KeyPad::Y) && self.dev_mode {
                self.show_perf = !self.show_perf;
                self.draw_bottom_game_ui(name, self.show_perf, input.pointer.mode);
            }

            let menu_held = menu_combo(held);
            if menu_held && !menu_was_held {
                release_input(&mut player, &mut input, &cursor);
                return;
            }
            menu_was_held = menu_held;
            let (sx, sy) = self.hid.circlepad_position();
            let click_held = pointer_click(held);
            // Latch press edges from keys_down(): a short tap/click that
            // starts and ends between two host-loop samples is absent
            // from keys_held(), so held-only sampling dropped it and
            // Flash on(release) buttons never fired. A latched edge is
            // presented as held for this sample; the next sample sees
            // it released and emits the matching Up.
            let touch_edge = down.contains(KeyPad::TOUCH);
            let click_edge = pointer_click(down);
            let sample = Sample {
                touch: (held.contains(KeyPad::TOUCH) || touch_edge)
                    .then(|| self.hid.touch_position()),
                stick: (f64::from(sx) / 156.0, -f64::from(sy) / 156.0),
                click: click_held || click_edge,
                click_down: click_edge || (click_held && !input.last_click),
                click_up: !click_held && !click_edge && input.last_click,
                movement: down.contains(KeyPad::SELECT),
            };
            #[cfg(feature = "pointer-test")]
            let sample = {
                let t = started.elapsed().as_secs_f64();
                let click = (17.2..17.5).contains(&t) || (22.5..22.8).contains(&t);
                let click_down = (17.2..17.25).contains(&t) || (22.5..22.55).contains(&t);
                let click_up = (17.45..17.5).contains(&t) || (22.75..22.8).contains(&t);
                Sample {
                    touch: if (16.5..16.7).contains(&t) {
                        Some((252, 195))
                    } else if (22.0..22.2).contains(&t) {
                        Some((88, 202))
                    } else {
                        None
                    },
                    click,
                    click_down,
                    click_up,
                    ..Default::default()
                }
            };
            let update = input.pointer.update(sample, elapsed_ms / 1000.0);
            input.last_click = sample.click;
            if update.mode_changed {
                release_gamepad(&mut player, &mut input);
                input.blocked_keys |= held;
                self.draw_bottom_game_ui(name, self.show_perf, input.pointer.mode);
            }
            let pointer_dirty = update.dirty;
            for event in update.events.into_iter().flatten() {
                if matches!(event, PointerEvent::Down(..) | PointerEvent::Up(..)) {
                    input.click_watch = 4;
                }
                send_pointer_event(&mut player, event);
            }
            if let Ok(mut visible) = cursor.lock() {
                *visible = update.visible;
            }
            sends_gamepad_state(&mut player, &mut input, held);
            let watch = self.dev_mode && input.click_watch > 0;
            if watch {
                rlog!("click-watch: tick begin frame={:?}", player.current_frame());
            }
            if !logged_first_tick {
                rlog!("loop: first tick begin frame={:?} dt_ms={:.2}", player.current_frame(), dt_ms);
            }
            let tick_start = Instant::now();
            timer_debt_ms += elapsed_ms;
            // Execute every owed movie frame with run_frame() directly.
            // tick() must NOT be called once per owed frame: it is a
            // once-per-host-frame entry point, and besides the
            // max-frames heuristic + accumulator reset, every tick()
            // call applies the stream-audio skew correction to the
            // accumulator (frame_accumulator += audio_skew). That
            // correction is absolute, not per-dt: when the audio
            // stream lags the timeline by, say, 0.5s, each chunk tick
            // subtracts another 0.5s, so chunk ticks cancel each
            // other and run_frame() stops being reached at all --
            // nested clips loop in place and the main timeline never
            // reaches the next scene, no matter how many chunks run.
            // run_frame() has no accumulator, heuristic, or skew: one
            // call is exactly one movie frame. Timers get the owed
            // time once, and a single tick(0) services audio/sockets
            // and applies skew at most once per loop.
            // A frame due within a quarter frame runs now. round()
            // required half a frame of debt: with a 66ms host loop and
            // an 83ms movie frame, owed alternated 1,1,0 and the 0
            // loops fell into tick(elapsed), whose accumulator/audio
            // skew stepping is a second, uncontrolled frame source.
            // Quarter-frame tolerance makes stepping deterministic:
            // exactly the owed frames run, via run_frame() only.
            let owed_chunks = if player.is_playing() {
                (((owed_ms / frame_ms) + 0.75).floor() as i64)
                    .clamp(0, i64::from(MAX_CATCHUP_FRAMES)) as u32
            } else {
                0
            };
            // Escalated minimum, only for a host whose loop blocks
            // outside measured tick+render work (HLE services, SD log,
            // audio): gap_ms is last loop's elapsed time minus its
            // tick+render time. The 고향만두 Azahar log showed elapsed
            // 50-67ms with tick+render ~27ms, i.e. a ~40ms gap pacing
            // the loop. A host that merely loops at movie rate has a
            // small gap and must never escalate (that would fast-forward
            // gameplay), and any idle (owed 0) loop resets the counter
            // below, so an honest 50/66ms host -- whose owed pattern
            // includes idle loops -- never escalates either. Thresholds
            // are high (12+ consecutive single-frame loops) for the
            // same reason: brief catch-up bursts are not evidence.
            let gap_ms = (elapsed_ms - prev_loop_work_ms).max(0.0);
            let min_chunks = if gap_ms < 20.0 {
                1
            } else if single_frame_render_loops >= 36 {
                max_min_chunks
            } else if single_frame_render_loops >= 28 {
                4.min(max_min_chunks)
            } else if single_frame_render_loops >= 20 {
                3.min(max_min_chunks)
            } else if single_frame_render_loops >= 12 {
                2.min(max_min_chunks)
            } else {
                1
            };
            let chunks = if player.is_playing() && owed_chunks >= 1 {
                owed_chunks.max(min_chunks)
            } else {
                owed_chunks
            };
            let mut ticked_ms = 0.0;
            if chunks == 0 {
                // Ahead of schedule (or suspended): still service
                // timers/audio/input with the real elapsed time, but do
                // not advance the movie schedule. While suspended, drop
                // the debt so resuming does not burst.
                // tick(0), not tick(elapsed): tick() would run frames
                // through its own accumulator/skew path, double-stepping
                // against the schedule above. Timers still get real time.
                if last_service.elapsed() >= Duration::from_millis(16) {
                    // Timers advance by real elapsed time once, capped
                    // at one movie frame so a hitch does not jump them.
                    player.update_timers(FloatDuration::from_millis(
                        timer_debt_ms.min(frame_ms),
                    ));
                    player.tick(FloatDuration::from_millis(0.0));
                    timer_debt_ms = 0.0;
                    last_service = Instant::now();
                }
                if !player.is_playing() {
                    sim_clock_ms = target_sim_ms;
                }
            } else {
                for _ in 0..chunks {
                    if ticked_ms > 0.0 && !player.is_playing() {
                        break;
                    }
                    player.run_frame();
                    ticked_ms += frame_ms;
                    frames_since_render += 1;
                }
                // Timers get real elapsed time, not ticked_ms plus the
                // idle-loop elapsed time (that double-counted and ran
                // timers at ~2x). Cap at the movie time just executed
                // plus one frame, so catch-up bursts do not jump them.
                player.update_timers(FloatDuration::from_millis(
                    timer_debt_ms.min(ticked_ms + frame_ms),
                ));
                player.tick(FloatDuration::from_millis(0.0));
                timer_debt_ms = 0.0;
                last_service = Instant::now();
                // Only the clock-owed portion advances the schedule.
                // Escalated frames correct a clock that under-reported
                // real loop time; counting them would put sim ahead of
                // target, force an idle loop next iteration, reset the
                // escalation, and average back to one frame per loop --
                // the exact 8 -> 9 -> 10 pattern this fixes.
                sim_clock_ms += frame_ms * f64::from(owed_chunks.min(chunks));
                // Debt beyond the catch-up cap (long suspend/hitch):
                // resync instead of spiralling for minutes. Debt inside
                // the cap is never dropped.
                if target_sim_ms - sim_clock_ms > frame_ms * f64::from(MAX_CATCHUP_FRAMES) {
                    // Drop the excess outright. Keeping a full cap of
                    // debt made the next loop burst again (12 then 5
                    // frames), skipping intro and desyncing audio.
                    sim_clock_ms = target_sim_ms - frame_ms;
                }
            }
            let behind_ms = target_sim_ms - sim_clock_ms;
            let tick_elapsed_ms = tick_start.elapsed().as_secs_f64() * 1000.0;
            metrics.tick_ms += tick_elapsed_ms;
            metrics.ticks += 1;
            if !logged_first_tick {
                rlog!("loop: first tick end frame={:?}", player.current_frame());
                logged_first_tick = true;
            }
            metrics.simulated_ms += ticked_ms;
            if let Some(f) = player.current_frame() {
                metrics.frame_min = Some(metrics.frame_min.map_or(f, |m| m.min(f)));
                metrics.frame_max = Some(metrics.frame_max.map_or(f, |m| m.max(f)));
            }

            if watch {
                rlog!("click-watch: tick end frame={:?}", player.current_frame());
            }
            let render_start = Instant::now();
            // Skip rendering while still behind the schedule. The old
            // wall-clock throttle (render if 200ms since last render)
            // never throttled a slow host: if one loop takes 250ms, a
            // render is always "due", so tessellation ran every loop
            // and starved tick(). Now render only once caught up
            // (behind_ms within one frame), for pointer feedback, or
            // after 48 unrendered movie frames as a visual safety net.
            // Tick-only loops are short, so the schedule is recovered
            // and the next render draws the latest frame.
            let behind = behind_ms > frame_ms;
            // While escalated, render only every other loop: full
            // tessellation/collect every loop is what makes the loop
            // render-bound in the first place.
            let escalated = min_chunks > 1 && owed_chunks == 1;
            // Catching up (chunks > 1) must not render: behind_ms is
            // measured after sim_clock advanced, so a catch-up loop
            // looked "caught up" and tessellated every loop, and the
            // render cost recreated the debt it just repaid. Skip
            // until a single-frame loop, pointer feedback, or 24
            // unrendered movie frames (visual safety net).
            let skip_render = logged_first_render
                && frames_since_render < 24
                && !pointer_dirty
                && (behind || owed_chunks > 1 || (escalated && loop_count % 2 == 1));
            let mut rendered_this_loop = false;
            if (player.needs_render() || pointer_dirty) && !skip_render {
                rendered_this_loop = true;
                renders_skipped_in_a_row = 0;
                frames_since_render = 0;
                if watch {
                    rlog!("click-watch: render begin");
                }
                if !logged_first_render {
                rlog!("loop: first render begin frame={:?}", player.current_frame());
            }
            player.render();
            if !logged_first_render {
                rlog!("loop: first render end frame={:?}", player.current_frame());
                logged_first_render = true;
            }
                metrics.renders += 1;
                if watch {
                    rlog!("click-watch: render end");
                }
            } else if player.needs_render() {
                renders_skipped_in_a_row += 1;
                metrics.renders_skipped += 1;
            }
            input.click_watch = input.click_watch.saturating_sub(1);
            let render_elapsed_ms = render_start.elapsed().as_secs_f64() * 1000.0;
            metrics.render_ms += render_elapsed_ms;
            prev_loop_work_ms = tick_elapsed_ms + render_elapsed_ms;
            // Escalation bookkeeping: count consecutive loops that owed
            // exactly one frame and rendered (or would have rendered --
            // escalated skip loops still count, otherwise skipping render
            // would reset the very escalation that caused the skip).
            // An idle loop (owed 0) proves the host keeps up: reset.
            // Owed >= 2 proves the clock is reporting real debt: reset,
            // the schedule alone is sufficient then.
            if owed_chunks == 1 && (rendered_this_loop || escalated) {
                single_frame_render_loops = single_frame_render_loops.saturating_add(1);
            } else if owed_chunks == 0 {
                single_frame_render_loops = 0;
            } else if owed_chunks > 1 {
                single_frame_render_loops = 0;
            }

            #[cfg(feature = "pointer-test")]
            for (index, second) in [17.0, 20.0, 25.0].into_iter().enumerate() {
                if !test_capture[index] && started.elapsed().as_secs_f64() >= second {
                    let path = if index == 0 {
                        "/3ds/ruffle/pointer-before.ppm"
                    } else if index == 1 {
                        "/3ds/ruffle/pointer-after.ppm"
                    } else {
                        "/3ds/ruffle/pointer-ingredient.ppm"
                    };
                    let _ = renderer::capture_ppm(ctru_sys::GFX_TOP, path);
                    rlog!(
                        "pointer-test: captured {} frame={:?}",
                        path,
                        player.current_frame()
                    );
                    test_capture[index] = true;
                }
            }

            if !capture_done && started.elapsed() >= Duration::from_secs(2) {
                let _ = renderer::capture_ppm(ctru_sys::GFX_TOP, "/3ds/ruffle/game-top.ppm");
                let _ = renderer::capture_ppm(ctru_sys::GFX_BOTTOM, "/3ds/ruffle/game-bottom.ppm");
                capture_done = true;
            }

            let wait_start = Instant::now();
            // No vblank wait in the game loop. GPU submission already
            // syncs in C3D_FrameBegin(C3D_FRAME_SYNCDRAW); waiting for
            // vblank as well double-paces every loop to the emulated
            // refresh and blocks in an HLE service while the guest
            // clock stands still -- one of the ways a 250ms real loop
            // reports as one movie frame owed. Pace only a truly idle
            // loop (nothing owed, nothing rendered) with a short sleep
            // so a fast host does not spin.
            if owed_chunks == 0 {
                // Sleep until the next frame is due (capped at 8ms so
                // input sampling stays responsive). Sleeping 1ms left
                // the loop spinning at ~150/s, starving the audio
                // mixer thread on the same guest core.
                let until_due_ms = sim_clock_ms + frame_ms * 0.25 - target_sim_ms;
                let sleep_ms = until_due_ms.clamp(1.0, 8.0);
                std::thread::sleep(Duration::from_secs_f64(sleep_ms / 1000.0));
            }
            metrics.wait_ms += wait_start.elapsed().as_secs_f64() * 1000.0;
            metrics.real_ms += frame_start.elapsed().as_secs_f64() * 1000.0;
            loop_count += 1;
            if loop_count <= 30 || loop_count % 30 == 0 {
                rlog!(
                    "loop: #{} frame={:?} elapsed={:.1}ms owed={} chunks={} min={} single={} tick={:.1}ms render={:.1}ms behind={:.1}ms skipped={}",
                    loop_count,
                    player.current_frame(),
                    elapsed_ms,
                    owed_chunks,
                    chunks,
                    min_chunks,
                    single_frame_render_loops,
                    tick_elapsed_ms,
                    render_elapsed_ms,
                    behind_ms,
                    renders_skipped_in_a_row,
                );
            }

            let now = Instant::now();
            if now.duration_since(window_start) >= Duration::from_secs(1) {
                let seconds = now.duration_since(window_start).as_secs_f64().max(0.001);
                let displays = presents.swap(0, std::sync::atomic::Ordering::Relaxed);
                let frame_ms_target = 1000.0 / player.frame_rate().max(0.001);
                let target_fps: f64 = (1000.0 / frame_ms_target).clamp(0.1, 120.0);
                rlog!(
                    "{:.1}s window: target {:.1}fps/{:.1}ms | {:.1} tick/s {:.1} render/s {:.1} display/s | tick {:.1}ms render {:.1}ms wait {:.1}ms | sim/real {:.2} | frames {:?}..{:?} | skipped {} | elapsed {:.1}s | mem {}",
                    seconds,
                    target_fps,
                    frame_ms_target,
                    metrics.ticks as f64 / seconds,
                    metrics.renders as f64 / seconds,
                    displays as f64 / seconds,
                    metrics.tick_ms / metrics.ticks.max(1) as f64,
                    metrics.render_ms / metrics.renders.max(1) as f64,
                    metrics.wait_ms / metrics.ticks.max(1) as f64,
                    metrics.simulated_ms / metrics.real_ms.max(1.0),
                    metrics.frame_min,
                    metrics.frame_max,
                    metrics.renders_skipped,
                    now.duration_since(started).as_secs_f64(),
                    memory_status(),
                );
                flush_log();
                window_start = now;
                metrics = FrameMetrics::default();
            }
        }
    }

    fn show_fatal(&mut self, message: &str) {
        rlog!("FATAL: {message}");
        self.top_console = None;
        self.bottom_console = None;
        let top = renderer::configure_top_for_software();
        unsafe {
            ctru_sys::gfxSetScreenFormat(ctru_sys::GFX_BOTTOM, ctru_sys::GSP_BGR8_OES);
            ctru_sys::gfxSetDoubleBuffering(ctru_sys::GFX_BOTTOM, false);
            ctru_sys::gfxScreenSwapBuffers(ctru_sys::GFX_BOTTOM, false);
        }
        if let Some(top) = top {
            unsafe {
                let buf = top.as_mut_slice();
                let mut fb = crate::ui_text::FbTarget {
                    buf,
                    width: top.width,
                    height: top.height,
                    stride: top.stride_bytes,
                    bpp: top.bpp,
                    format: top.format,
                };
                fb.clear(40, 12, 12);
                crate::ui_text::draw_text(
                    &mut fb,
                    10.0,
                    10.0,
                    18.0,
                    "Ruffle 3DS - error",
                    (255, 220, 220),
                );
                let mut y = 44.0f32;
                for line in wrap_text(message, 44) {
                    crate::ui_text::draw_text(&mut fb, 10.0, y, 11.0, &line, (255, 235, 235));
                    y += 14.0;
                    if y > 200.0 {
                        break;
                    }
                }
                crate::ui_text::draw_text(
                    &mut fb,
                    10.0,
                    224.0,
                    10.0,
                    &format!("See sdmc:{LOG_FILE}"),
                    (255, 210, 210),
                );
                let _ = ctru_sys::GSPGPU_FlushDataCache(buf.as_ptr() as *mut _, buf.len() as u32);
                ctru_sys::gfxScreenSwapBuffers(ctru_sys::GFX_TOP, false);
            }
        }
        if let Some(bottom) = renderer::bottom_framebuffer() {
            unsafe {
                let buf = bottom.as_mut_slice();
                let mut fb = crate::ui_text::FbTarget {
                    buf,
                    width: bottom.width,
                    height: bottom.height,
                    stride: bottom.stride_bytes,
                    bpp: bottom.bpp,
                    format: bottom.format,
                };
                fb.clear(20, 16, 16);
                crate::ui_text::draw_text(
                    &mut fb,
                    10.0,
                    20.0,
                    13.0,
                    "A/B/START: return to file list",
                    (240, 240, 240),
                );
                let _ = ctru_sys::GSPGPU_FlushDataCache(buf.as_ptr() as *mut _, buf.len() as u32);
                ctru_sys::gfxScreenSwapBuffers(ctru_sys::GFX_BOTTOM, false);
            }
        }
        loop {
            if !self.apt.main_loop() {
                return;
            }
            self.gfx.wait_for_vblank();
            self.hid.scan_input();
            let keys = self.hid.keys_down();
            if keys.intersects(KeyPad::A | KeyPad::B | KeyPad::START) {
                return;
            }
        }
    }

    fn resolve_auto_target(&self, target: &str) -> Option<PathBuf> {
        let t = target.trim();
        let p = Path::new(t);
        if p.is_absolute() && p.exists() {
            return Some(p.to_path_buf());
        }
        let candidate = PathBuf::from(SWF_DIR).join(t);
        if candidate.exists() {
            return Some(candidate);
        }
        let target_name = Path::new(t).file_name()?.to_string_lossy().to_string();
        let mut stack: Vec<PathBuf> = std::iter::once(PathBuf::from(SWF_DIR))
            .chain(EXTRA_SWF_DIRS.iter().map(PathBuf::from))
            .collect();
        while let Some(dir) = stack.pop() {
            let Ok(entries) = fs::read_dir(dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                let Ok(meta) = entry.metadata() else { continue };
                if meta.is_dir() {
                    stack.push(path);
                } else if path.file_name().unwrap_or_default().to_string_lossy() == target_name {
                    return Some(path);
                }
            }
        }
        None
    }
}

/// Recursively collect `.swf` files under `dir`, displaying a path relative to
/// `scan_root` so identically named files in different folders stay distinct.
fn collect_swfs(
    scan_root: &Path,
    dir: &Path,
    depth: usize,
    seen: &mut HashSet<PathBuf>,
    out: &mut Vec<FileEntry>,
) {
    if depth > MAX_SWF_SCAN_DEPTH || out.len() >= MAX_SWF_ENTRIES {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= MAX_SWF_ENTRIES {
            return;
        }
        let path = entry.path();
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_dir() {
            collect_swfs(scan_root, &path, depth + 1, seen, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("swf"))
            && seen.insert(path.clone())
        {
            let name = if scan_root == Path::new(SWF_DIR) {
                path.strip_prefix(scan_root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .to_string()
            } else {
                path.to_string_lossy().trim_start_matches('/').to_owned()
            };
            let sort_key = name.to_lowercase();
            out.push(FileEntry {
                path,
                name,
                kind: EntryKind::Swf,
                size: meta.len(),
                sort_key,
                info: None,
            });
        }
    }
}

fn display_name(name: &str, max: usize) -> String {
    let count = name.chars().count();
    if count <= max {
        name.to_string()
    } else {
        let mut out: String = name.chars().take(max.saturating_sub(1)).collect();
        out.push('~');
        out
    }
}

fn wrap_text(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        if cur.is_empty() {
            cur.push_str(word);
        } else if cur.chars().count() + 1 + word.chars().count() <= width {
            cur.push(' ');
            cur.push_str(word);
        } else {
            lines.push(cur);
            cur = word.to_string();
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn gamepad_mapping() -> HashMap<GamepadButton, KeyCode> {
    HashMap::from([
        (GamepadButton::South, KeyCode::ENTER),
        (GamepadButton::East, KeyCode::ESCAPE),
        (GamepadButton::North, KeyCode::X),
        (GamepadButton::West, KeyCode::Y),
        (GamepadButton::LeftTrigger, KeyCode::SHIFT),
        (GamepadButton::RightTrigger, KeyCode::CONTROL),
        (GamepadButton::Start, KeyCode::ENTER),
        (GamepadButton::Select, KeyCode::ESCAPE),
        (GamepadButton::DPadUp, KeyCode::UP),
        (GamepadButton::DPadDown, KeyCode::DOWN),
        (GamepadButton::DPadLeft, KeyCode::LEFT),
        (GamepadButton::DPadRight, KeyCode::RIGHT),
    ])
}

#[derive(Default)]
struct FrameMetrics {
    frame_min: Option<u16>,
    frame_max: Option<u16>,
    ticks: u32,
    renders: u32,
    renders_skipped: u32,
    simulated_ms: f64,
    tick_ms: f64,
    render_ms: f64,
    wait_ms: f64,
    real_ms: f64,
}

fn memory_status() -> String {
    let size = MemRegion::Application.size();
    let free = MemRegion::Application.free();
    if size == 0 || free == 0 || free > size {
        "unavailable".to_owned()
    } else {
        format!(
            "region unallocated {} KiB / {} KiB total",
            free / 1024,
            size / 1024
        )
    }
}

fn seed_input_state(input: &mut InputState, held: KeyPad) {
    input.blocked_keys = held;
    input
        .pointer
        .seed(pointer_click(held), held.contains(KeyPad::TOUCH));
}

fn release_gamepad(player: &mut ruffle_core::Player, input: &mut InputState) {
    for (index, (button, _)) in BUTTON_KEYS.iter().enumerate() {
        if input.buttons_down[index] {
            player.handle_event(PlayerEvent::GamepadButtonUp { button: *button });
        }
    }
    input.buttons_down.fill(false);
}

fn sends_gamepad_state(player: &mut ruffle_core::Player, input: &mut InputState, held: KeyPad) {
    input.blocked_keys &= held;
    let mut effective = held & !input.blocked_keys & !KeyPad::SELECT;
    if input.pointer.mode == Mode::Cursor {
        effective &= !(KeyPad::CPAD_UP
            | KeyPad::CPAD_DOWN
            | KeyPad::CPAD_LEFT
            | KeyPad::CPAD_RIGHT
            | KeyPad::A
            | KeyPad::L
            | KeyPad::R);
    }
    for (index, (button, keys)) in BUTTON_KEYS.iter().enumerate() {
        let is_down = keys.iter().any(|key| effective.contains(*key));
        let was_down = input.buttons_down[index];
        if is_down && !was_down {
            player.handle_event(PlayerEvent::GamepadButtonDown { button: *button });
        } else if !is_down && was_down {
            player.handle_event(PlayerEvent::GamepadButtonUp { button: *button });
        }
        input.buttons_down[index] = is_down;
    }
}

fn send_pointer_event(player: &mut ruffle_core::Player, event: PointerEvent) {
    let click = matches!(event, PointerEvent::Down(..) | PointerEvent::Up(..));
    #[cfg(feature = "pointer-test")]
    rlog!(
        "pointer-test: event begin {:?} frame={:?}",
        event,
        player.current_frame()
    );
    if click {
        rlog!(
            "pointer: {:?} begin frame={:?}",
            event,
            player.current_frame()
        );
    }
    let event = match event {
        PointerEvent::Move(x, y) => PlayerEvent::MouseMove { x, y },
        PointerEvent::Down(x, y) => PlayerEvent::MouseDown {
            x,
            y,
            button: MouseButton::Left,
            index: None,
        },
        PointerEvent::Up(x, y) => PlayerEvent::MouseUp {
            x,
            y,
            button: MouseButton::Left,
        },
        PointerEvent::Leave => PlayerEvent::MouseLeave,
    };
    player.handle_event(event);
    if click {
        rlog!("pointer: event end frame={:?}", player.current_frame());
        flush_log();
    }
    #[cfg(feature = "pointer-test")]
    rlog!("pointer-test: event end");
}

fn release_input(player: &mut ruffle_core::Player, input: &mut InputState, cursor: &Cursor) {
    release_gamepad(player, input);
    let update = input.pointer.update(
        Sample {
            movement: true,
            ..Default::default()
        },
        0.0,
    );
    for event in update.events.into_iter().flatten() {
        send_pointer_event(player, event);
    }
    player.handle_event(PlayerEvent::FocusLost);
    if let Ok(mut guard) = cursor.lock() {
        *guard = None;
    }
}

pub(crate) fn init_log_file() {
    let _ = fs::create_dir_all(SWF_DIR);
    let _ = fs::write(LOG_FILE, b"ruffle_3ds log start\n");
}

fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let msg = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_owned()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "panic".to_owned()
        };
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_default();
        rlog!("PANIC: {msg} @ {loc}");
        let _ = std::fs::write(
            "/3ds/ruffle/fatal.txt",
            format!("{msg}\n{loc}\n").as_bytes(),
        );
    }));
}
static LOG_HANDLE: std::sync::OnceLock<Mutex<Option<std::io::BufWriter<fs::File>>>> =
    std::sync::OnceLock::new();

pub(crate) fn flush_log() {
    use std::io::Write;
    if let Some(cell) = LOG_HANDLE.get() {
        if let Ok(mut guard) = cell.lock() {
            if let Some(f) = guard.as_mut() {
                let _ = f.flush();
            }
        }
    }
}

pub(crate) fn log_to_file(line: &str) {
    use std::io::Write;
    // Keep the handle open. Opening/appending/closing the SD file for
    // every line cost ~40ms per host loop in Azahar (elapsed 66ms vs
    // tick+render 27ms in the 고향만두 log), pacing the game loop by
    // filesystem HLE instead of by the movie schedule.
    let cell = LOG_HANDLE.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = cell.lock() {
        if guard.is_none() {
            *guard = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(LOG_FILE)
                .ok()
                .map(std::io::BufWriter::new);
        }
        if let Some(f) = guard.as_mut() {
            // No flush per line: flushing to SD every heartbeat paced
            // the game loop by filesystem HLE. flush_log() runs on
            // the 1s window log, pointer clicks, and fatal paths.
            let _ = writeln!(f, "{line}");
        }
    }
}
