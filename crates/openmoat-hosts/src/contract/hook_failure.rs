//! What a host does with a tool call when OpenMoat's hook fails (ADR-079):
//! one typed fact per case, with the vendor documentation or source it comes
//! from. `moat doctor` reports a host that fails open from it, and
//! `docs/LIMITS.md` "If the hook fails" is generated from it (`tests/docs/`).

use super::{Platform, Version};

/// What the host does with the call in one failure case. Exhaustive, so a new
/// kind fails to compile in the CLI until it says what to report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureOutcome {
    /// The host blocks the call, with OpenMoat's hook entry as `openmoat init`
    /// writes it.
    Blocks,
    /// The host blocks the call only when its entry carries the flag that asks
    /// for it, which the host reads from this version on; `openmoat init`
    /// writes the flag only when every copy of the host found is that version
    /// or later ([`HookSpec::block_on_failure`](crate::HookSpec)). Otherwise
    /// the call runs.
    BlocksFrom(Version),
    /// The host blocks the call when the hook cannot start (its binary is
    /// gone), and runs it when the hook crashes or exits without a decision:
    /// a host that blocks on an exit code with a message, which a shell that
    /// cannot find the program gives (Gemini CLI). Only [`HookFailure::fails`]
    /// takes it.
    BlocksWhenMissing,
    /// The host runs the call unchecked.
    Runs,
    /// The host's documentation does not say; OpenMoat assumes the call runs.
    NotDocumented,
    /// Only [`HookFailure::times_out`] takes it: the host would let a call
    /// whose hook outlived its limit go ahead (what it does is the
    /// [`Unanswered`]), but `openmoat guard` answers deny on its own at its
    /// deadline ([`HostSpec::guard_deadline_s`](crate::HostSpec), ADR-120),
    /// which is below every limit `openmoat init` gives the host. A slow
    /// decision is blocked; the call goes ahead only when the guard cannot
    /// answer at all before the limit (its process stopped, or killed with
    /// the command the host started, so no tail or plugin reports it).
    GuardDenies(Unanswered),
}

/// What a host does with a call whose hook gave no answer before its limit,
/// where that is not a block ([`FailureOutcome::GuardDenies`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unanswered {
    /// The host runs the call, as its documentation or source says.
    Runs,
    /// The host's documentation does not say; OpenMoat assumes the call runs.
    NotDocumented,
}

impl FailureOutcome {
    /// The outcome in a few words, as the generated table and `doctor` say it.
    #[must_use]
    pub fn words(self) -> String {
        self.words_at(None)
    }

    /// [`Self::words`], naming the guard's deadline in seconds where it is
    /// known ([`HostSpec::guard_deadline_s`](crate::HostSpec)).
    #[must_use]
    pub fn words_at(self, deadline_s: Option<u64>) -> String {
        match self {
            Self::GuardDenies(unanswered) => {
                let at = deadline_s.map_or_else(String::new, |s| format!(" at {s} s"));
                let then = match unanswered {
                    Unanswered::Runs => "runs it",
                    Unanswered::NotDocumented => "not documented, assumed to run it",
                };
                format!(
                    "blocks the call: OpenMoat's guard answers deny{at}, before the agent's \
                     limit; {then} only when the guard cannot answer at all (stopped, or killed \
                     with the hook command)"
                )
            }
            Self::Blocks => "blocks the call".to_owned(),
            Self::BlocksFrom((major, minor, patch)) => format!(
                "blocks the call from {major}.{minor}.{patch} (`openmoat init` asks for it); \
                 runs it before"
            ),
            Self::BlocksWhenMissing => "blocks the call when the hook cannot start (`openmoat` \
                                        missing); runs it when the hook crashes or exits \
                                        non-zero"
                .to_owned(),
            Self::Runs => "runs the call".to_owned(),
            Self::NotDocumented => "not documented; assumed to run the call".to_owned(),
        }
    }

    /// Whether the call may run with no decision: [`Self::Runs`],
    /// [`Self::NotDocumented`], and [`Self::BlocksWhenMissing`] for a crash. [`Self::BlocksFrom`] depends on the version
    /// found, which only the CLI can ask, so it is not counted here.
    /// [`Self::GuardDenies`] is not counted either: a slow guard's deny comes
    /// first, and only a guard that cannot run at all leaves the call to the
    /// host, as a guard that cannot run anywhere does.
    #[must_use]
    pub fn runs(self) -> bool {
        matches!(
            self,
            Self::Runs | Self::NotDocumented | Self::BlocksWhenMissing
        )
    }
}

