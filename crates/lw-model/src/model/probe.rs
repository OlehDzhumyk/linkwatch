//! The result of one active probe: the type that every probe answer of a [`super::Sample`] has.

use super::ProbeRefusal;
use serde::{Deserialize, Serialize};
use std::net::Ipv4Addr;

/// Result of one active probe (ICMP echo, TCP connect, DNS query).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct ProbeResult {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rtt_ms: Option<f64>,
    /// Short machine-readable error code: "timeout", "unreachable",
    /// "no_route", "bind_failed", "late_reply", "send_failed", "refused", ...
    #[serde(skip_serializing_if = "Option::is_none")]
    pub err: Option<String>,
    /// The server asked, for a DNS query only. All paths ask the same one in a tick; sessions
    /// before task 0303 have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<Ipv4Addr>,
    /// The part of `rtt_ms` that this host itself took, in ms. Echo probe (task 0641): from our send
    /// call to the queue of the interface, and from the kernel to our read of the reply. TCP probe
    /// (task 0642): the connect time without the time of the kernel from SYN to SYN-ACK. For TCP, the
    /// wait in the queue of the interface and a late soft interrupt are not in the value, so a small
    /// value does not prove a fast host. No DNS probe has it. Absent: not measured (a refused connection too), never "0 ms". The adapter and its
    /// driver are not in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_ms: Option<f64>,
    /// Who said that the echo cannot be delivered (task 0668): the message that ended the probe, else the first one that
    /// came. Only `gw`, `isp` and `gw6` of a sample have it, on Linux. It does not change the result: a probe with a
    /// refusal can be `timeout`, and also `ok`, when the answer came after it. Absent: nobody refused within the time
    /// limit; or not read, see `reader_state` of `echo_errors` (without that event: an older version).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<ProbeRefusal>,
}

/// A host delay is stored in steps of 0.01 ms: smaller steps only make the line longer.
pub fn host_ms_step(ms: f64) -> f64 {
    (ms * 100.0).round() / 100.0
}

impl ProbeResult {
    pub fn ok(rtt_ms: f64) -> Self {
        Self { ok: true, rtt_ms: Some(rtt_ms), err: None, server: None, host_ms: None, refused: None }
    }
    pub fn fail(err: impl Into<String>) -> Self {
        Self { ok: false, rtt_ms: None, err: Some(err.into()), server: None, host_ms: None, refused: None }
    }
    /// This result, asked of the DNS server `server`.
    #[must_use]
    pub fn from_server(self, server: Ipv4Addr) -> Self {
        Self { server: Some(server), ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MultiResult;

    /// "Not measured" is no field; a measured 0 is a field. A line of an older version has no field.
    #[test]
    fn a_host_part_that_is_not_measured_is_no_field() {
        let one = |host_ms| ProbeResult { host_ms, ..ProbeResult::ok(1.5) };
        let many = |host_ms| MultiResult { ok: 1, of: 3, rtt_ms: Some(1.5), host_ms };
        let rows = [
            (None, r#"{"ok":true,"rtt_ms":1.5}"#, r#"{"ok":1,"of":3,"rtt_ms":1.5}"#),
            (Some(0.0), r#"{"ok":true,"rtt_ms":1.5,"host_ms":0.0}"#, r#"{"ok":1,"of":3,"rtt_ms":1.5,"host_ms":0.0}"#),
        ];
        for (host_ms, probe, multi) in rows {
            assert_eq!(serde_json::to_string(&one(host_ms)).unwrap(), probe);
            assert_eq!(serde_json::to_string(&many(host_ms)).unwrap(), multi);
            assert_eq!(serde_json::from_str::<ProbeResult>(probe).unwrap(), one(host_ms));
            assert_eq!(serde_json::from_str::<MultiResult>(multi).unwrap(), many(host_ms));
        }
    }
}
