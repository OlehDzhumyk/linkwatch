//! linkwatch: per-second network path monitor for Linux.
//! See README.md and docs/CONTRACTS.md.

// The binary only parses arguments and wires the crates (ADR 0007): the commands are in `cli/`,
// every rule is in a library crate.
mod cli;
#[cfg(test)]
mod compat_tests;
mod config_cmd;
mod journal_log;

use lw_check as check;
use lw_run as run;
use lw_support_report as support_report;

use clap::{Parser, Subcommand};
use cli::service_config::{self, Given, Need, Service};
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "linkwatch", version, about = "Find out where a network connection breaks: Wi-Fi, router, line or internet.")]
struct Cli {
    /// Config file (TOML). Default: the file of the service, /etc/linkwatch/linkwatch.toml, when it
    /// exists; else the built-in defaults.
    #[arg(short, long, global = true, env = "LINKWATCH_CONFIG")]
    config: Option<PathBuf>,
    /// Override data_dir from the config.
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Run the monitor until stopped (SIGTERM/SIGINT).
    Run {
        /// Observation point id from the site file, e.g. B1/F2/R3.
        #[arg(long)]
        point: Option<String>,
        /// Free-text label for this session.
        #[arg(long)]
        label: Option<String>,
        /// Start a new session even if an unfinished one with the same point exists.
        #[arg(long)]
        new_session: bool,
        /// Do not start the web UI.
        #[arg(long)]
        no_web: bool,
    },
    /// Check permissions, interfaces and settings before a run.
    Check {
        /// Also run about 10 s of active self-tests: timer jitter, loopback RTT, CPU/IO
        /// pressure, and proof that replies arrive on the interface that sent the probe.
        #[arg(long)]
        deep: bool,
        /// Output language: en or uk.
        #[arg(long, value_enum, default_value_t = support_report::SupportLang::En)]
        lang: support_report::SupportLang,
        /// Send one test push with the `[alerts]` settings and print `sent: <HTTP status>` or
        /// `failed: <reason>`. It runs no check. The exit code is 1 when the push fails.
        #[arg(long)]
        alert_test: bool,
    },
    /// Print the effective configuration as TOML. Secret values (web token, alert token and URL,
    /// NVD key) are shown as "<hidden>".
    Config {
        /// Print the secret values too.
        #[arg(long)]
        show_secrets: bool,
    },
    /// Measure the idle baseline of this device and its paths (gateway RTT, loss, NIC errors,
    /// timer jitter) and write it to <data_dir>/calibration.json (informational: not yet used by analyze/compare).
    Calibrate {
        /// Duration of the baseline in seconds (at least 5).
        #[arg(long, default_value_t = 60)]
        seconds: u64,
    },
    /// List recorded sessions.
    Sessions,
    /// Incident report for a session: outages and their cause, micro-drops, hourly profile,
    /// anomalies, patterns. Markdown by default.
    Analyze {
        /// Session directory or session id (under data_dir). Default: the newest session.
        session: Option<String>,
        /// Cable-modem DOCSIS event log copied from the router web UI, to match with outages.
        #[arg(long)]
        router_log: Option<PathBuf>,
        /// Print JSON instead of Markdown.
        #[arg(long)]
        json: bool,
        /// Recompute the path state of every sample with the current classifier instead of
        /// using the state recorded at the time.
        #[arg(long)]
        reclassify: bool,
    },
    /// Compare multiple sessions (different rooms/points, or 2.4 vs 5 GHz runs).
    Compare {
        /// Session directories or ids under data_dir (at least 2).
        #[arg(required = true, num_args = 2..)]
        sessions: Vec<String>,
        /// Maximum clock difference in seconds for matching concurrent incidents.
        #[arg(long, default_value_t = 2.0)]
        tolerance_s: f64,
        /// Print JSON instead of Markdown.
        #[arg(long)]
        json: bool,
        /// Recompute the path state of every sample with the current classifier instead of
        /// using the state recorded at the time.
        #[arg(long)]
        reclassify: bool,
    },
    /// The web UI on this device.
    Web {
        #[command(subcommand)]
        cmd: WebCmd,
    },
    /// Build a tailored, redacted support or landlord report pack from one or more sessions.
    SupportReport {
        /// Session directories or ids under data_dir (default: newest session).
        sessions: Vec<String>,
        /// Target recipient: isp, landlord, or admin.
        #[arg(long, value_enum, default_value_t = support_report::Audience::Isp)]
        audience: support_report::Audience,
        /// Output language: en or uk.
        #[arg(long, value_enum, default_value_t = support_report::SupportLang::En)]
        lang: support_report::SupportLang,
        /// What the report hides. Without it: strict for isp and landlord, standard for admin.
        /// strict hides IP addresses, Wi-Fi names, the name of the computer and the names of the
        /// points. standard shows them. none hides only file paths and secrets.
        #[arg(long, value_enum)]
        redact: Option<support_report::RedactionLevel>,
        /// Output format: text (<= 2000 chars), md, html, or json.
        #[arg(long, value_enum, default_value_t = support_report::SupportFormat::Text)]
        format: support_report::SupportFormat,
        /// Cable-modem DOCSIS event log to match with outages.
        #[arg(long)]
        router_log: Option<PathBuf>,
        /// Maximum clock difference in seconds when comparing multiple sessions.
        #[arg(long, default_value_t = 2.0)]
        tolerance_s: f64,
        /// Recompute the path state of every sample with the current classifier instead of
        /// using the state recorded at the time.
        #[arg(long)]
        reclassify: bool,
        /// The evidence time line also lists samples (time, path, state) and events (time, type).
        #[arg(long)]
        evidence: bool,
    },
    /// Show or set the evidence level: basic (default), diagnose (journal; run with sudo, then
    /// restart), or deep (faster Wi-Fi and host samples for a limited time; no restart).
    Level {
        /// basic, diagnose or deep. Without it: show the level in force.
        #[arg(value_enum)]
        level: Option<cli::level::LevelArg>,
        /// Hours of deep, 1 to 72.
        #[arg(long, default_value_t = lw_config::evidence::limits::DEEP_DEFAULT_HOURS)]
        hours: u32,
        /// End deep now: the configured level returns.
        #[arg(long)]
        off: bool,
    },
    /// Show the incident evidence bundles of a session (default: the newest), or one bundle by key.
    Evidence {
        /// A session dir or id under data_dir; or a bundle key of the newest session.
        session: Option<String>,
        /// The bundle key, for example outage-20260301T120000Z.
        key: Option<String>,
        /// Output format: text or json.
        #[arg(long, value_enum, default_value_t = cli::evidence::Format::Text)]
        format: cli::evidence::Format,
    },
    /// Mark "bad now": the running service records the time and keeps the evidence around it.
    Mark {
        /// A short note, at most 200 characters; only the admin pack shows it.
        #[arg(long)]
        note: Option<String>,
        /// The problem started this many seconds ago (0 to 3600).
        #[arg(long, default_value_t = 0)]
        ago: u32,
    },
}

