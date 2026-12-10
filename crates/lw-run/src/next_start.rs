//! The start rule as `linkwatch check` asks it ([`next_start`]), and the site and the start
//! parameters that a start reads.

use super::*;

/// What the next start of [`run`] does with the newest session (`linkwatch check`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NextStart {
    /// There is no session: the start opens the first one.
    First,
    /// The data folder is there, but this user cannot read it.
    Unreadable(std::io::ErrorKind),
    /// The start continues session `id`. `compared`: a path was found on the same network.
    Continues { id: String, compared: bool },
    /// A new session, because `iface` is on another network than session `previous`.
    OtherNetwork { previous: String, iface: String, step: TargetStep },
    /// A new session for another reason: age, point, label, note or measurement settings.
    NewSession { previous: String },
}

/// The answer of the start rule for a start now, with no command line option. `targets` is the
/// network of each path now ([`read_targets`]).
pub fn next_start(cfg: &Config, targets: &[PathTarget]) -> NextStart {
    match std::fs::read_dir(&cfg.data_dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return NextStart::Unreadable(e.kind()),
        _ => {}
    }
    let mut sessions = store::read::sessions(&cfg.data_dir);
    sessions.sort_by_key(|s| std::cmp::Reverse(s.1.started));
    let Some((_, newest)) = sessions.first() else { return NextStart::First };
    let (params, _) = start_params(cfg, &RunOpts::default(), load_site(cfg).as_deref());
    let choice = choose_session(&cfg.data_dir, &params, false, &config_json(cfg), targets);
    let previous = newest.session.clone();
    if choice.started.is_some() {
        let same = |a: &PathTarget| targets.iter().any(|b| a.iface == b.iface && matches!(same_target(a, b), TargetMatch::Same(_)));
        return NextStart::Continues { id: choice.id, compared: newest.targets.iter().any(same) };
    }
    match first_difference(&newest.targets, targets).filter(|_| choice.network_note.is_some()) {
        Some((iface, step)) => NextStart::OtherNetwork { previous, iface: iface.into(), step },
        None => NextStart::NewSession { previous },
    }
}

/// The optional site model. A broken site file must never stop the measurements: the error is
/// logged and the monitor runs without the map (points are then free text).
pub(crate) fn load_site(cfg: &Config) -> Option<Arc<site::Site>> {
    let path = cfg.site.file.as_ref()?;
    match site::Site::load(path) {
        Ok(s) => Some(Arc::new(s)),
        Err(e) => {
            // The error names the file: do not name it a second time.
            error!("the site map is not used: {e:#}");
            None
        }
    }
}

/// The point, label and note of a start: command line > control.json (the last choice made in the
/// web UI) > [site] in the config.
pub(crate) fn start_params(cfg: &Config, opts: &RunOpts, site: Option<&site::Site>) -> (SessionRequest, control::Source) {
    let cli = SessionRequest { point: opts.point.clone(), label: opts.label.clone(), note: None };
    let from_config = SessionRequest { point: cfg.site.point.clone(), label: cfg.site.label.clone(), note: None };
    control::initial(&cli, control::load(&cfg.data_dir), &from_config, site)
}
