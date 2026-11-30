use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ctru::console::Console;
use ctru::os::MemRegion;
use ctru::prelude::*;
use ruffle_core::backend::locale::DeterministicLocaleBackend;
use ruffle_core::backend::log::LogBackend;
use ruffle_core::events::{GamepadButton, KeyCode, PlayerEvent};
use ruffle_core::tag_utils::SwfMovieData;
use ruffle_core::{FloatDuration, PlayerBuilder, TickMode};

const SWF_DIR: &str = "/3ds/ruffle";
const GRID_COLS: usize = 3;
const GRID_ROWS: usize = 4;
const PAGE_SIZE: usize = GRID_COLS * GRID_ROWS;
const TILE_INNER_WIDTH: usize = 10;
const FRAME_MS: f64 = 1000.0 / 60.0;
const HIGHLIGHT: &str = "\x1b[46;30m";
const RESET: &str = "\x1b[0m";
const BUTTONS: &[(KeyPad, GamepadButton)] = &[
    (KeyPad::A, GamepadButton::South),
    (KeyPad::B, GamepadButton::East),
    (KeyPad::X, GamepadButton::North),
    (KeyPad::Y, GamepadButton::West),
    (KeyPad::L, GamepadButton::LeftTrigger),
    (KeyPad::R, GamepadButton::RightTrigger),
    (KeyPad::SELECT, GamepadButton::Select),
    (KeyPad::START, GamepadButton::Start),
    (KeyPad::DPAD_UP, GamepadButton::DPadUp),
    (KeyPad::DPAD_DOWN, GamepadButton::DPadDown),
    (KeyPad::DPAD_LEFT, GamepadButton::DPadLeft),
    (KeyPad::DPAD_RIGHT, GamepadButton::DPadRight),
];

struct ConsoleLogBackend;

impl LogBackend for ConsoleLogBackend {
    fn avm_trace(&self, message: &str) {
        println!("[avm] {message}");
    }

    fn avm_warning(&self, message: &str) {
        println!("[avm warn] {message}");
    }
}

pub fn run() {
    let apt = Apt::new().expect("failed to initialize APT");
    let mut hid = Hid::new().expect("failed to initialize HID");
    let gfx = Gfx::new().expect("failed to initialize GFX");
    let top_console = Console::new(gfx.top_screen.borrow_mut());
    let bottom_console = Console::new(gfx.bottom_screen.borrow_mut());

    let mut app = App {
        apt: &apt,
        hid: &mut hid,
        gfx: &gfx,
        top_console,
        bottom_console,
        files: Vec::new(),
        cursor: 0,
    };

    app.refresh_files();
    app.draw_launcher();

    while app.apt.main_loop() {
        app.gfx.wait_for_vblank();
        app.hid.scan_input();
        let input = app.hid.keys_down();

        if input.contains(KeyPad::START) {
            break;
        } else if input.contains(KeyPad::RIGHT) {
            app.move_cursor(1);
            app.draw_launcher();
        } else if input.contains(KeyPad::LEFT) {
            app.move_cursor(-1);
            app.draw_launcher();
        } else if input.contains(KeyPad::DOWN) {
            app.move_cursor(GRID_COLS as isize);
            app.draw_launcher();
        } else if input.contains(KeyPad::UP) {
            app.move_cursor(-(GRID_COLS as isize));
            app.draw_launcher();
        } else if input.contains(KeyPad::R) {
            app.change_page(1);
            app.draw_launcher();
        } else if input.contains(KeyPad::L | KeyPad::B) {
            app.change_page(-1);
            app.draw_launcher();
        } else if input.contains(KeyPad::X) {
            app.refresh_files();
            app.draw_launcher();
        } else if input.contains(KeyPad::A) {
            if let Some(path) = app.selected_path() {
                app.run_swf(&path);
                app.draw_launcher();
            }
        }
    }
}

struct App<'a> {
    apt: &'a Apt,
    hid: &'a mut Hid,
    gfx: &'a Gfx,
    top_console: Console<'a>,
    bottom_console: Console<'a>,
    files: Vec<PathBuf>,
    cursor: usize,
}

