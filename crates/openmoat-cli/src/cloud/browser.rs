//! Opening the sign-in page in the person's browser. The URL is an
//! `HttpsUrl` (`https://` and printable ASCII without quotes, `<`, `>` or
//! `\`), handed as one argument to the platform's opener, never through a
//! shell. Whether it opened or not, the command also prints the URL.

use std::process::{Command, Stdio};

use openmoat_protocol::enrol::HttpsUrl;

/// The platform's program that opens a URL, and the arguments before it.
fn opener() -> Option<(&'static str, &'static [&'static str])> {
    if cfg!(target_os = "macos") {
        Some(("open", &[]))
    } else if cfg!(windows) {
        // Not `cmd /c start`: cmd would read `&` in the URL.
        Some(("rundll32", &["url.dll,FileProtocolHandler"]))
    } else if cfg!(unix) {
        Some(("xdg-open", &[]))
    } else {
        None
    }
}

/// Ask the platform to open `url`; whether it could start the opener.
pub fn open(url: &HttpsUrl) -> bool {
    let Some((program, before)) = opener() else {
        return false;
    };
    Command::new(program)
        .args(before)
        .arg(url.as_str())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_ok()
}