/// Whether a host lets a call run unchecked when OpenMoat's hook fails, in
/// one word: the one per-host answer `openmoat doctor`, `docs/LIMITS.md` and
/// strict mode's refusal (`hook-fails-open`, ADR-149) read. It is not a fact
/// of its own: [`HookFailure::state`] derives it from [`HookFailure::fails`]
/// and [`HookFailure::times_out`], so it cannot disagree with them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailState {
    /// A failed hook's call is blocked in every case the facts name, with the
    /// hook entry as `openmoat init` writes it.
    Closed,
    /// A failed hook's call is blocked only from this version of the agent,
    /// and only when its entry carries the flag that asks for it (Claude
    /// Code's `onFailure: "block"`); below it, or without the flag, the call
    /// runs.
    ClosedFrom(Version),
    /// In some case the facts name the call runs unchecked, or the agent's
    /// documentation does not say and OpenMoat assumes it runs.
    Open,
}

impl FailState {
    /// The state in a few words, as the generated table and `doctor` say it.
    #[must_use]
    pub fn words(self) -> String {
        match self {
            Self::Closed => "fails closed".to_owned(),
            Self::ClosedFrom((major, minor, patch)) => format!(
                "fails closed from {major}.{minor}.{patch} (with the flag `openmoat init` \
                 writes), open before"
            ),
            Self::Open => "fails open".to_owned(),
        }
    }
}

/// The two outcomes of a [`HookFailure`] on native Windows, for a host where
/// they are not what they are elsewhere (ADR-176).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowsFailure {
    /// [`HookFailure::fails`] there.
    pub fails: FailureOutcome,
    /// [`HookFailure::times_out`] there.
    pub times_out: FailureOutcome,
}

/// What the host does when OpenMoat's hook fails, case by case: the hook
/// itself is OpenMoat's (it denies with exit 2 on every error it can catch,
/// ADR-004), so these are the failures it cannot catch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HookFailure {
    /// The hook command cannot start (the binary is gone), crashes, or exits
    /// non-zero without a decision the host reads.
    pub fails: FailureOutcome,
    /// The hook does not answer before the host's (or OpenMoat's plugin's)
    /// time limit: [`FailureOutcome::GuardDenies`] where the host would run
    /// the call but the guard's own deny comes first (ADR-120).
    pub times_out: FailureOutcome,
    /// That time limit as `openmoat init` installs it, in seconds; `None` when
    /// the host documents none.
    pub timeout_s: Option<u32>,
    /// What [`Self::fails`] and [`Self::times_out`] are on native Windows
    /// instead; `None` where they hold there too. Read through [`Self::on`].
    pub windows: Option<WindowsFailure>,
    /// How a person, or a project, turns the hook off, so that every call runs
    /// with no check: the case no host can block, said for each.
    pub turned_off_by: &'static str,
    /// Where each fact comes from: the vendor's documentation, else its source
    /// at a named release, or a weekly real-agent run that observed what the
    /// vendor does not document. Empty only in [`Self::BASE`].
    pub sources: &'static [&'static str],
}

impl HookFailure {
    /// What a host spec starts from: nothing documented, no source; the
    /// registry's tests refuse it for every host.
    pub const BASE: Self = Self {
        fails: FailureOutcome::NotDocumented,
        times_out: FailureOutcome::NotDocumented,
        timeout_s: None,
        windows: None,
        turned_off_by: "",
        sources: &[],
    };

    /// These facts as they hold on `platform`: with [`Self::windows`] in place
    /// of the two outcomes on native Windows.
    #[must_use]
    pub fn on(self, platform: Platform) -> Self {
        match self.windows {
            Some(WindowsFailure { fails, times_out }) if platform == Platform::Windows => Self {
                fails,
                times_out,
                ..self
            },
            _ => self,
        }
    }

