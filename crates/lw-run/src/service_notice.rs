//! The notices to the service manager. Linux: `sd_notify` (systemd). Another system: no manager
//! speaks this protocol, so each call does nothing. All 4 calls of the service go through here.

/// The service is ready.
pub(crate) fn ready() {
    tell(State::Ready);
}

/// The service is alive (the watchdog feed).
pub(crate) fn watchdog() {
    tell(State::Watchdog);
}

/// The service is stopping.
pub(crate) fn stopping() {
    tell(State::Stopping);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    Ready,
    Watchdog,
    Stopping,
}

fn tell(state: State) {
    #[cfg(test)]
    seen::TOLD.with(|told| told.borrow_mut().push(state));
    send(state);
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

/// What this thread told the service manager (tests; no systemd is needed).
#[cfg(test)]
pub(crate) mod seen {
    use super::State;
    use std::cell::RefCell;

    thread_local! {
        pub(super) static TOLD: RefCell<Vec<State>> = const { RefCell::new(Vec::new()) };
    }

    pub(crate) fn clear() {
        TOLD.with(|told| told.borrow_mut().clear());
    }

    /// The notices but the watchdog feeds, in their order.
    pub(crate) fn told() -> Vec<State> {
        TOLD.with(|told| told.borrow().iter().copied().filter(|s| *s != State::Watchdog).collect())
    }
}