#[derive(Subcommand)]
enum WebCmd {
    /// Sign in the browser on this computer: print a link that works once, for 60 seconds (run with
    /// sudo). The command starts no browser.
    Open,
    /// Show the web token and the addresses to open (run with sudo); --new replaces the token.
    Token {
        /// Replace the token: every device signs in again. The service uses it within 2 s.
        #[arg(long)]
        new: bool,
        /// Do not ask before the new token file opens the UI to the home network or replaces a
        /// file that this version cannot read.
        #[arg(long)]
        yes: bool,
        /// Also show a QR code of the sign-in address with the token, for a phone camera.
        #[arg(long)]
        qr: bool,
        /// Print nothing on success (for the package install). Errors still go to stderr.
        #[arg(long)]
        quiet: bool,
    },
    /// Approve a browser whose sign-in page shows <code> (full access, or --view; run with sudo).
    /// Without a code: list the browsers that wait for approval.
    Approve {
        /// The code on the sign-in page of the new browser, for example k7mq-2xfp.
        code: Option<String>,
        /// View-only access: the browser reads the UI and cannot control or approve.
        #[arg(long, requires = "code")]
        view: bool,
        /// The name of a view-only browser (default guest-<first 4 of the code>); 1 to 32 of a-z 0-9 -.
        #[arg(long, requires = "view")]
        name: Option<String>,
    },
    /// End the access of one device by name, or of all other devices (run with sudo). The view-only
    /// devices that it approved end too.
    Revoke {
        /// The name of the device (sudo linkwatch web devices lists them).
        #[arg(required_unless_present = "all", conflicts_with = "all")]
        name: Option<String>,
        /// End every device and every older sign-in, but not the browsers on this computer (`web open`).
        /// They end too when the key file is not valid.
        #[arg(long)]
        all: bool,
    },
    /// Show the home network and if this computer is at home (run with sudo). `on`, `off` and `everyone` change it.
    Home {
        #[command(subcommand)]
        cmd: Option<HomeCmd>,
    },
    /// List every device that is signed in (run with sudo).
    Devices,
    /// List the guests with view-only access (run with sudo).
    Guests,
}

