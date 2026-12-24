//! The result of one speed test (`speed` stream), moved out of `model.rs` (task 0428) so that
//! file stays at 500 lines. Same type, same serialized form.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct SpeedResult {
    pub iface: String,
    pub url: String,
    pub bytes: u64,
    pub secs: f64,
    /// Throughput after the TCP warm-up (see `warmup_excluded_s`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mbps: Option<f64>,
    /// Throughput over the whole body, warm-up included.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mbps_all: Option<f64>,
    /// Seconds at the start of the body not counted in `mbps`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warmup_excluded_s: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub err: Option<String>,
    /// What the kernel counted on the connection of this download (task 0642). Absent: not read (an
    /// older version or kernel, another system, no body came, or the answer was refused: `html_page`,
    /// `bad_chunk`), never "no packet out of order".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp: Option<SpeedTcp>,
}

/// `TCP_INFO` of the connection of one download, read at the end of the measurement (task 0642).
/// Collected only. Retransmissions are not here: the server repeats the packets of a download, and this host
/// cannot see its counter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct SpeedTcp {
    /// The smallest round trip that the kernel saw on this connection, in ms.
    pub min_rtt_ms: f64,
    /// The round trip that the kernel estimates from the received data, in ms: with the queue that the
    /// download makes. It is an estimate, and a wait of the server can be in it. Absent: the kernel has no estimate, never "0 ms".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rcv_rtt_ms: Option<f64>,
    /// Data segments that came after a gap (a count). An earlier segment was late or lost: on the way,
    /// or in this host. A measured 0 is 0.
    pub out_of_order: u32,
    /// All data segments that came (a count): the base of `out_of_order`. The HTTP head and data that
    /// we did not read are in it too.
    pub segments_in: u32,
    /// The segment size that the kernel estimates from the received data, in bytes.
    pub rcv_mss: u32,
    /// The path MTU that the kernel uses for this connection, in bytes.
    pub pmtu: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line of an older version has no `tcp` and is written back unchanged; "no estimate" is no field.
    #[test]
    fn a_download_that_was_not_read_has_no_tcp_field() {
        let old = r#"{"iface":"eth0","url":"u","bytes":1,"secs":1.0}"#;
        let with = |tcp: &str| format!(r#"{},"tcp":{tcp}}}"#, &old[..old.len() - 1]);
        let read = SpeedTcp { min_rtt_ms: 1.25, rcv_rtt_ms: None, out_of_order: 0, segments_in: 9, rcv_mss: 1448, pmtu: 1500 };
        let rows = [
            (old.to_string(), None),
            (with(r#"{"min_rtt_ms":1.25,"out_of_order":0,"segments_in":9,"rcv_mss":1448,"pmtu":1500}"#), Some(read.clone())),
            (
                with(r#"{"min_rtt_ms":1.25,"rcv_rtt_ms":7.5,"out_of_order":0,"segments_in":9,"rcv_mss":1448,"pmtu":1500}"#),
                Some(SpeedTcp { rcv_rtt_ms: Some(7.5), ..read }),
            ),
        ];
        for (line, tcp) in rows {
            let r = SpeedResult { iface: "eth0".into(), url: "u".into(), bytes: 1, secs: 1.0, tcp, ..Default::default() };
            assert_eq!(serde_json::from_str::<SpeedResult>(&line).unwrap(), r);
            assert_eq!(serde_json::to_string(&r).unwrap(), line);
        }
    }
}
