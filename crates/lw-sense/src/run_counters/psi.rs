//! Linux pressure stall information: one file of `/proc/pressure`.

use std::path::Path;
use std::str::FromStr;

/// `some`: the share and the time in which at least one task waited. `full`: all tasks that were not idle waited.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Psi {
    /// Percent of the last 10 s.
    pub some_avg10: Option<f64>,
    /// Microseconds since boot.
    pub some_total_us: Option<u64>,
    /// Microseconds since boot. None: no `full` line (`cpu` before Linux 5.13).
    pub full_total_us: Option<u64>,
}

impl Psi {
    /// None: no file (a kernel without PSI, not Linux) or no line of the two.
    pub fn read(file: &Path) -> Option<Self> {
        Self::parse(&super::sys::text(file)?)
    }

    /// `irq` has only the line `full`.
    pub(super) fn parse(text: &str) -> Option<Self> {
        let line = |start: &str| text.lines().find(|l| l.starts_with(start));
        let (some, full) = (line("some "), line("full "));
        some.or(full)?;
        Some(Self {
            some_avg10: some.and_then(|l| field(l, "avg10=")),
            some_total_us: some.and_then(|l| field(l, "total=")),
            full_total_us: full.and_then(|l| field(l, "total=")),
        })
    }
}

fn field<T: FromStr>(line: &str, key: &str) -> Option<T> {
    line.split_whitespace().find_map(|w| w.strip_prefix(key))?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_line_gives_its_total_and_a_missing_full_line_gives_none() {
        let text = "some avg10=12.50 avg60=3.00 avg300=1.00 total=123\nfull avg10=1.00 avg60=0.00 avg300=0.00 total=5\n";
        assert_eq!(Psi::parse(text), Some(Psi { some_avg10: Some(12.5), some_total_us: Some(123), full_total_us: Some(5) }));
        let old_cpu = "some avg10=0.00 avg60=0.00 avg300=0.00 total=9\n";
        assert_eq!(Psi::parse(old_cpu).map(|p| (p.some_total_us, p.full_total_us)), Some((Some(9), None)), "no `full` line is not 0");
        let irq = "full avg10=0.00 avg60=0.00 avg300=0.00 total=8\n";
        assert_eq!(Psi::parse(irq), Some(Psi { full_total_us: Some(8), ..Default::default() }), "`irq` has no `some` line");
        assert_eq!(Psi::parse("garbage"), None);
    }
}
