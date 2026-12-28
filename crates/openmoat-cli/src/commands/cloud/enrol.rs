//! `openmoat cloud enrol <org>`: the device-code sign-in (RFC 8628, ADR-152
//! decision 6), in three screens:
//!
//! 1. the code: the browser opens the sign-in page, the terminal shows the
//!    code and this computer's name, which the page shows too, so a code
//!    someone else started (phishing) shows another machine;
//! 2. what Cloud receives, asked before anything is kept: metadata only,
//!    full text off, which agents the machine has and how each is protected
//!    (the inventory, ADR-172), every group of `share:` off; then one
//!    question, no by default, whether to share analytics too (ADR-169);
//! 3. the summary, and `openmoat doctor --accept`, which starts sending.
//!
//! With `--pair <code>`, the command the onboarding page shows (ADR-163), no
//! browser opens: the terminal shows the same code and computer's name as
//! screen 1, the person compares them with that page and approves there
//! (ADR-174), and the command asks only the analytics question (no without a
//! terminal), then keeps the same files and accepts the sink it wrote itself
//! (`enrol/accept.rs`), so sending starts at once (`enrol/pair.rs` has its
//! screens).
//!
//! Before any request it checks that `delivery.yaml` can take the sink and
//! reads `--org-key` when given. The organisation key comes from that file,
//! the administrator's system file, or Cloud's answer (ADR-156,
//! `cloud/org_key.rs`); a `customer_held` organisation without a key on the
//! machine is refused. A sign-in that is refused, or a person who says no at
//! screen 2, leaves the machine as before, and the token Cloud issued is
//! revoked with `machine-leave`.

mod accept;
mod computer_name;
mod pair;

use computer_name::computer_name;

use std::io::{IsTerminal as _, Write as _};
use std::path::Path;

use anyhow::{Context as _, Result, bail};
use openmoat_protocol::enrol::{EnrolStart, EnrolStarted, Enrolled, PairCode};
use openmoat_protocol::ids::{MachineName, OrgSlug, Platform, ReleaseVersion};
use openmoat_protocol::report::MachineLeave;
use openmoat_protocol::{CURRENT, Share, Version};
use zeroize::Zeroizing;

use crate::cli::CloudEnrolArgs;
use crate::cloud::org_key::{self, Found};
use crate::cloud::{
    self, Clock, CloudEndpoint, Failure, HttpEndpoint, Outcome, Record, Stored, SystemClock,
};
use crate::exit::Code;
use crate::home::{self, Home};
use crate::render::Deferred;
use crate::report::{Mark, Style};

const COMMAND: &str = "openmoat cloud enrol";

/// Everything a sign-in needs, read and checked before the first request.
pub(super) struct Plan<'a> {
    pub home: &'a Home,
    pub org: OrgSlug,
    /// The API as the person named it, without a trailing `/`.
    pub api: String,
    /// The organisation key from `--org-key`, 64 hex digits.
    pub key_override: Option<Zeroizing<String>>,
    /// Where an administrator installs the organisation key on this machine.
    pub system_key: Option<std::path::PathBuf>,
    /// `delivery.yaml` as it is, `None` when there is none.
    pub current: Option<String>,
    pub browser: bool,
    pub name: Option<MachineName>,
    /// `--pair`: the code from the onboarding page, where the person approves.
    pub pair: Option<PairCode>,
    /// Whether standard output is a terminal, where the wait is redrawn in place.
    pub live: bool,
}

pub fn enrol(args: &CloudEnrolArgs) -> Result<Code> {
    super::person(COMMAND)?;
    let home = Home::locate()?;
    home.require_exists()?;
    let org = OrgSlug::new(&args.org).map_err(anyhow::Error::msg)?;
    let named = cloud::api_url(
        args.api.as_deref(),
        std::env::var(cloud::API_ENV).ok().as_deref(),
    );
    let endpoint = HttpEndpoint::new(cloud::api(&named)?)?;
    let api = named.trim_end_matches('/').to_owned();
    let current = read_optional(&home.delivery_config_path())?;
    if Stored::record(&home.delivery_dir())?.is_some() {
        bail!("this machine is enrolled already; `openmoat cloud leave` first");
    }
    // The file must take the sink before anyone signs in.
    cloud::add_sink(&home, current.as_deref(), &api, &org, "pending")?;
    let key_override = args
        .org_key
        .as_deref()
        .map(org_key::from_override)
        .transpose()?;
    let plan = Plan {
        home: &home,
        org,
        api,
        key_override,
        system_key: org_key::system_path(),
        current,
        browser: opens_browser(args),
        name: computer_name(),
        pair: args.pair.clone(),
        live: std::io::stdout().is_terminal(),
    };
    let mut out = Deferred::default();
    // With `--pair` the one question is analytics (ADR-169); a run with no
    // terminal to answer on takes its default, no, rather than wait.
    let unasked = |_: &mut Deferred, _: &str| Ok(String::new());
    let ask: &Ask = if plan.pair.is_some() && !std::io::stdin().is_terminal() {
        &unasked
    } else {
        &super::super::edit::answer
    };
    let code = run(&plan, &endpoint, &SystemClock::start(), &mut out, ask)?;
    out.finish()?;
    if code == Code::Ok {
        send_now(&home);
    }
    Ok(code)
}

