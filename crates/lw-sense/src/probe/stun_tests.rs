//! The STUN message format (task 0225), with the sample answer of RFC 5769 §2.2. Its mapped address
//! is a documentation address (RFC 5737); no test sends a packet to a real STUN server.

use super::*;

/// The transaction id of the RFC 5769 samples.
pub(crate) const RFC5769_TXID: [u8; 12] = [0xb7, 0xe7, 0xa7, 0x01, 0xbc, 0x34, 0xd6, 0x86, 0xfa, 0x87, 0xdf, 0xae];

/// RFC 5769 §2.2, "Sample IPv4 Response": XOR-MAPPED-ADDRESS 192.0.2.1 port 32853, after a
/// SOFTWARE attribute and before MESSAGE-INTEGRITY and FINGERPRINT.
pub(crate) const RFC5769_V4_RESPONSE: [u8; 80] = [
    0x01, 0x01, 0x00, 0x3c, 0x21, 0x12, 0xa4, 0x42, 0xb7, 0xe7, 0xa7, 0x01, 0xbc, 0x34, 0xd6, 0x86, 0xfa, 0x87, 0xdf, 0xae, //
    0x80, 0x22, 0x00, 0x0b, 0x74, 0x65, 0x73, 0x74, 0x20, 0x76, 0x65, 0x63, 0x74, 0x6f, 0x72, 0x20, //
    0x00, 0x20, 0x00, 0x08, 0x00, 0x01, 0xa1, 0x47, 0xe1, 0x12, 0xa6, 0x43, //
    0x00, 0x08, 0x00, 0x14, 0x2b, 0x91, 0xf5, 0x99, 0xfd, 0x9e, 0x90, 0xc3, 0x8c, 0x74, 0x89, 0xf9, 0x2a, 0xf9, 0xba, 0x53, 0xf0, 0x6b,
    0xe7, 0xd7, //
    0x80, 0x28, 0x00, 0x04, 0xc0, 0x7d, 0x4c, 0x96,
];

/// The sample answer with another mapped port (the XOR-ed port bytes at offset 42).
pub(crate) fn with_port(port: u16) -> [u8; 80] {
    let mut m = RFC5769_V4_RESPONSE;
    m[42..44].copy_from_slice(&(port ^ 0x2112).to_be_bytes());
    m
}

#[test]
fn the_rfc5769_sample_gives_its_mapped_address() {
    let a = mapped(&RFC5769_V4_RESPONSE, &RFC5769_TXID).unwrap();
    assert_eq!(a, SocketAddrV4::new(Ipv4Addr::new(192, 0, 2, 1), 32853));
    assert_eq!(mapped(&with_port(4000), &RFC5769_TXID).unwrap().port(), 4000);
}

#[test]
fn the_request_is_20_bytes_with_the_cookie() {
    let r = request(&RFC5769_TXID);
    assert_eq!(r.len(), 20);
    assert_eq!(r[..8], [0x00, 0x01, 0x00, 0x00, 0x21, 0x12, 0xa4, 0x42]);
    assert_eq!(r[8..], RFC5769_TXID);
}

/// An answer that is not the Binding success of our request gives a code, never an address.
#[test]
fn other_messages_are_refused_with_a_code() {
    let mut other_txid = RFC5769_TXID;
    other_txid[0] ^= 1;
    let mut request_type = RFC5769_V4_RESPONSE;
    request_type[1] = 0x00; // 0x0100: not a Binding success
    let mut no_cookie = RFC5769_V4_RESPONSE;
    no_cookie[4] = 0;
    let mut v6 = RFC5769_V4_RESPONSE;
    v6[41] = 0x02; // the address family
    let mut cut_len = RFC5769_V4_RESPONSE;
    cut_len[3] = 0x10; // only the SOFTWARE attribute is inside the message
    let rows: [(&[u8], [u8; 12], &str); 7] = [
        (&RFC5769_V4_RESPONSE, other_txid, "other_transaction"),
        (&request_type, RFC5769_TXID, "not_binding_success"),
        (&no_cookie, RFC5769_TXID, "not_binding_success"),
        (&v6, RFC5769_TXID, "ipv6_mapped"),
        (&cut_len, RFC5769_TXID, "no_mapped_address"),
        (&RFC5769_V4_RESPONSE[..19], RFC5769_TXID, "short"),
        (&RFC5769_V4_RESPONSE[..44], RFC5769_TXID, "short"),
    ];
    for (msg, txid, want) in rows {
        assert_eq!(mapped(msg, &txid), Err(want), "{want}");
    }
}

#[tokio::test]
async fn missing_device_fails_cleanly() {
    let r = binding("nosuchif0", SocketAddrV4::new(Ipv4Addr::LOCALHOST, 3478), Duration::from_millis(200)).await;
    assert_eq!(r, Err("no_device"));
}