#[derive(Subcommand)]
enum HomeCmd {
    /// Make the network of now your home, or confirm a new router. Shows the network and asks for `yes`.
    On {
        /// Do not ask.
        #[arg(long)]
        yes: bool,
    },
    /// Turn home mode off. It does not ask.
    Off {
        /// Accepted for scripts; there is no question.
        #[arg(long)]
        yes: bool,
    },
    /// Give every device on the home network full access without a sign-in, or stop it.
    Everyone {
        #[command(subcommand)]
        cmd: EveryoneCmd,
    },
}

#[derive(Subcommand)]
enum EveryoneCmd {
    /// Turn it on. Shows the home network and who gets in, and asks for `yes`.
    On {
        /// Do not ask.
        #[arg(long)]
        yes: bool,
    },
    /// Turn it off. It does not ask.
    Off {
        /// Accepted for scripts; there is no question.
        #[arg(long)]
        yes: bool,
    },
}

impl Cmd {
    /// What the command takes from the configuration (task 0758).
    fn need(&self) -> Need<'_> {
        match self {
            Self::Sessions => Need::Sessions(Vec::new()),
            // The key of `evidence` is no session.
            Self::Analyze { session, .. } | Self::Evidence { session, .. } => Need::Sessions(session.as_deref().into_iter().collect()),
            Self::Compare { sessions, .. } | Self::SupportReport { sessions, .. } => {
                Need::Sessions(sessions.iter().map(String::as_str).collect())
            }
            Self::Run { .. }
            | Self::Check { .. }
            | Self::Config { .. }
            | Self::Calibrate { .. }
            | Self::Web { .. }
            | Self::Level { .. }
            | Self::Mark { .. } => Need::Settings,
        }
    }
}

impl HomeCmd {
    fn action(&self) -> cli::web_home::Action {
        use cli::web_home::Action;
        match *self {
            Self::On { yes } => Action::On { yes },
            Self::Off { .. } => Action::Off,
            Self::Everyone { cmd: EveryoneCmd::On { yes } } => Action::EveryoneOn { yes },
            Self::Everyone { cmd: EveryoneCmd::Off { .. } } => Action::EveryoneOff,
        }
    }
}

/// Under journald: a `<N>` level prefix, no colour codes, no time (the journal stamps lines).
fn init_logging() {
    use tracing_subscriber::util::SubscriberInitExt;
    let filter = tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into());
    journal_log::logger(journal_log::under_journald(), filter, std::io::stdout).init();
}

/// How long the end of the process waits for blocking work that no command waits for (a gzip or an
/// evidence bundle that a stop left behind). Without a limit the process waits until systemd kills it.
/// Each such file is written to a temporary name first, so an end in the middle leaves no half file.
const EXIT_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

/// The configuration of the command and its file. `run` says on its first line (`out`) which file it
/// uses, also when the file is not valid.
fn configure(cli: &Cli, service: &Service, out: &mut dyn Write, err: &mut dyn Write) -> anyhow::Result<(lw_config::Config, PathBuf)> {
    let given = Given { config: cli.config.as_deref(), data_dir: cli.data_dir.as_deref() };
    let source = service_config::find(&given, service, &cli.cmd.need())?;
    if matches!(cli.cmd, Cmd::Run { .. }) {
        let _ = writeln!(out, "{}", source.line());
    }
    if let Some(note) = source.note() {
        let _ = writeln!(err, "{note}");
    }
    Ok((source.load(&given, service)?, source.file().to_path_buf()))
}

fn main() -> ExitCode {
    init_logging();
    run::install_panic_hook();
    let cli = Cli::parse();
    let (cfg, file) = match configure(&cli, &Service::installed(), &mut std::io::stdout(), &mut std::io::stderr()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e:#}");
            return ExitCode::from(2);
        }
    };
    let rt = match tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: cannot start runtime: {e}");
            return ExitCode::FAILURE;
        }
    };
    let res = rt.block_on(dispatch(cfg, cli.cmd, &file));
    rt.shutdown_timeout(EXIT_WAIT);
    match res {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}