/// Send the inventory once, here, so Cloud lists this machine's agents at
/// once (ADR-172), then start the background run the guard starts after each
/// call, so the first batch leaves now, not at the next agent call. Only
/// once a person accepted the sink (`--pair`, or a file `doctor --accept`
/// already took): a run before that is refused and holds the guard off; the
/// first run after the accept sends the inventory then. It never fails: an
/// inventory not sent is sent by a later run, and a run that does not start
/// leaves the events for the next call.
fn send_now(home: &Home) {
    if let Ok(Some((config, _))) = crate::delivery::load_pinned(home) {
        let _ = crate::delivery::send_inventory_now(home, &config);
        crate::delivery::kick(home);
    }
}

/// Whether the sign-in page opens in a browser: not with `--no-browser`, and
/// never with `--pair`, where the person approves on the onboarding page.
pub(super) fn opens_browser(args: &CloudEnrolArgs) -> bool {
    !args.no_browser && args.pair.is_none()
}

/// How the person's answer is read: from the terminal, or a test's.
pub(super) type Ask = dyn Fn(&mut Deferred, &str) -> Result<String>;

/// The sign-in itself, against any endpoint, clock and terminal (the tests
/// give fakes).
pub(super) fn run(
    plan: &Plan<'_>,
    endpoint: &dyn CloudEndpoint,
    clock: &dyn Clock,
    out: &mut Deferred,
    ask: &Ask,
) -> Result<Code> {
    let start = EnrolStart {
        v: CURRENT,
        org: plan.org.clone(),
        openmoat_version: ReleaseVersion::new(env!("CARGO_PKG_VERSION"))
            .map_err(anyhow::Error::msg)?,
        os: Platform::new(std::env::consts::OS).map_err(anyhow::Error::msg)?,
        arch: Platform::new(std::env::consts::ARCH).map_err(anyhow::Error::msg)?,
        hostname: plan.name.clone(),
        pair_code: plan.pair.clone(),
    };
    let paired = plan.pair.is_some();
    let started = match endpoint.start(&start) {
        Ok(started) => started,
        Err(failure) if paired && pair::code_refused(&failure) => {
            pair::expired(plan, out)?;
            return Ok(Code::Usage);
        }
        Err(failure) => return Err(start_failed(plan, &failure)),
    };
    let outcome = if paired {
        compare(
            plan,
            &started,
            "Approve only if your onboarding page shows",
            out,
        )?;
        let mut countdown = pair::Countdown::new(plan.live);
        cloud::poll_showing(endpoint, clock, &started, &mut |left| {
            countdown.show(out, left)
        })?
    } else {
        show_code(plan, &started, out)?;
        cloud::poll(endpoint, clock, &started)?
    };
    let (enrolled, protocol) = match outcome {
        Outcome::Enrolled(enrolled, protocol) => (*enrolled, protocol),
        Outcome::Denied if paired => {
            pair::refused(out)?;
            return Ok(Code::Usage);
        }
        Outcome::Expired if paired => {
            pair::expired(plan, out)?;
            return Ok(Code::Usage);
        }
        Outcome::Denied => bail!("the sign-in was refused in the browser; nothing was changed"),
        Outcome::Expired => bail!(
            "the code expired before the sign-in was confirmed; nothing was changed. Run \
             `{COMMAND} {}` again",
            plan.org
        ),
    };
    if enrolled.org != plan.org {
        revoke(endpoint, &enrolled, protocol);
        bail!(
            "Cloud enrolled this machine in `{}`, not `{}`; its token is revoked and nothing \
             was changed",
            enrolled.org,
            plan.org
        );
    }
    let key = match org_key::resolve(
        &enrolled,
        plan.key_override.as_ref(),
        plan.system_key.as_deref(),
    ) {
        Ok(key) => key,
        Err(error) => {
            revoke(endpoint, &enrolled, protocol);
            return Err(error);
        }
    };
    if paired {
        let share = analytics(out, ask)?;
        return connect(plan, endpoint, (&enrolled, &key, protocol), &share, out);
    }
    if !privacy(&enrolled, &key, out, ask)? {
        revoke(endpoint, &enrolled, protocol);
        writeln!(
            out,
            "Stopped: nothing was kept; this machine stays local only."
        )?;
        return Ok(Code::Ok);
    }
    let share = analytics(out, ask)?;
    keep(plan, &enrolled, &key, protocol, &share)?;
    ready(plan, &enrolled, &share, out)?;
    Ok(Code::Ok)
}

