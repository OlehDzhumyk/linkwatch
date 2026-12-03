//! linkwatch: per-second network path monitor for Linux.
//! See README.md and docs/CONTRACTS.md.

mod support_report;
mod web;

// The shared types live in crates/lw-model, the configuration in crates/lw-config, the pure
// core in crates/lw-core, the sensing adapters in crates/lw-sense and the store in lw-store (ADR 0007);
// `crate::model::..`, `crate::config::..`, `crate::analyze::..` (and classify, compare, verdict),
// `crate::link::..` (and host, lan, probe, wifi) and `crate::msg!` keep their paths.
use lw_check as check;
use lw_config as config;
use lw_core::{analyze, compare, verdict};
use lw_live as live;
use lw_live::agg;
use lw_model as model;
#[cfg(test)]
use lw_model::msg;
use lw_router as router;
use lw_run as run;
use lw_run::control;
use lw_session as session;
use lw_site as site;
use lw_store as store;

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "linkwatch", version, about = "Find out where a network connection breaks: Wi-Fi, router, line or internet.")]
struct Cli {
    /// Config file (TOML). Defaults apply when omitted.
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
    },
    /// Print the effective configuration as TOML.
    Config,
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
    /// Build a tailored, redacted support or landlord report pack from one or more sessions.
    SupportReport {
        /// Session directories or ids under data_dir (default: newest session).
        sessions: Vec<String>,
        /// Target recipient: isp, landlord, or admin.
        #[arg(long, value_enum, default_value_t = support_report::SupportAudience::Isp)]
        audience: support_report::SupportAudience,
        /// Output language: en or uk.
        #[arg(long, value_enum, default_value_t = support_report::SupportLang::En)]
        lang: support_report::SupportLang,
        /// Redaction level: standard, strict, or none.
        #[arg(long, value_enum, default_value_t = support_report::RedactionLevel::Standard)]
        redact: support_report::RedactionLevel,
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
    },
}

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .with_target(false)
        .init();
    let cli = Cli::parse();
    let mut cfg = match config::Config::load(cli.config.as_deref()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e:#}");
            return ExitCode::from(2);
        }
    };
    if let Some(d) = cli.data_dir {
        cfg.data_dir = d;
    }
    let rt = match tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: cannot start runtime: {e}");
            return ExitCode::FAILURE;
        }
    };
    let res = rt.block_on(async move {
        match cli.cmd {
            Cmd::Run { point, label, new_session, no_web } => {
                let frontend = (cfg.web.enabled && !no_web).then(|| web_frontend(&cfg));
                run::run(cfg, run::RunOpts { point, label, new_session }, frontend).await.map(|_| true)
            }
            Cmd::Check { deep } => {
                let mut items = check::check(&cfg).await;
                if deep {
                    items.extend(check::deep(&run::resolve_ifaces(&cfg), cfg.targets.gateway).await);
                }
                let ok = check::print(&items);
                check::readiness::print(&check::readiness::assess(&items, &cfg));
                Ok(ok)
            }
            Cmd::Config => {
                println!("{}", toml::to_string_pretty(&cfg).unwrap_or_default());
                Ok(true)
            }
            Cmd::Analyze { session, router_log, json, reclassify } => analyze_cmd(&cfg, session, router_log, json, reclassify),
            Cmd::Compare { sessions, tolerance_s, json, reclassify } => compare_cmd(&cfg, sessions, tolerance_s, json, reclassify),
            Cmd::SupportReport { sessions, audience, lang, redact, format, router_log, tolerance_s, reclassify } => {
                support_report_cmd(&cfg, sessions, audience, lang, redact, format, router_log, tolerance_s, reclassify)
            }
            Cmd::Calibrate { seconds } => {
                let ifaces = run::resolve_ifaces(&cfg);
                eprintln!("calibrating for {seconds} s: keep this device and the network idle ...");
                let c = check::calibrate(&ifaces, cfg.targets.gateway, seconds).await;
                let ok = check::print(&check::calibration_items(&c));
                let path = cfg.data_dir.join("calibration.json");
                match serde_json::to_vec_pretty(&c)
                    .map_err(anyhow::Error::from)
                    .and_then(|j| std::fs::write(&path, j).map_err(anyhow::Error::from))
                {
                    Ok(()) => println!("written: {}", path.display()),
                    Err(e) => eprintln!("could not write {}: {e:#}", path.display()),
                }
                println!("informational: not yet used by analyze/compare");
                Ok(ok)
            }
            Cmd::Sessions => {
                for (dir, m) in store::read::sessions(&cfg.data_dir) {
                    let done = if dir.join("summary.json").exists() { "done" } else { "open" };
                    println!("{}  {}  {}  {}", m.started.format("%Y-%m-%d %H:%M"), done, m.point.as_deref().unwrap_or("-"), dir.display());
                }
                Ok(true)
            }
        }
    });
    match res {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}