/// Runs one command; `file` is the config file that `level` edits. `Ok(false)` is a failed check:
/// exit code 1 without an error text.
async fn dispatch(cfg: lw_config::Config, cmd: Cmd, file: &std::path::Path) -> anyhow::Result<bool> {
    match cmd {
        Cmd::Run { point, label, new_session, no_web } => {
            run::require_observer()?; // before the start check: no OS without an observer records
            // Beside the measurement, never before it: the run does not wait for the start check.
            let start_check = cli::start_check::spawn(&cfg);
            // ADR 0013 D6: the run builds the daily summaries with the session service (every mode).
            run::install_daily_builder(run::DailyBuilder {
                missing: lw_session::daily::missing,
                build: lw_session::daily::build_and_write,
            });
            // Task 0427 part a2: the summary job fills the report parts and names the `report` triggers.
            run::install_evidence_hook(run::EvidenceHook {
                late: lw_session::evidence::report_part::late_jobs,
                after: lw_session::evidence::report_part::after_summary,
            });
            // Task 0429: the opt-in digest reads the statistics of the session service.
            run::install_digest_builder(run::DigestBuilder {
                summarized: lw_session::stats::summarized,
                text: |dir, period, end, lang| {
                    let t = lw_session::stats::digest_text(dir, period == run::DigestPeriod::Week, end, lang);
                    (t.title, t.body)
                },
            });
            let frontend = (cfg.web.enabled && !no_web).then(|| cli::wire::web_frontend_with(&cfg, Some(start_check.web)));
            // Task 0461: the level of each finished start check; the run records it (lw-run imports no lw-check).
            // Task 0481 f2: a session that a network change opens asks for a check of its own.
            let (readiness, new_check) = (Some(start_check.readiness), Some(start_check.new_check));
            run::run(cfg, run::RunOpts { point, label, new_session, readiness, new_check }, frontend).await.map(|_| true)
        }
        Cmd::Check { alert_test: true, .. } => Ok(cli::alert_test::run(&cfg).await),
        Cmd::Check { deep, lang, alert_test: false } => {
            let mut lines = check::check_lines(&cfg, lw_web::owner_fingerprint).await;
            if deep {
                lines.extend(check::deep(&run::resolve_ifaces(&cfg), cfg.targets.gateway).await);
            }
            let lang = match lang {
                support_report::SupportLang::En => check::Lang::En,
                support_report::SupportLang::Uk => check::Lang::Uk,
            };
            Ok(check::print_check(&lines, &cfg, lang))
        }
        Cmd::Config { show_secrets } => {
            println!("{}", config_cmd::render(&cfg, show_secrets));
            Ok(true)
        }
        Cmd::Analyze { session, router_log, json, reclassify } => cli::reports::analyze(&cfg, session, router_log, json, reclassify),
        Cmd::Compare { sessions, tolerance_s, json, reclassify } => cli::reports::compare(&cfg, sessions, tolerance_s, json, reclassify),
        Cmd::SupportReport { sessions, audience, lang, redact, format, router_log, tolerance_s, reclassify, evidence } => {
            let evidence = support_report::PackEvidence { lines: evidence, views: Vec::new() };
            let opts = support_report::SupportOpts { audience, lang, redaction: redact, tolerance_s: tolerance_s.max(0.0), evidence };
            cli::reports::support_report(&cfg, sessions, &opts, format, router_log, reclassify)
        }
        Cmd::Calibrate { seconds } => cli::calibrate::run(&cfg, seconds).await,
        Cmd::Web { cmd } => web(&cfg, cmd),
        Cmd::Level { level, hours, off } => cli::level::main(&cfg, file, &cli::level::Opts { level, hours, off }),
        Cmd::Evidence { session, key, format } => cli::evidence::main(&cfg, session, key, format),
        Cmd::Mark { note, ago } => cli::mark::main(&cfg.data_dir, cli::mark::Opts { note, ago_s: ago }),
        Cmd::Sessions => cli::reports::sessions(&cfg),
    }
}

/// The `web` commands.
fn web(cfg: &lw_config::Config, cmd: WebCmd) -> anyhow::Result<bool> {
    use cli::{web_approve, web_guests, web_home, web_open, web_token};
    match cmd {
        WebCmd::Token { new, yes, qr, quiet } => web_token::main(cfg, &web_token::Opts { new, yes, qr, quiet }),
        WebCmd::Open => web_open::main(cfg),
        WebCmd::Approve { code, view, name } => {
            let kind = if view { web_approve::Kind::View(name.as_deref()) } else { web_approve::Kind::Full };
            web_approve::main(cfg, code.as_deref(), &kind)
        }
        WebCmd::Revoke { name, all } => {
            let which = match name.as_deref() {
                Some(n) if !all => web_guests::Revoke::Name(n),
                _ => web_guests::Revoke::All,
            };
            web_guests::revoke_main(cfg, &which)
        }
        WebCmd::Home { cmd } => web_home::main(cfg, &cmd.map_or(web_home::Action::Show, |c| c.action())),
        WebCmd::Devices => web_guests::list_main(cfg, web_guests::Show::All),
        WebCmd::Guests => web_guests::list_main(cfg, web_guests::Show::Guests),
    }
}