    /// The version from which the host blocks a failed hook's call when its
    /// entry carries the flag that asks for it ([`FailureOutcome::BlocksFrom`]
    /// in [`Self::fails`]), which `openmoat init` writes only where every copy
    /// of the host found is that version or later; `None` for a host without
    /// such a flag. The same on every platform, so it is asked of a spec's own
    /// facts, not of [`Self::on`]: on Windows a host can read the flag before
    /// its block holds ([`Self::state`] names that later version, ADR-176).
    #[must_use]
    pub fn flag_since(&self) -> Option<Version> {
        match self.fails {
            FailureOutcome::BlocksFrom(version) => Some(version),
            _ => None,
        }
    }

    /// Whether the host fails open, closed, or closed only from a version on
    /// `platform` ([`FailState`]): open when either case runs the call
    /// ([`FailureOutcome::runs`]), closed from the later version a
    /// [`FailureOutcome::BlocksFrom`] names when one does, closed otherwise.
    #[must_use]
    pub fn state(&self, platform: Platform) -> FailState {
        let Self {
            fails, times_out, ..
        } = self.on(platform);
        if fails.runs() || times_out.runs() {
            return FailState::Open;
        }
        let from = |outcome: FailureOutcome| match outcome {
            FailureOutcome::BlocksFrom(version) => Some(version),
            _ => None,
        };
        match from(fails).max(from(times_out)) {
            Some(version) => FailState::ClosedFrom(version),
            None => FailState::Closed,
        }
    }

    /// The cases in which the call runs with no decision on `platform`, in
    /// words, from the facts alone ([`FailureOutcome::runs`]); empty for a host that blocks
    /// both. `blocks_from` says whether a [`FailureOutcome::BlocksFrom`] holds
    /// here, which only the CLI can tell.
    #[must_use]
    pub fn open_cases(&self, platform: Platform, blocks_from: bool) -> Vec<&'static str> {
        let Self {
            fails, times_out, ..
        } = self.on(platform);
        let open = |outcome: FailureOutcome| match outcome {
            FailureOutcome::BlocksFrom(_) => !blocks_from,
            other => other.runs(),
        };
        let mut cases = Vec::new();
        if fails == FailureOutcome::BlocksWhenMissing {
            cases.push("crashes or exits non-zero");
        } else if open(fails) {
            cases.push("cannot start, crashes or exits non-zero");
        }
        if open(times_out) {
            cases.push("times out");
        }
        cases
    }
}

#[cfg(test)]
mod tests {
    use super::{FailState, FailureOutcome, HookFailure, Platform, Unanswered, WindowsFailure};

    #[test]
    fn a_host_that_blocks_both_cases_has_no_open_case() {
        let blocks = HookFailure {
            fails: FailureOutcome::Blocks,
            times_out: FailureOutcome::Blocks,
            ..HookFailure::BASE
        };
        assert_eq!(
            blocks.open_cases(Platform::Linux, false),
            Vec::<&str>::new()
        );
        assert_eq!(blocks.state(Platform::Linux), FailState::Closed);
    }

    /// The one-word state follows the cases: any case that runs the call is
    /// open, a version-gated block is closed from that version, a timeout the
    /// guard answers first is closed.
    #[test]
    fn the_state_follows_the_cases() {
        let with = |fails, times_out| HookFailure {
            fails,
            times_out,
            ..HookFailure::BASE
        };
        let guard_first = FailureOutcome::GuardDenies(Unanswered::Runs);
        assert_eq!(HookFailure::BASE.state(Platform::Linux), FailState::Open);
        assert_eq!(
            with(FailureOutcome::Runs, guard_first).state(Platform::Linux),
            FailState::Open
        );
        assert_eq!(
            with(FailureOutcome::BlocksWhenMissing, guard_first).state(Platform::Linux),
            FailState::Open
        );
        assert_eq!(
            with(FailureOutcome::Blocks, guard_first).state(Platform::Linux),
            FailState::Closed
        );
        let gated = FailureOutcome::BlocksFrom((2, 1, 295));
        assert_eq!(
            with(gated, gated).state(Platform::Linux),
            FailState::ClosedFrom((2, 1, 295))
        );
        assert_eq!(
            with(gated, FailureOutcome::BlocksFrom((2, 2, 0))).state(Platform::Linux),
            FailState::ClosedFrom((2, 2, 0))
        );
        assert_eq!(
            with(gated, FailureOutcome::Runs).state(Platform::Linux),
            FailState::Open
        );
        assert_eq!(
            FailState::ClosedFrom((2, 1, 295)).words(),
            "fails closed from 2.1.295 (with the flag `openmoat init` writes), open before"
        );
    }

