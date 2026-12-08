//! Linux pressure stall information: one file of `/proc/pressure`.

use std::path::Path;

/// The `some` line: the share and the time in which at least one task waited.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Psi {
    /// Percent of the last 10 s.
    pub some_avg10: Option<f64>,
    /// Microseconds since boot.
    pub some_total_us: Option<u64>,
}

impl Psi {
    /// None: no file (a kernel without PSI, not Linux) or no `some` line.
    pub fn read(file: &Path) -> Option<Self> {
        Self::parse(&std::fs::read_to_string(file).ok()?)
    }

    fn parse(text: &str) -> Option<Self> {
        let line = text.lines().find(|l| l.starts_with("some "))?;
        let field = |key: &str| line.split_whitespace().find_map(|w| w.strip_prefix(key));
        Some(Self { some_avg10: field("avg10=").and_then(|v| v.parse().ok()), some_total_us: field("total=").and_then(|v| v.parse().ok()) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_some_line_gives_the_share_and_the_total() {
        let text = "some avg10=12.50 avg60=3.00 avg300=1.00 total=123\nfull avg10=1.00 avg60=0.00 avg300=0.00 total=5\n";
        assert_eq!(Psi::parse(text), Some(Psi { some_avg10: Some(12.5), some_total_us: Some(123) }));
        assert_eq!(Psi::parse("garbage"), None);
    }
}
