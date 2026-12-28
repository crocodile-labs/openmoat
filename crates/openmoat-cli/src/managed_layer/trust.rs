//! Whether only the administrator can have written the layer's file, and its
//! bytes when so (ADR-177 decision 2).

#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(unix))]
mod other;
#[cfg(unix)]
mod unix;

#[cfg(not(unix))]
pub use other::read;
#[cfg(unix)]
pub use unix::read;

/// Largest layer file read.
#[cfg(unix)]
const MAX_BYTES: u64 = 4 << 20;
