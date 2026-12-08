//! The lease file of ISC dhclient: `lease { ... }` blocks, appended at each renewal. The last
//! block of the interface is the current lease.

use super::{Facts, Parsed, addr};
use crate::model::LeaseSource;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Default)]
struct Block {
    iface: Option<String>,
    expire: Option<u64>,
    facts: Option<Facts>,
}

pub(super) fn parse(text: &str, iface: &str) -> Parsed {
    let mut open: Option<Block> = None;
    let mut last = None;
    for line in text.lines().map(str::trim) {
        if line == "lease {" {
            open = Some(Block { facts: Some(Facts::empty(LeaseSource::Dhclient)), ..Block::default() });
        } else if line == "}" {
            if let Some(block) = open.take().filter(|b| b.iface.as_deref() == Some(iface)) {
                last = finish(block);
            }
        } else if let Some(block) = open.as_mut() {
            // A statement ends at `;`; a comment may follow it.
            if let Some((statement, _)) = line.split_once(';') {
                read(block, statement);
            }
        }
    }
    // A block that is still open: dhclient writes the file now.
    if open.is_some() || text.trim().is_empty() {
        return Parsed::Incomplete;
    }
    last.map_or(Parsed::NoLease, |f| Parsed::Lease(Box::new(f)))
}

/// Takes the lines that we store or compare. `host-name`, `domain-name` and the client
/// identifier are not read.
fn read(block: &mut Block, statement: &str) {
    let Some(f) = block.facts.as_mut() else { return };
    let Some((key, rest)) = statement.split_once(' ') else { return };
    match key {
        "interface" => block.iface = Some(rest.trim_matches('"').to_string()),
        "fixed-address" => f.address = addr(rest),
        "expire" => block.expire = epoch(rest),
        "option" => {
            let Some((name, v)) = rest.split_once(' ') else { return };
            let list = || v.split(',').filter_map(addr);
            match name {
                "dhcp-server-identifier" => f.server = addr(v),
                "routers" => f.router = list().next(),
                "domain-name-servers" => f.dns = list().collect(),
                "dhcp-lease-time" => f.lease_s = v.parse().ok(),
                "dhcp-renewal-time" => f.renew_s = v.parse().ok(),
                "dhcp-rebinding-time" => f.rebind_s = v.parse().ok(),
                _ => {}
            }
        }
        _ => {}
    }
}

/// The start is the expiry minus the lease time: both are in the file.
fn finish(block: Block) -> Option<Facts> {
    let mut f = block.facts?;
    f.start = block.expire.zip(f.lease_s).and_then(|(end, len)| end.checked_sub(len)).and_then(at);
    f.stated_start = f.start.is_some();
    Some(f)
}

fn at(secs: u64) -> Option<SystemTime> {
    // The year 9999: a later value is no date, and a time library cannot show it.
    UNIX_EPOCH.checked_add(Duration::from_secs(secs)).filter(|_| secs < 253_402_300_800)
}

/// `<weekday> yyyy/mm/dd hh:mm:ss` (UTC), or `epoch <seconds>`. `never` gives `None`.
fn epoch(text: &str) -> Option<u64> {
    let words: Vec<&str> = text.split_whitespace().collect();
    match words.as_slice() {
        ["epoch", secs] => secs.parse().ok(),
        [_, date, time] => {
            let mut d = date.split('/').map(str::parse::<u64>);
            let mut t = time.split(':').map(str::parse::<u64>);
            let (y, m, day) = (d.next()?.ok()?, d.next()?.ok()?, d.next()?.ok()?);
            let (h, min, s) = (t.next()?.ok()?, t.next()?.ok()?, t.next()?.ok()?);
            let valid = (1970..=9999).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&day) && h < 24 && min < 60 && s < 61;
            valid.then(|| days_since_1970(y, m, day) * 86_400 + h * 3_600 + min * 60 + s)
        }
        _ => None,
    }
}

/// Days from 1970-01-01 to a date of the Gregorian calendar (years from 1970).
fn days_since_1970(y: u64, m: u64, d: u64) -> u64 {
    // Count the year from March, so the leap day is the last day.
    let y = if m <= 2 { y - 1 } else { y };
    let (era, yoe) = (y / 400, y % 400);
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn block(iface: &str, server: &str, expire: &str) -> String {
        format!(
            "lease {{\n  interface \"{iface}\";\n  fixed-address 10.0.0.50;\n  option routers 10.0.0.1;\n  \
             option dhcp-lease-time 3600;\n  option domain-name-servers 10.0.0.1,203.0.113.53;\n  \
             option dhcp-server-identifier {server};\n  option dhcp-renewal-time 1800;\n  option dhcp-rebinding-time 3150;\n  \
             option host-name \"secret-host\";\n  option domain-name \"secret.example\";\n  expire {expire};\n}}\n"
        )
    }

    #[test]
    fn the_last_block_of_the_interface() {
        let text = block("wlan0", "10.0.0.1", "2 2027/01/15 09:00:00")
            + &block("wlan0", "10.0.0.2", "epoch 1800007200; # Fri Jan 15 2027")
            + &block("eth0", "10.0.0.3", "never");
        let Parsed::Lease(f) = parse(&text, "wlan0") else { panic!("a lease") };
        assert_eq!(f.server, Some(Ipv4Addr::new(10, 0, 0, 2)));
        assert_eq!(f.dns, [Ipv4Addr::new(10, 0, 0, 1), Ipv4Addr::new(203, 0, 113, 53)]);
        assert_eq!((f.lease_s, f.renew_s, f.rebind_s), (Some(3600), Some(1800), Some(3150)));
        assert_eq!((f.start, f.stated_start), (at(1_800_003_600), true));
        assert!(!format!("{f:?}").contains("secret"));
        assert_eq!(parse(&text, "wlan9"), Parsed::NoLease);
        assert_eq!(parse(&(text + "lease {\n  interface \"wlan0\";\n"), "wlan0"), Parsed::Incomplete);
        // 2027-01-15 09:00:00 UTC.
        assert_eq!(epoch("5 2027/01/15 09:00:00"), Some(1_800_003_600));
        assert_eq!(epoch("4 2024/02/29 00:00:00"), Some(1_709_164_800));
        assert_eq!(epoch("never"), None);
    }
}