/// The one question about analytics (ADR-169): sessions, tokens, check time
/// and answers to held calls, each a number, a closed list or a keyed hash.
/// No is the default, as for every group of `share:` (ADR-153): only `y` or
/// `yes` turns them on.
fn analytics(out: &mut Deferred, ask: &Ask) -> Result<Share> {
    let style = Style::detect();
    writeln!(out, "\n  Analytics")?;
    writeln!(
        out,
        "{}\n",
        style.dim("    sessions, tokens per model, check time, answers to held calls; never text")
    )?;
    let answer = ask(out, "Share analytics? [y/N] ")?;
    if !matches!(answer.as_str(), "y" | "yes") {
        return Ok(Share::none());
    }
    let groups = openmoat_protocol::Group::ANALYTICS.map(openmoat_protocol::Group::name);
    Share::parse(groups, false).map_err(anyhow::Error::msg)
}

/// Why the sign-in could not start, with the fix for a workspace Cloud does
/// not have.
fn start_failed(plan: &Plan<'_>, failure: &Failure) -> anyhow::Error {
    let hint = if failure.refused_status() == Some(404) {
        format!(
            ". {} has no workspace `{}`: copy the enrol command from the workspace's \
             console (its address ends in /{}), and for a Cloud of your own add \
             `--api <its API>`",
            plan.api, plan.org, plan.org
        )
    } else {
        String::new()
    };
    anyhow::Error::msg(format!(
        "cannot start the sign-in with {}: {failure}{hint}",
        plan.api
    ))
}

/// Approved on the onboarding page (`--pair`): keep what the browser way
/// keeps, without its question, then accept the sink when `delivery.yaml`
/// held nothing else no one accepted (`enrol/accept.rs`).
fn connect(
    plan: &Plan<'_>,
    endpoint: &dyn CloudEndpoint,
    (enrolled, key, protocol): (&Enrolled, &Found, Version),
    share: &Share,
    out: &mut Deferred,
) -> Result<Code> {
    let pass = if accept::was_accepted(plan.home, plan.current.as_deref()) {
        match accept::gate(plan.home) {
            Ok(pass) => Some(pass),
            Err(error) => {
                revoke(endpoint, enrolled, protocol);
                return Err(error);
            }
        }
    } else {
        None
    };
    let written = keep(plan, enrolled, key, protocol, share)?;
    let sending = match pass {
        Some(pass) => {
            let sends = cloud::sends(share, false);
            let others = accept::accept(plan.home, pass, &written, &sends).context(
                "this machine is enrolled, but its Cloud sink was not accepted; run `openmoat \
                 doctor` to review delivery.yaml",
            )?;
            pair::Sending::Now { others }
        }
        None => pair::Sending::Held,
    };
    pair::connected(plan, &org_name(enrolled), &sending, out)?;
    Ok(Code::Ok)
}

/// Screen 1: the page to open, the code, and the computer's name.
fn show_code(plan: &Plan<'_>, started: &EnrolStarted, out: &mut Deferred) -> Result<()> {
    let address = started.verification_uri.as_str();
    let opened = plan.browser && cloud::open_browser(&started.verification_uri);
    if opened {
        writeln!(out, "Your browser should have opened. If it did not, open:")?;
    } else {
        writeln!(out, "Open this address in a browser on any device:")?;
    }
    // On its own line, whole, so it can be copied.
    writeln!(out, "  {address}\n")?;
    compare(plan, started, "Check that the browser shows", out)?;
    // The browser the system opened may not be the one the person is signed in
    // to OpenMoat with.
    let which = if opened {
        "Use the browser where you are signed in to OpenMoat. If a different browser opened, \
         copy the address there."
    } else {
        "Use the browser where you are signed in to OpenMoat."
    };
    writeln!(out, "\n{}", Style::detect().dim(which))?;
    writeln!(out, "\nWaiting for you to confirm in the browser…\n")?;
    out.flush()?;
    Ok(())
}

/// The code and this computer's name, which the page that approves shows too:
/// a sign-in someone else started shows another code there. `check` begins the
/// sentence that says so.
fn compare(plan: &Plan<'_>, started: &EnrolStarted, check: &str, out: &mut Deferred) -> Result<()> {
    let code = format!("Your code   {}", started.user_code);
    writeln!(out, "{}", Style::detect().bold(&code))?;
    match &plan.name {
        Some(name) => writeln!(out, "{check} the same code and this computer, {name}.")?,
        None => writeln!(out, "{check} the same code.")?,
    }
    Ok(())
}

