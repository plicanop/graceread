#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod audio;
#[cfg(target_os = "linux")]
mod desktop;
#[cfg(target_os = "linux")]
mod layer;
#[cfg(target_os = "linux")]
mod portal;

#[cfg(target_os = "linux")]
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[cfg(target_os = "linux")]
fn main() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some(mode @ ("shortcuts" | "capture")) => portal::run(mode),
        Some("overlay") => desktop::overlay(false),
        Some("compare") => desktop::overlay(true),
        Some("default") => desktop::media(false),
        Some("wired") => desktop::media(true),
        Some("audio") => desktop::native(),
        _ => Err("Choose overlay, compare, shortcuts, capture, default, wired or audio".into()),
    }
}
