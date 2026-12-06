//! The local console's files, embedded in the binary at build time
//! (`build.rs`, ADR-157 decision 4). The console is public code and needs
//! no token; the data it shows comes from the API, which does.

use crate::error::ApiError;
use crate::http::Response;

include!(concat!(env!("OUT_DIR"), "/console_assets.rs"));

/// The page served when this build has no console: it names the build step
/// and the API. No script, no data.
const NOT_BUILT: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<title>OpenMoat</title></head><body><h1>OpenMoat</h1>\
<p>This build of <code>openmoat</code> has no console files. Release builds include \
them; from a source checkout, run <code>pnpm install</code> and \
<code>pnpm --filter @openmoat/console build</code>, then build <code>openmoat</code> \
again.</p><p>The API answers under <code>/api/v1/</code> with the token in an \
<code>Authorization: Bearer</code> header.</p></body></html>\n";

/// Whether this build embeds the console.
#[must_use]
pub fn embedded() -> bool {
    FILES.iter().any(|(path, _, _)| *path == "index.html")
}

/// The file at `path`, or 404.
#[must_use]
pub fn file(path: &str) -> Response {
    if let Some((_, content_type, bytes)) = FILES.iter().find(|(p, _, _)| *p == path) {
        return Response::new(200, content_type, *bytes);
    }
    if path == "index.html" {
        return Response::new(200, "text/html; charset=utf-8", NOT_BUILT);
    }
    Response::error(ApiError::NotFound, "no such file")
}

#[cfg(test)]
mod tests {
    use super::NOT_BUILT;

    /// F-10-6 (build without console files): the page names the build step in
    /// the board's words, and carries no script and no data.
    #[test]
    fn a_build_without_console_files_says_how_to_build_them() {
        let text: String = {
            let mut out = String::new();
            let mut tag = false;
            for c in NOT_BUILT.chars() {
                match c {
                    '<' => tag = true,
                    '>' => tag = false,
                    _ if !tag => out.push(c),
                    _ => {}
                }
            }
            out
        };
        assert!(
            text.contains(
                "This build of openmoat has no console files. Release builds include them; from \
                 a source checkout, run pnpm install and pnpm --filter @openmoat/console build, \
                 then build openmoat again."
            ),
            "{text}"
        );
        assert!(!NOT_BUILT.contains("<script"), "no script on the page");
        assert!(
            !NOT_BUILT.contains("token="),
            "no token or data on the page"
        );
    }
}