fn analyze_cmd(
    cfg: &config::Config,
    session: Option<String>,
    router_log: Option<PathBuf>,
    json: bool,
    reclassify: bool,
) -> anyhow::Result<bool> {
    let dir = match session {
        Some(s) if std::path::Path::new(&s).is_dir() => PathBuf::from(s),
        Some(s) => cfg.data_dir.join(s),
        None => store::read::sessions(&cfg.data_dir)
            .into_iter()
            .max_by_key(|(_, m)| m.started)
            .map(|(d, _)| d)
            .ok_or_else(|| anyhow::anyhow!("no sessions in {}", cfg.data_dir.display()))?,
    };
    anyhow::ensure!(dir.is_dir(), "session not found: {}", dir.display());
    let router_log = match router_log {
        Some(p) => {
            let meta: Option<model::SessionMeta> = store::read::read_json_file(&dir.join(store::META_FILE));
            let tz = analyze::session_tz(meta.as_ref());
            analyze::parse_router_log(&std::fs::read_to_string(&p).map_err(|e| anyhow::anyhow!("{}: {e}", p.display()))?, tz)
        }
        None => vec![],
    };
    let rep = crate::session::load(&dir, &crate::session::LoadOpts { reclassify, router_log, max_lines: None })?.report;
    print!("{}", analysis_text(&rep, json)?);
    Ok(true)
}

/// What `analyze` prints for a report: Markdown, or JSON with `json`.
fn analysis_text(rep: &analyze::Report, json: bool) -> anyhow::Result<String> {
    Ok(if json { serde_json::to_string_pretty(&analyze::with_headline(rep))? + "\n" } else { analyze::to_markdown(rep) })
}

fn compare_cmd(cfg: &config::Config, sessions: Vec<String>, tolerance_s: f64, json: bool, reclassify: bool) -> anyhow::Result<bool> {
    let mut views = Vec::with_capacity(sessions.len());
    for s in sessions {
        let dir = if std::path::Path::new(&s).is_dir() { PathBuf::from(&s) } else { cfg.data_dir.join(&s) };
        views.push(session::load(&dir, &session::LoadOpts { reclassify, ..Default::default() })?);
    }
    let rep = compare::compare(views, &compare::CompareOpts { tolerance_s: tolerance_s.max(0.0) });
    if json {
        println!("{}", serde_json::to_string_pretty(&rep)?);
    } else {
        print!("{}", compare::to_markdown(&rep));
    }
    Ok(true)
}

#[expect(clippy::too_many_arguments, reason = "one parameter per CLI option of support-report")]
fn support_report_cmd(
    cfg: &config::Config,
    sessions: Vec<String>,
    audience: support_report::SupportAudience,
    lang: support_report::SupportLang,
    redact: support_report::RedactionLevel,
    format: support_report::SupportFormat,
    router_log: Option<PathBuf>,
    tolerance_s: f64,
    reclassify: bool,
) -> anyhow::Result<bool> {
    anyhow::ensure!(sessions.len() <= 8, "at most 8 sessions supported");
    let dirs: Vec<PathBuf> = if sessions.is_empty() {
        let newest = store::read::sessions(&cfg.data_dir)
            .into_iter()
            .max_by_key(|(_, m)| m.started)
            .map(|(d, _)| d)
            .ok_or_else(|| anyhow::anyhow!("no sessions in {}", cfg.data_dir.display()))?;
        vec![newest]
    } else {
        sessions.into_iter().map(|s| if std::path::Path::new(&s).is_dir() { PathBuf::from(s) } else { cfg.data_dir.join(s) }).collect()
    };
    let mut views = Vec::with_capacity(dirs.len());
    for d in dirs {
        views.push(session::load(&d, &session::LoadOpts { reclassify, ..Default::default() })?);
    }
    let site = cfg.site.file.as_ref().and_then(|p| site::Site::load(p).ok());
    let router_lines = match router_log {
        Some(p) => {
            let tz = analyze::session_tz(views.first().and_then(|v| v.meta.as_ref()));
            analyze::parse_router_log(&std::fs::read_to_string(&p).map_err(|e| anyhow::anyhow!("{}: {e}", p.display()))?, tz)
        }
        None => vec![],
    };
    let pack = support_report::build_pack(
        &support_report::SupportInput { sessions: &views, site: site.as_ref(), router_audit: None, cve: None, router_log: &router_lines },
        &support_report::SupportOpts { audience, lang, redaction: redact, tolerance_s: tolerance_s.max(0.0) },
    );
    match format {
        support_report::SupportFormat::Text => println!("{}", pack.short_text),
        support_report::SupportFormat::Md => print!("{}", support_report::render_markdown(&pack)),
        support_report::SupportFormat::Html => print!("{}", support_report::render_html(&pack)),
        support_report::SupportFormat::Json => println!("{}", serde_json::to_string_pretty(&pack)?),
    }
    Ok(true)
}

/// The web UI as the frontend of `run`: the binary wires the two, so `run` imports no surface.
/// A port conflict must not stop monitoring: the error is logged and the monitor goes on.
fn web_frontend(cfg: &config::Config) -> run::StartFrontend {
    let (listen, token) = (cfg.web.listen, cfg.web.token.clone());
    let router_opts = web::WebRouterOpts {
        upnp_url: cfg.router.upnp_url.clone(),
        nvd_api_key: cfg.router.nvd_api_key.clone(),
        open_view: cfg.web.view == config::ViewAccess::Open,
    };
    Box::new(move |f: run::Frontend| {
        tokio::spawn(async move {
            let mut stop_rx = f.stop;
            let stop = async move {
                let _ = stop_rx.wait_for(|v| *v).await;
            };
            if let Err(e) = web::serve_with_router(listen, f.live, f.data_dir, f.site, token, Some(f.control), router_opts, stop).await {
                tracing::error!("web UI not available: {e:#}");
            }
        })
    })
}