/// Screen 2: what Cloud receives; the person's yes before anything is kept.
fn privacy(enrolled: &Enrolled, key: &Found, out: &mut Deferred, ask: &Ask) -> Result<bool> {
    let style = Style::detect();
    let signed_in = match &enrolled.account_email {
        Some(email) => format!(
            "✓ Signed in as {email} · organisation {}",
            org_name(enrolled)
        ),
        None => format!("✓ Signed in · organisation {}", org_name(enrolled)),
    };
    writeln!(out, "\n{}\n", style.tint(Mark::Ok, &signed_in))?;
    writeln!(out, "{}\n", style.bold("What Cloud receives"))?;
    let shares = [
        (
            "Metadata only (default)",
            "agent, tool kind, verdict, rule ids, time, keyed hashes",
        ),
        ("Full text: off", "turn on per machine in delivery.yaml"),
        (
            "Agents on this machine",
            "which are installed and how they are protected: config file names, counts, times; \
             no path, no content",
        ),
        (
            "Other protocol extras: off",
            "taint steps, repository and MCP server hashes; opt in per machine",
        ),
    ];
    for (what, detail) in shares {
        writeln!(out, "  {what}")?;
        writeln!(out, "{}\n", style.dim(&format!("    {detail}")))?;
    }
    writeln!(
        out,
        "  {}\n",
        org_key::line(enrolled.key_mode(), &key.source)
    )?;
    // Yes is Enter, `y` or `yes`, as at `openmoat init`; anything else, a typo or a command
    // typed early included, stops, so nothing leaves the machine on an answer that was not
    // a yes.
    let answer = ask(out, "Continue? [Y/n] ")?;
    Ok(matches!(answer.as_str(), "" | "y" | "yes"))
}

/// Keep the token, the key and the record, and write the sink; the
/// `delivery.yaml` written.
fn keep(
    plan: &Plan<'_>,
    enrolled: &Enrolled,
    key: &Found,
    protocol: Version,
    share: &Share,
) -> Result<String> {
    let text = cloud::add_sink_sharing(
        plan.home,
        plan.current.as_deref(),
        &plan.api,
        &plan.org,
        enrolled.machine.as_str(),
        share,
    )?;
    let stored = Stored {
        record: Record {
            org: plan.org.clone(),
            machine: enrolled.machine.clone(),
            api: plan.api.clone(),
            name: plan.name.clone(),
            protocol,
            key_mode: enrolled.key_mode(),
            enrolled_ms: crate::time::now_ms(),
        },
        token: enrolled.token.clone(),
    };
    stored.save(&plan.home.delivery_dir(), &key.hex)?;
    home::write_private(&plan.home.delivery_config_path(), text.as_bytes())?;
    Ok(text)
}

/// Screen 3: what was set up, and how to start.
fn ready(plan: &Plan<'_>, enrolled: &Enrolled, share: &Share, out: &mut Deferred) -> Result<()> {
    let who = plan
        .name
        .as_ref()
        .map_or("This machine", MachineName::as_str);
    let name = org_name(enrolled);
    let style = Style::detect();
    let enrolled_line = format!("✓ {who} is enrolled in {name}");
    writeln!(out, "\n{}\n", style.tint(Mark::Ok, &enrolled_line))?;
    if enrolled.org_name.is_some() {
        writeln!(out, "  Organisation    {name} ({})", plan.org)?;
    } else {
        writeln!(out, "  Organisation    {name}")?;
    }
    writeln!(out, "  Sends           {}", cloud::sends(share, false))?;
    writeln!(out, "  Approvals       answered on this machine, as before")?;
    writeln!(out, "  Stop any time   openmoat cloud leave\n")?;
    writeln!(
        out,
        "{}",
        style.bold("Run `openmoat doctor --accept` to start sending.")
    )?;
    writeln!(
        out,
        "{}",
        style.tint(
            Mark::Attention,
            "Until you do, agents' calls are blocked: delivery.yaml changed, and OpenMoat holds \
             every call until a person accepts it."
        )
    )?;
    Ok(())
}

/// Tell Cloud to revoke the token it just issued; best effort.
fn revoke(endpoint: &dyn CloudEndpoint, enrolled: &Enrolled, protocol: Version) {
    if !Share::none().sends::<MachineLeave>(protocol) {
        return;
    }
    let leave = MachineLeave {
        v: CURRENT,
        machine: enrolled.machine.clone(),
        ts_ms: crate::time::now_ms(),
    };
    let _ = endpoint.leave(&enrolled.token, &leave);
}

/// The organisation's name as Cloud gives it (`Acme Labs`), cleaned for the
/// terminal; its short name when Cloud gives none.
fn org_name(enrolled: &Enrolled) -> String {
    enrolled.org_name.as_ref().map_or_else(
        || enrolled.org.to_string(),
        |name| crate::render::clean(name.as_str()).into_owned(),
    )
}

/// `path`'s text, `None` when there is no file.
pub(super) fn read_optional(path: &Path) -> Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
    }
}
