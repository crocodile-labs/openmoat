//! Opening the console in the person's browser without putting the token
//! on a command line (ADR-157 decision 3). A program's arguments are visible
//! to every user of the machine (`ps`), so the opener is handed the path of
//! an owner-only file in the state directory instead, a page that sends the
//! browser on to the link; the token is in the link's fragment (`#token=`),
//! which a browser never sends to a server or in a `Referer`. The file is
//! removed after [`KEEP`], and any left by an earlier run at the next start.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::home::Home;

/// How long the redirect file is kept for the browser to read.
const KEEP: Duration = Duration::from_secs(30);

/// The folder of redirect files, under the state directory (owner-only,
/// and denied to agents by `kernel-self`).
const DIR: &str = "serve";

/// The platform's program that opens a file, and the arguments before it.
fn opener() -> Option<(&'static str, &'static [&'static str])> {
    if cfg!(target_os = "macos") {
        Some(("open", &[]))
    } else if cfg!(windows) {
        Some(("rundll32", &["url.dll,FileProtocolHandler"]))
    } else if cfg!(unix) {
        Some(("xdg-open", &[]))
    } else {
        None
    }
}

/// The redirect page for `link`, which holds only `[0-9a-zA-Z:/.#=\[\]]`.
fn page(link: &str) -> String {
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"referrer\" content=\"no-referrer\">\
         <meta http-equiv=\"refresh\" content=\"0;url={link}\">\
         <title>OpenMoat</title></head>\
         <body><a href=\"{link}\">Open the OpenMoat console</a></body></html>\n"
    )
}

/// Remove redirect files an earlier run left.
pub fn sweep(home: &Home) {
    let dir = home.root().join(DIR);
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let ours = name.to_str().is_some_and(|n| {
            n.starts_with("open-")
                && Path::new(n)
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("html"))
        });
        if ours {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Open `link` in the browser; whether the opener started.
pub fn open(home: &Home, link: &str, nonce: &str) -> bool {
    let Some((program, before)) = opener() else {
        return false;
    };
    let path: PathBuf = home.root().join(DIR).join(format!("open-{nonce}.html"));
    if crate::home::write_private(&path, page(link).as_bytes()).is_err() {
        return false;
    }
    let started = Command::new(program)
        .args(before)
        .arg(&path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_ok();
    remove_later(path);
    started
}

fn remove_later(path: PathBuf) {
    std::thread::spawn(move || {
        std::thread::sleep(KEEP);
        remove(&path);
    });
}

fn remove(path: &Path) {
    let _ = std::fs::remove_file(path);
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_redirect_page_names_the_link_and_sends_no_referrer() {
        let page = super::page("http://127.0.0.1:4100/#token=ab");
        assert!(page.contains("url=http://127.0.0.1:4100/#token=ab"));
        assert!(page.contains("no-referrer"));
        assert!(!page.contains("<script"));
    }
}
