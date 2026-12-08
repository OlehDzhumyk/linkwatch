//! The lease file of dhcpcd: the DHCP reply as it came (RFC 2131: a fixed header of 236 bytes,
//! the magic cookie, then options as code, length, value).

use super::{Facts, Parsed};
use crate::model::LeaseSource;
use std::net::Ipv4Addr;

const OPTIONS_AT: usize = 240;
const MAGIC: [u8; 4] = [99, 130, 83, 99];
const BOOTREPLY: u8 = 2;
const PAD: u8 = 0;
const END: u8 = 255;

/// A reply without its end option is cut off. The options `host name` (12) and `domain name` (15)
/// are not read.
pub(super) fn parse(bytes: &[u8]) -> Parsed {
    if bytes.first() != Some(&BOOTREPLY) || bytes.get(236..OPTIONS_AT) != Some(&MAGIC[..]) {
        return Parsed::Incomplete;
    }
    let mut f = Facts::empty(LeaseSource::Dhcpcd);
    f.address = bytes.get(16..20).and_then(|b| ips(b).next());
    let mut rest = &bytes[OPTIONS_AT..];
    loop {
        match rest {
            [END, ..] => return Parsed::Lease(Box::new(f)),
            [PAD, tail @ ..] => rest = tail,
            [code, len, tail @ ..] if tail.len() >= usize::from(*len) => {
                let (value, next) = tail.split_at(usize::from(*len));
                option(&mut f, *code, value);
                rest = next;
            }
            _ => return Parsed::Incomplete,
        }
    }
}

fn option(f: &mut Facts, code: u8, value: &[u8]) {
    let secs = || value.try_into().ok().map(|b| u64::from(u32::from_be_bytes(b)));
    match code {
        3 => f.router = ips(value).next(),
        6 => f.dns = ips(value).collect(),
        51 => f.lease_s = secs(),
        54 => f.server = ips(value).next(),
        58 => f.renew_s = secs(),
        59 => f.rebind_s = secs(),
        _ => {}
    }
}

fn ips(bytes: &[u8]) -> impl Iterator<Item = Ipv4Addr> + '_ {
    bytes.as_chunks::<4>().0.iter().map(|c| Ipv4Addr::new(c[0], c[1], c[2], c[3])).filter(|a| !a.is_unspecified())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply() -> Vec<u8> {
        let mut b = vec![0u8; 236];
        b[0] = BOOTREPLY;
        b[16..20].copy_from_slice(&[10, 0, 0, 50]);
        b.extend(MAGIC);
        let options: [(u8, &[u8]); 8] = [
            (54, &[10, 0, 0, 2]),
            (3, &[10, 0, 0, 1]),
            (6, &[10, 0, 0, 1, 203, 0, 113, 53]),
            (51, &[0, 0, 14, 16]),
            (58, &[0, 0, 7, 8]),
            (59, &[0, 0, 12, 78]),
            (12, b"secret-host"),
            (15, b"secret.example"),
        ];
        for (code, value) in options {
            b.extend([code, u8::try_from(value.len()).unwrap()]);
            b.extend(value);
        }
        b.push(END);
        b
    }

    #[test]
    fn a_reply_with_its_end_option() {
        let Parsed::Lease(f) = parse(&reply()) else { panic!("a lease") };
        assert_eq!((f.address, f.server), (Some(Ipv4Addr::new(10, 0, 0, 50)), Some(Ipv4Addr::new(10, 0, 0, 2))));
        assert_eq!(f.dns, [Ipv4Addr::new(10, 0, 0, 1), Ipv4Addr::new(203, 0, 113, 53)]);
        assert_eq!((f.lease_s, f.renew_s, f.rebind_s), (Some(3600), Some(1800), Some(3150)));
        let full = reply();
        for cut in [0, 10, 239, 250, full.len() - 1] {
            assert_eq!(parse(&full[..cut]), Parsed::Incomplete, "cut at {cut}");
        }
    }
}
