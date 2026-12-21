//! The monotonic and boot clocks and the boot id of the host (an adapter: the core takes time
//! from the data).
#![deny(unreachable_pub)]

/// CLOCK_MONOTONIC in ns. Not Unix: ns since the first call in this process.
pub fn mono_ns() -> u64 {
    #[cfg(unix)]
    {
        clock_ns(nix::time::ClockId::CLOCK_MONOTONIC)
    }
    #[cfg(not(unix))]
    {
        since_first_call_ns()
    }
}

/// CLOCK_BOOTTIME in ns (includes suspend) on Linux; [`mono_ns`] elsewhere. Not Unix: this is no
/// boot clock, so age deletion must stay off there (the sync check of the store is false) until
/// task 0408 gives a real one.
pub fn boot_ns() -> u64 {
    #[cfg(target_os = "linux")]
    {
        clock_ns(nix::time::ClockId::CLOCK_BOOTTIME)
    }
    #[cfg(not(target_os = "linux"))]
    {
        mono_ns()
    }
}

/// Boot id of the running kernel, or "unknown" (also on a system that is not Linux).
pub fn boot_id() -> String {
    std::fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

#[cfg(unix)]
fn clock_ns(clock: nix::time::ClockId) -> u64 {
    match nix::time::clock_gettime(clock) {
        Ok(ts) => (ts.tv_sec().max(0) as u64).saturating_mul(1_000_000_000).saturating_add(ts.tv_nsec().max(0) as u64),
        Err(_) => 0,
    }
}

#[cfg(not(unix))]
fn since_first_call_ns() -> u64 {
    static FIRST: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    u64::try_from(FIRST.get_or_init(std::time::Instant::now).elapsed().as_nanos()).unwrap_or(u64::MAX)
}
