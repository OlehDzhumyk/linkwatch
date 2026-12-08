//! Task 0224: the answer class of each DNS reply, from the reply parser.

use super::*;
use crate::model::DnsAnswer;

fn reply_for(q: &[u8], rcode: u8) -> Vec<u8> {
    let mut r = q.to_vec();
    r[2] |= 0x80;
    r[3] = 0x80 | rcode;
    r
}

/// Rows: (RCODE, answer class, the server answered). NXDOMAIN is an answer (scenario 3).
#[test]
fn each_reply_code_has_its_answer_class() {
    let q = build_query(0x2222, "example.com").unwrap();
    let rows = [
        (0, DnsAnswer::Ok, true),
        (3, DnsAnswer::Nxdomain, true),
        (2, DnsAnswer::Servfail, false),
        (5, DnsAnswer::Refused, false),
        (1, DnsAnswer::BadReply, false),
        (4, DnsAnswer::BadReply, false),
        (9, DnsAnswer::BadReply, false),
    ];
    for (rcode, want, answered) in rows {
        assert_eq!(check_reply(&reply_for(&q, rcode), &q), Reply::Answer(want), "rcode {rcode}");
        assert_eq!(want.is_answer(), answered, "rcode {rcode}");
    }
}

/// A query that opens no socket has no answer class: unknown, never good.
#[tokio::test]
async fn a_query_without_a_reply_has_no_answer_class() {
    let r = query_with_answers("nosuchif0", std::net::Ipv6Addr::LOCALHOST.into(), "example.com", Duration::from_millis(200)).await;
    assert_eq!(r.answer, None);
    assert!(!r.result.ok);
}