    /// A Windows override replaces both outcomes there and nowhere else, and
    /// leaves the version the flag is written from alone.
    #[test]
    fn a_windows_override_holds_on_windows_only() {
        let flag = FailureOutcome::BlocksFrom((2, 1, 295));
        let later = FailureOutcome::BlocksFrom((2, 1, 310));
        let facts = HookFailure {
            fails: flag,
            times_out: flag,
            windows: Some(WindowsFailure {
                fails: later,
                times_out: FailureOutcome::Runs,
            }),
            ..HookFailure::BASE
        };
        for platform in [Platform::MacOs, Platform::Linux, Platform::Wsl] {
            assert_eq!(facts.state(platform), FailState::ClosedFrom((2, 1, 295)));
            assert_eq!(facts.open_cases(platform, true), Vec::<&str>::new());
        }
        assert_eq!(facts.state(Platform::Windows), FailState::Open);
        assert_eq!(facts.open_cases(Platform::Windows, true), ["times out"]);
        assert_eq!(facts.on(Platform::Windows).fails, later);
        assert_eq!(facts.flag_since(), Some((2, 1, 295)));
    }

    #[test]
    fn not_documented_counts_as_running_the_call() {
        assert_eq!(
            HookFailure::BASE.open_cases(Platform::Linux, true),
            ["cannot start, crashes or exits non-zero", "times out"]
        );
        assert!(FailureOutcome::NotDocumented.runs());
        assert!(!FailureOutcome::BlocksFrom((2, 1, 295)).runs());
    }

    /// A host that blocks only a hook that cannot start fails open on a crash,
    /// and says which case is which.
    #[test]
    fn blocks_when_missing_is_open_for_a_crash_only() {
        let gemini_like = HookFailure {
            fails: FailureOutcome::BlocksWhenMissing,
            times_out: FailureOutcome::Runs,
            ..HookFailure::BASE
        };
        assert_eq!(
            gemini_like.open_cases(Platform::Linux, true),
            ["crashes or exits non-zero", "times out"]
        );
        assert!(FailureOutcome::BlocksWhenMissing.runs());
        assert!(
            FailureOutcome::BlocksWhenMissing
                .words()
                .starts_with("blocks the call when the hook cannot start")
        );
    }

    /// A host whose timer would run the call, where the guard's own deny comes
    /// first: not open, and its words name the deadline and what remains.
    #[test]
    fn a_guard_that_denies_first_closes_the_timeout() {
        let codex_like = HookFailure {
            fails: FailureOutcome::Blocks,
            times_out: FailureOutcome::GuardDenies(Unanswered::Runs),
            ..HookFailure::BASE
        };
        assert_eq!(
            codex_like.open_cases(Platform::Linux, false),
            Vec::<&str>::new()
        );
        assert!(!codex_like.times_out.runs());
        let words = codex_like.times_out.words_at(Some(30));
        assert!(
            words.starts_with("blocks the call: OpenMoat's guard answers deny at 30 s"),
            "{words}"
        );
        assert!(
            words.contains("; runs it only when the guard cannot answer at all"),
            "{words}"
        );
        let undocumented = FailureOutcome::GuardDenies(Unanswered::NotDocumented).words();
        assert!(
            undocumented.contains("answers deny, before"),
            "{undocumented}"
        );
        assert!(
            undocumented.contains("assumed to run it only when"),
            "{undocumented}"
        );
    }

    #[test]
    fn blocks_from_is_open_only_where_the_version_does_not_read_the_flag() {
        let version_gated = HookFailure {
            fails: FailureOutcome::BlocksFrom((2, 1, 295)),
            times_out: FailureOutcome::Runs,
            ..HookFailure::BASE
        };
        assert_eq!(
            version_gated.open_cases(Platform::Linux, true),
            ["times out"]
        );
        assert_eq!(
            version_gated.open_cases(Platform::Linux, false),
            ["cannot start, crashes or exits non-zero", "times out"]
        );
        assert_eq!(
            FailureOutcome::BlocksFrom((2, 1, 295)).words(),
            "blocks the call from 2.1.295 (`openmoat init` asks for it); runs it before"
        );
    }
}
