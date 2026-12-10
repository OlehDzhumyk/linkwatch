//! System tab: the evidence level (task 0431, docs/design/evidence-levels.md §4.5 and §5):
//! `GET /api/level` and `POST /api/level`. The web cannot write as root: it shows the command for
//! `diagnose`, and it sets and ends `deep` (the runtime file in the data dir) for the owner only.

use super::auth::{ControlAccess, ControlOff, NO_TOKEN, control_access, control_off, require_post_auth};
use super::{ApiError, ApiResult, blocking, json_body};
use crate::model::{EvidenceLevel, LevelSource};
use crate::{AppState, Role};
use axum::Extension;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use chrono::{DateTime, Utc};
use lw_run::level_task::{self, RuntimeFile, SetBy, level_limits};
use serde::{Deserialize, Serialize};

/// Largest accepted request body of `POST /api/level` (design §5 rule 1).
pub(crate) const LEVEL_BODY_LIMIT: usize = 256;

/// `GET /api/level`: the level in force, the end of `deep`, the sources not met, and the commands.
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct LevelResponse {
    /// The level in force: the last `evidence_level` event of the running session. None: not recorded.
    pub level: Option<EvidenceLevel>,
    /// The config key of the running session (`basic` or `diagnose`). None: not recorded.
    pub configured: Option<EvidenceLevel>,
    /// The end of `deep` in force.
    pub until: Option<DateTime<Utc>>,
    /// The sources of the level that the run could not open ("set, not met").
    pub not_met: Vec<LevelSource>,
    /// The end of the `deep` request in the data dir; the run reads it within 10 s.
    pub asked_until: Option<DateTime<Utc>>,
    /// The commands to copy: set `diagnose`, go back to `basic`, then restart.
    pub command_diagnose: String,
    pub command_basic: String,
    pub command_restart: String,
    pub default_hours: u32,
    pub max_hours: u32,
    /// This client may set and end `deep` (the owner).
    pub can_set: bool,
    pub access: ControlAccess,
    /// The next step after blinded incidents (task 0432), the item of `check` and the run. None: none due.
    pub escalation: Option<super::escalate::EscalationView>,
}

/// `POST /api/level`: `{"hours": N}` sets `deep` for N hours, `{"off": true}` ends it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LevelRequest {
    hours: Option<u32>,
    off: Option<bool>,
}

pub(super) async fn level_get(State(st): State<AppState>, Extension(role): Extension<Role>) -> ApiResult {
    response(&st, role).await
}

/// Why this client may not set `deep`. A process without the run control may still write the file.
fn refused(st: &AppState, role: Role) -> Option<ControlOff> {
    control_off(st, role).filter(|o| *o != ControlOff::Unavailable)
}

async fn response(st: &AppState, role: Role) -> ApiResult {
    let data_dir = st.data_dir.clone();
    let session = st.live.read(|s| s.session.as_ref().map(|m| (m.session.clone(), m.config.clone())));
    let now = Utc::now();
    let (last, text, escalation) = blocking(st, move || {
        let last = session.as_ref().and_then(|(id, _)| level_task::last_level_event_kept(&data_dir.join(id)));
        let escalation = super::escalate::item(session.as_ref().map(|(_, c)| c), &data_dir, now);
        (last, level_task::read_runtime(&data_dir), escalation)
    })
    .await?;
    let asked_until = match level_task::effective_level(EvidenceLevel::Basic, text.as_deref(), now) {
        (EvidenceLevel::Deep, until) => until,
        _ => None,
    };
    Ok(json_body(&LevelResponse {
        level: last.as_ref().map(|e| e.level),
        configured: last.as_ref().map(|e| e.configured),
        until: last.as_ref().and_then(|e| e.until),
        not_met: last.map(|e| e.not_met).unwrap_or_default(),
        asked_until,
        command_diagnose: "sudo linkwatch level diagnose".into(),
        command_basic: "sudo linkwatch level basic".into(),
        command_restart: level_task::RESTART_LINE.into(),
        default_hours: level_limits::DEEP_DEFAULT_HOURS,
        max_hours: level_limits::DEEP_MAX_HOURS,
        can_set: refused(st, role).is_none(),
        access: control_access(st, role),
        escalation,
    }))
}

/// Sets or ends `deep`. Needs the owner (a guest never reaches here: the guard refuses its POST;
/// open view gives no POST), JSON and the same origin.
pub(super) async fn level_post(
    State(st): State<AppState>,
    Extension(role): Extension<Role>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult {
    if let Some(r) = refused(&st, role) {
        return Err(ApiError(StatusCode::FORBIDDEN, r.reason().into()));
    }
    require_post_auth(&st, &headers, NO_TOKEN)?;
    let bad = |e: String| ApiError(StatusCode::BAD_REQUEST, e);
    let req: LevelRequest = serde_json::from_slice(&body).map_err(|e| bad(format!("invalid request: {e}")))?;
    let data_dir = st.data_dir.clone();
    let write = match (req.hours, req.off) {
        (Some(h), None) => Some(RuntimeFile::deep(h, SetBy::Web, Utc::now()).map_err(bad)?),
        (None, Some(true)) => None,
        _ => return Err(bad("give {\"hours\": N} or {\"off\": true}".into())),
    };
    blocking(&st, move || match write {
        Some(f) => level_task::write_runtime(&data_dir, &f),
        None => level_task::remove_runtime(&data_dir).map(|_| ()),
    })
    .await?
    .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, format!("cannot write the level file: {e}")))?;
    response(&st, role).await
}
