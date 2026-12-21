//! The notices to the service manager. Linux: `sd_notify` (systemd). Another system: no manager
//! speaks this protocol, so each call does nothing. All 4 calls of the service go through here.

/// The service is ready.
pub(crate) fn ready() {
    send(State::Ready);
}

/// The service is alive (the watchdog feed).
pub(crate) fn watchdog() {
    send(State::Watchdog);
}

/// The service is stopping.
pub(crate) fn stopping() {
    send(State::Stopping);
}

#[derive(Clone, Copy)]
enum State {
    Ready,
    Watchdog,
    Stopping,
}

#[cfg(target_os = "linux")]
fn send(state: State) {
    let s = match state {
        State::Ready => sd_notify::NotifyState::Ready,
        State::Watchdog => sd_notify::NotifyState::Watchdog,
        State::Stopping => sd_notify::NotifyState::Stopping,
    };
    let _ = sd_notify::notify(&[s]);
}

#[cfg(not(target_os = "linux"))]
fn send(_state: State) {}
