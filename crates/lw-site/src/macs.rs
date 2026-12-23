//! The hardware addresses of a point (`mac`, `bssids`): checked, lower case, with colons.

/// `key` is the key of `raw` in the file. The error names it, not its value.
fn normalize_mac(what: &str, key: &str, raw: &str) -> anyhow::Result<String> {
    let trimmed = raw.trim();
    let sep = if trimmed.contains(':') { ':' } else { '-' };
    let parts: Vec<&str> = trimmed.split(sep).collect();
    anyhow::ensure!(
        parts.len() == 6 && parts.iter().all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit())),
        "{what}: {key} is an invalid MAC/BSSID (expected 6 hex bytes like 02:00:00:00:00:01)"
    );
    Ok(parts.join(":").to_ascii_lowercase())
}

pub(crate) fn normalize_point_macs(what: &str, mac: Option<&str>, bssids: &[String]) -> anyhow::Result<(Option<String>, Vec<String>)> {
    let mac = mac.map(|m| normalize_mac(what, "mac", m)).transpose()?;
    let mut norm_bssids = Vec::with_capacity(bssids.len());
    for (i, b) in bssids.iter().enumerate() {
        let nb = normalize_mac(what, &format!("bssids[{i}]"), b)?;
        if !norm_bssids.contains(&nb) {
            norm_bssids.push(nb);
        }
    }
    Ok((mac, norm_bssids))
}
