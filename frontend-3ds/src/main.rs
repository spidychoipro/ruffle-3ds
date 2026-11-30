#[cfg(target_os = "horizon")]
mod app;

#[cfg(target_os = "horizon")]
fn main() {
    app::run();
}

#[cfg(not(target_os = "horizon"))]
fn main() {
    eprintln!("ruffle_3ds can only be built for armv6k-nintendo-3ds");
}
