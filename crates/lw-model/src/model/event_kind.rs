//! The events of a session: one variant per kind (the `kind` of a line in the events stream).
//! A new kind goes last, before `Unknown`. A change follows the session format rule
//! (docs/CONTRACTS.md, `stored_line`).

use super::*;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EventKind {
    /// Monitor started. `gap_s` (s): the store writes the time since the last heartbeat or line of any stream of the run before
    /// (before task 0331: the heartbeat). The reader (`session::restart_gap`) cuts it to the last sample or event line, as the report.
    /// Task 0827: in one boot (`prev_boot_id` is `boot_id`, and known) it is checked against the clocks that nobody moves. With another
    /// or no `prev_boot_id` it is a wall time that a clock step can have made false. Absent: a new session, or the true time is not known.
    Start {
        version: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        gap_s: Option<f64>,
        boot_id: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        prev_boot_id: Option<String>,
    },
    Stop {
        reason: String,
    },
    StateChange {
        iface: String,
        from: PathState,
        to: PathState,
        // Seconds that `from` lasted, a sleep of the host included. Since task 0827 a clock step does not change it.
        prev_duration_s: f64,
    },
    #[serde(with = "verdict_stored::change")]
    VerdictChange {
        from: Verdict,
        to: Verdict,
        // As in `StateChange`.
        prev_duration_s: f64,
        /// The new verdict shows the stall view (`LiveVerdict::host_stall_caveat`, task 0364):
        /// the measuring host stalled, the layer is not confirmed. Optional: absent is false
        /// (CONTRACTS "Session format": a new field with a default). The analyzer does not read it.
        #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
        host_stalled: bool,
    },
    LinkChange {
        iface: String,
        from: LinkState,
        to: LinkState,
    },
    Roam {
        iface: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        from_bssid: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        to_bssid: Option<String>,
        /// Seen by a poll: the change came after this time (the last poll). None: at the event time.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        not_before: Option<chrono::DateTime<chrono::Utc>>,
    },
    ChannelChange {
        iface: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        from_mhz: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        to_mhz: Option<u32>,
        /// Seen by a poll: the change came after this time (the last poll). None: at the event time.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        not_before: Option<chrono::DateTime<chrono::Utc>>,
    },
    ClockJump {
        wall_delta_s: f64,
        mono_delta_s: f64,
    },
    SuspendGap {
        secs: f64,
    },
    DroppedRecords {
        count: u64,
    },
    TaskRestart {
        task: String,
        error: String,
    },
    DiskPressure {
        free_bytes: u64,
        mode: String,
    },
    Note {
        text: String,
    },
    /// Wi-Fi re-associated (connection time went back) without a BSSID change.
    Reconnect {
        iface: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        bssid: Option<String>,
        /// Seen by a poll: the change came after this time (the last poll). None: at the event time.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        not_before: Option<chrono::DateTime<chrono::Utc>>,
    },
    /// Kernel nl80211 MLME disconnect/deauth/disassoc event with reason code.
    WifiDisconnect {
        iface: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bssid: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason_code: Option<u16>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by_ap: Option<bool>,
        #[serde(default, skip_serializing_if = "is_false")]
        #[cfg_attr(feature = "ts", ts(optional = nullable))]
        timed_out: bool,
    },
    /// Observer (measuring host) health alert (throttling, high CPU, low RAM, driver reset, power-save).
    HostAlert {
        alert: HostAlertKind,
        /// Free text for people. Do not parse it: use `iface`.
        detail: String,
        /// Interface the alert is about. Old session files have none: use `host_alert_iface`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        iface: Option<String>,
        /// What the sensor saw (task 0334). Old session files have none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cause: Option<HostAlertCause>,
    },
    /// Passive security anomaly detected on the local network.
    Security {
        detector: String,
        severity: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        iface: Option<String>,
        detail: String,
    },
    /// Updated network fingerprint discovered during a session.
    NetworkInfo {
        fingerprint: NetworkFingerprint,
    },
    /// A link, address, default-route or gateway-neighbour change at the time the kernel reports it (task 0421).
    Rtnl(RtnlEvent),
    /// The DHCP lease of one interface changed, or was first read (task 0425).
    DhcpLease(DhcpLeaseEvent),
    /// A USB or network device event of the kernel (task 0424).
    Uevent(UeventEvent),
    /// One path joined another network during the run (task 0442); the session ends after it.
    NetworkChange(NetworkChange),
    /// A retention pass deleted days or changed its clock state (task 0326, ADR 0013 D3 rule 7).
    Retention(crate::RetentionEvent),
    /// A template hit of the systemd journal, or a state of the journal reader (task 0423).
    LogFact(log_fact::LogFact),
    /// The readiness level of the preflight check at the start of the run (task 0435). The
    /// canary health mark reads it; a session without this event has an unknown readiness.
    Readiness {
        level: readiness::StartReadiness,
    },
    /// The evidence level in force, at the start and at each change (task 0431).
    EvidenceLevel(EvidenceLevelEvent),
    #[cfg_attr(feature = "ts", ts(skip))] // task 0226: the trace and the PMTU probe of `deep` (model/trace.rs); no API type, no surface
    PathTrace(PathTrace),
    #[cfg_attr(feature = "ts", ts(skip))]
    Pmtu(PmtuEvent),
    /// A person's mark "bad now" (task 0428, ADR 0018 option a: one event stream).
    Mark(Mark),
    Manager(crate::ManagerEvent),       // task 0426
    PublicAddr(crate::PublicAddrEvent), // task 0225
    /// The signals that the platform gives from this time on (ADR 0024). No event: `SessionMeta::signals`.
    Signals(crate::SignalSet),
    /// A reader of the host works, or does not (task 0667). No event: "not read", see `reader_state_at_end`.
    ReaderState(crate::ReaderStateEvent),
    /// A notice of the kernel about the radio link (task 0649). No event: see `radio_notice_support`.
    RadioNotice(crate::RadioNoticeEvent),
    /// What the router says over UPnP: NAT, port rules, IPv6 firewall, restart number (task 0687). No event: not read.
    RouterFacts(crate::RouterFactsEvent),
    /// An answer to an echo of the tick came after its time limit (task 0668). No event: see [`crate::LateReply`].
    LateReply(crate::LateReply),
    /// The TTL of the answers of one target of the tick, at the start and at a change (task 0668).
    ReplyTtl(crate::ReplyTtl),
    /// An event kind written by a newer version. Readers keep the line instead of dropping it.
    #[serde(other)]
    Unknown,
}
