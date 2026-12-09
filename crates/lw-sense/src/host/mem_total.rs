//! `MemTotal` of the host, read once at start for the analysis window (ADR 0013 D5 rule 1).

/// `MemTotal` of `/proc/meminfo` in bytes; `None` when it cannot be read (not Linux, no file).
pub fn mem_total_bytes() -> Option<u64> {
    parse_mem_total(&std::fs::read_to_string("/proc/meminfo").ok()?)
}

/// The `MemTotal:` line of a `/proc/meminfo` text, in bytes (the file counts kB of 1024 bytes).
pub fn parse_mem_total(text: &str) -> Option<u64> {
    let rest = text.lines().find_map(|l| l.strip_prefix("MemTotal:"))?;
    let kb: u64 = rest.split_whitespace().next()?.parse().ok()?;
    kb.checked_mul(1024).filter(|b| *b > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mem_total_is_read_in_bytes_and_a_broken_file_gives_none() {
        // (row, text, bytes)
        let rows: [(&str, &str, Option<u64>); 4] = [
            ("a 256 MB board", "MemFree: 1 kB\nMemTotal:         235520 kB\n", Some(235_520 * 1024)),
            ("no MemTotal line", "MemFree: 1 kB\n", None),
            ("not a number", "MemTotal: lots kB\n", None),
            ("zero", "MemTotal: 0 kB\n", None),
        ];
        for (row, text, want) in rows {
            assert_eq!(parse_mem_total(text), want, "{row}");
        }
    }
}
