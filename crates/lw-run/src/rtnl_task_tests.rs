use super::*;
use lw_sense::rtnl_events::Received;

#[test]
fn a_run_that_is_dropped_without_a_stop_request_ends_the_thread() {
    let (tx, rx) = watch::channel(false);
    assert!(!stop_wanted(&rx));
    drop(tx);
    assert!(stop_wanted(&rx));
}

/// A new-link message of `eth0` (index 2, admin up).
fn eth0(carrier: bool) -> Vec<u8> {
    let mut msg = Vec::new();
    msg.extend(52u32.to_ne_bytes()); // length
    msg.extend(16u16.to_ne_bytes()); // RTM_NEWLINK
    msg.extend([0; 10]); // flags, sequence, port
    msg.extend([0, 0, 1, 0]); // family, pad, type
    msg.extend(2u32.to_ne_bytes()); // index
    msg.extend(1u32.to_ne_bytes()); // IFF_UP
    msg.extend(0u32.to_ne_bytes()); // change mask
    msg.extend(9u16.to_ne_bytes());
    msg.extend(3u16.to_ne_bytes()); // IFLA_IFNAME
    msg.extend(*b"eth0\0\0\0\0");
    msg.extend(5u16.to_ne_bytes());
    msg.extend(33u16.to_ne_bytes()); // IFLA_CARRIER
    msg.extend([u8::from(carrier), 0, 0, 0]);
    msg
}

/// A socket that starts with the carrier on and then receives one carrier loss.
struct Fake(bool);

impl Source for Fake {
    fn receive(&mut self) -> anyhow::Result<Received> {
        Ok(if std::mem::take(&mut self.0) { Received::Datagram(eth0(false)) } else { Received::Idle })
    }
    fn snapshot(&mut self) -> anyhow::Result<Vec<Vec<u8>>> {
        Ok(vec![eth0(true)])
    }
    fn now_ns(&self) -> u64 {
        0
    }
}

/// What the task did with an opener that fails `fails` times, and a stop request at the wait
/// number `stop_at` or after the first receive.
struct Ran {
    stored: Vec<RtnlChange>,
    opens: u32,
    waits: u32,
}

fn run_listen(fails: u32, stop_at: u32) -> Ran {
    let (mut stored, mut opens, mut waits) = (Vec::new(), 0, 0);
    let received = std::cell::Cell::new(false);
    let ended = listen(
        || {
            opens += 1;
            anyhow::ensure!(opens > fails, "denied");
            Listener::new(Fake(true), &["eth0".to_string()])
        },
        |e| {
            received.set(e.change == RtnlChange::LinkDown);
            stored.push(e.change);
        },
        || {
            waits += 1;
            waits == stop_at
        },
        || received.get(),
    );
    assert!(ended.is_ok(), "{ended:?}");
    Ran { stored, opens, waits }
}

#[test]
fn a_listener_that_cannot_open_is_retried_every_60_s_and_says_not_seen_once() {
    // Each wait is 1 s.
    let works_later = run_listen(2, 1_000);
    assert_eq!(works_later.stored, [RtnlChange::NotSeen, RtnlChange::LinkDown], "events arrive after the retry");
    assert_eq!((works_later.opens, works_later.waits), (3, 120));

    let two_days = run_listen(u32::MAX, 172_800);
    assert_eq!(two_days.stored, [RtnlChange::NotSeen]);
    assert_eq!(two_days.opens, 2_880, "one try each 60 s");

    let stopped_in_the_wait = run_listen(u32::MAX, 5);
    assert_eq!((stopped_in_the_wait.opens, stopped_in_the_wait.waits), (1, 5), "the stop does not wait for the 60 s");
}
