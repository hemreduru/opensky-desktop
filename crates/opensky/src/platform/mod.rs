#[cfg(target_os = "windows")]
mod win;
#[cfg(target_os = "windows")]
pub use win::Native;
#[cfg(not(target_os = "windows"))]
mod unix;
#[cfg(not(target_os = "windows"))]
pub use unix::Native;
