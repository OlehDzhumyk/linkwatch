//! The pair of `sys.rs` for a system whose host values linkwatch does not read yet: all unknown.

pub(super) fn machine_id() -> Option<String> {
    None
}

pub(super) fn proc_text(_name: &str) -> Option<String> {
    None
}

pub fn host_name() -> Option<String> {
    None
}

pub fn read_max_temp_c() -> Option<f64> {
    None
}

pub fn read_rpi_throttled() -> Option<u32> {
    None
}

pub fn clock_sync_source() -> Option<&'static str> {
    None
}

/// Unknown, never `Some(false)`: nobody looked for the time service of this system.
pub fn clock_synced() -> Option<bool> {
    clock_read().synced
}

/// Nothing was read (task 0667).
pub(super) fn clock_read() -> super::clock::ClockRead {
    super::clock::ClockRead::default()
}

/// Portable code, so the Linux CI runs this test.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_read_gives_a_value() {
        assert_eq!(clock_synced(), None, "not Some(false): nothing was read");
        assert_eq!((clock_sync_source(), machine_id(), proc_text("stat")), (None, None, None));
        assert_eq!((read_max_temp_c(), read_rpi_throttled(), host_name()), (None, None, None));
    }
}
