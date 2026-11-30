//! The monotonic and boot clocks of the host (an adapter: the core takes time from the data).

/// CLOCK_MONOTONIC in ns.
pub fn mono_ns() -> u64 {
    clock_ns(nix::time::ClockId::CLOCK_MONOTONIC)
}

/// CLOCK_BOOTTIME in ns (includes suspend) on Linux; MONOTONIC elsewhere.
pub fn boot_ns() -> u64 {
    #[cfg(target_os = "linux")]
    {
        clock_ns(nix::time::ClockId::CLOCK_BOOTTIME)
    }
    #[cfg(not(target_os = "linux"))]
    {
        clock_ns(nix::time::ClockId::CLOCK_MONOTONIC)
    }
}

fn clock_ns(clock: nix::time::ClockId) -> u64 {
    match nix::time::clock_gettime(clock) {
        Ok(ts) => (ts.tv_sec().max(0) as u64).saturating_mul(1_000_000_000).saturating_add(ts.tv_nsec().max(0) as u64),
        Err(_) => 0,
    }
}
