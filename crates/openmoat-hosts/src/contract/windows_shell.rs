//! Which shell runs a host's shell calls on Windows, where the tool's name
//! does not say.

use crate::Host;

/// Whether this build runs on Windows, where the guard runs beside the host.
const WINDOWS: bool = cfg!(windows);

/// What is known of the shell that runs the command of a host's shell tool
/// ([`openmoat_core::Action::Shell`]) on Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WindowsShell {
    /// The adapter's action says which: a POSIX shell for `Action::Shell`,
    /// another for `Action::ForeignShell`.
    AsMapped,
    /// PowerShell, `cmd` or a POSIX shell, and the payload does not say which.
    NotSent {
        /// The host's documentation or source that says so.
        sources: &'static [&'static str],
    },
}

impl Host {
    /// Whether a shell command of this host is to be read as a Windows shell's
    /// line as well as a POSIX one
    /// ([`openmoat_core::CompiledPolicy::with_windows_shells`]).
    #[must_use]
    pub fn may_run_windows_shells(self) -> bool {
        WINDOWS && matches!(self.spec().windows_shell, WindowsShell::NotSent { .. })
    }
}
