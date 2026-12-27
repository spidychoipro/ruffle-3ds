#[cfg(target_os = "horizon")]
mod texture_pixels;

#[cfg(target_os = "horizon")]
mod gpu_commands;

#[cfg(target_os = "horizon")]
mod pointer_input;

#[cfg(target_os = "horizon")]
mod audio;

#[cfg(target_os = "horizon")]
mod app;

#[cfg(target_os = "horizon")]
mod renderer;

#[cfg(target_os = "horizon")]
mod text_input;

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
