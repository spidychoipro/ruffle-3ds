#[cfg(target_os = "horizon")]
mod texture_pixels;

#[cfg(target_os = "horizon")]
mod gpu_commands;

#[cfg(target_os = "horizon")]
mod pointer_input;

// Pure mapping logic: also compiled under `test` so the profile
// tables are unit-tested on the host (`cargo test -p ruffle_3ds`).
#[cfg(any(target_os = "horizon", test))]
mod input_profile;

#[cfg(target_os = "horizon")]
mod audio;

#[cfg(target_os = "horizon")]
mod app;

#[cfg(target_os = "horizon")]
mod renderer;

#[cfg(target_os = "horizon")]
mod ui_text;

#[cfg(target_os = "horizon")]
fn main() {
    app::run();
}

#[cfg(not(target_os = "horizon"))]
fn main() {
    eprintln!("ruffle_3ds can only be built for armv6k-nintendo-3ds");
}