impl App<'_> {
    fn refresh_files(&mut self) {
        if let Err(error) = fs::create_dir_all(SWF_DIR) {
            println!("Could not create sdmc:{SWF_DIR}: {error}");
        }

        self.files.clear();
        match fs::read_dir(SWF_DIR) {
            Ok(entries) => {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if !path.is_dir()
                        && path
                            .extension()
                            .and_then(|extension| extension.to_str())
                            .is_some_and(|extension| extension.eq_ignore_ascii_case("swf"))
                    {
                        self.files.push(path);
                    }
                }
            }
            Err(error) => println!("Could not read sdmc:{SWF_DIR}: {error}"),
        }
        self.files.sort();
        self.cursor = self.cursor.min(self.files.len().saturating_sub(1));
    }

    fn page_count(&self) -> usize {
        self.files.len().div_ceil(PAGE_SIZE).max(1)
    }

    fn move_cursor(&mut self, delta: isize) {
        if self.files.is_empty() {
            return;
        }
        let next = self.cursor as isize + delta;
        self.cursor = next.clamp(0, self.files.len() as isize - 1) as usize;
    }

    fn change_page(&mut self, delta: isize) {
        if self.files.is_empty() {
            return;
        }
        let page = self.cursor / PAGE_SIZE;
        let next = (page as isize + delta).clamp(0, self.page_count() as isize - 1) as usize;
        self.cursor = (next * PAGE_SIZE).min(self.files.len() - 1);
    }

    fn selected_path(&self) -> Option<PathBuf> {
        self.files.get(self.cursor).cloned()
    }

    fn draw_launcher(&mut self) {
        let page = self.cursor / PAGE_SIZE;
        let page_start = page * PAGE_SIZE;

        self.bottom_console.select();
        self.bottom_console.clear();
        println!(" Ruffle 3DS - SWF launcher");
        println!(" sdmc:{SWF_DIR}   page {}/{}", page + 1, self.page_count());
        println!();

        for row in 0..GRID_ROWS {
            let mut line = String::new();
            for col in 0..GRID_COLS {
                let index = page_start + row * GRID_COLS + col;
                let tile = self
                    .files
                    .get(index)
                    .map_or_else(|| empty_tile(), |path| tile_label(&path.to_string_lossy()));
                if index == self.cursor {
                    line.push_str(HIGHLIGHT);
                    line.push_str(&tile);
                    line.push_str(RESET);
                } else {
                    line.push_str(&tile);
                }
            }
            println!("{line}");
        }

        println!();
        println!(" {} SWF file(s)", self.files.len());
        println!(" A launch   B/L prev   R next   X refresh");
        println!(" D-Pad select   START exit");

        self.draw_details();
    }

    fn draw_details(&mut self) {
        self.top_console.select();
        self.top_console.clear();
        println!("Ruffle 3DS");
        println!("==========");
        println!();

        if let Some(path) = self.files.get(self.cursor) {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let size = fs::metadata(path).map_or(0, |metadata| metadata.len());
            println!("Selected: {name}");
            println!("Path: sdmc:{SWF_DIR}/{name}");
            println!("Size: {size} bytes");
            println!();
            println!("{}", self.describe_swf(path));
        } else {
            println!("No SWF files found.");
            println!("Copy .swf files to sdmc:{SWF_DIR}");
            println!("and press X to refresh.");
        }

        println!();
        println!(
            "Application memory: {} KiB free of {} KiB",
            MemRegion::Application.free() / 1024,
            MemRegion::Application.size() / 1024
        );
    }

    fn describe_swf(&self, path: &Path) -> String {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => return format!("Could not read header: {error}"),
        };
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
        self.top_console.select();
        self.top_console.clear();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        println!("Loading {name}...");

        let swf = match fs::read(path) {
            Ok(swf) => swf,
            Err(error) => {
                println!("Could not read {name}: {error}");
                self.wait_for_button("Press A or B to return.");
                return;
            }
        };

        let url = format!("file:///3ds/ruffle/{name}");
        let movie = match SwfMovieData::from_data(&swf, url, None, None) {
            Ok(movie) => movie,
            Err(error) => {
                println!("Could not parse {name}: {error}");
                self.wait_for_button("Press A or B to return.");
                return;
            }
        };

        let player = PlayerBuilder::new()
            .with_movie(movie)
            .with_log(ConsoleLogBackend)
            .with_locale(DeterministicLocaleBackend::default())
            .with_viewport_dimensions(400, 240, 1.0)
            .with_gamepad_button_mapping(gamepad_mapping())
            .with_tick_mode(TickMode::ConstantRate)
            .with_autoplay(true)
            .build();

        println!("Parsed {} bytes; entering null-backend loop.", swf.len());
        self.run_player_loop(player.lock().unwrap());
    }

    fn run_player_loop(&mut self, mut player: std::sync::MutexGuard<'_, ruffle_core::Player>) {
        let started = Instant::now();
        let mut window_start = started;
        let mut window_ticks = 0u32;
        let mut window_renders = 0u32;
        let mut previous_input = KeyPad::empty();

        loop {
            if !self.apt.main_loop() {
                return;
            }

            self.hid.scan_input();
            let input = self.hid.keys_down();
            send_gamepad_events(&mut player, previous_input, input);
            previous_input = input;

            player.tick(FloatDuration::from_millis(FRAME_MS));
            if player.needs_render() {
                player.render();
                window_renders += 1;
            }

            window_ticks += 1;
            let now = Instant::now();
            if now.duration_since(window_start) >= Duration::from_secs(1) {
                println!(
                    "{window_ticks} tick/s, {window_renders} render/s, {:.1}s elapsed, {} KiB free",
                    now.duration_since(started).as_secs_f64(),
                    MemRegion::Application.free() / 1024
                );
                window_start = now;
                window_ticks = 0;
                window_renders = 0;
            }

            if input.intersects(KeyPad::START | KeyPad::B) {
                return;
            }

            self.gfx.wait_for_vblank();
        }
    }

    fn wait_for_button(&mut self, message: &str) {
        self.top_console.select();
        println!("{message}");
        loop {
            if !self.apt.main_loop() {
                return;
            }
            self.gfx.wait_for_vblank();
            self.hid.scan_input();
            let input = self.hid.keys_down();
            if input.intersects(KeyPad::A | KeyPad::B | KeyPad::START) {
                return;
            }
        }
    }
}

fn tile_label(name: &str) -> String {
    let count = name.chars().count();
    let mut label: String = name.chars().take(TILE_INNER_WIDTH).collect();
    if count > TILE_INNER_WIDTH {
        label.pop();
        label.push('~');
    }
    format!("[{label:width$}]", width = TILE_INNER_WIDTH)
}

fn empty_tile() -> String {
    format!("[{:width$}]", "", width = TILE_INNER_WIDTH)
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

fn send_gamepad_events(player: &mut ruffle_core::Player, previous: KeyPad, current: KeyPad) {
    for (key, button) in BUTTONS {
        let was_down = previous.contains(*key);
        let is_down = current.contains(*key);
        if is_down && !was_down {
            player.handle_event(PlayerEvent::GamepadButtonDown { button: *button });
        } else if was_down && !is_down {
            player.handle_event(PlayerEvent::GamepadButtonUp { button: *button });
        }
    }
}
