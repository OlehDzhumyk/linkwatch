//! Task 0539 f1: datagrams that come without end do not hold the wait for the answer.

use super::tests::{RFC5769_TXID, RFC5769_V4_RESPONSE};
use super::*;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

/// The time between two datagrams.
const EACH: Duration = Duration::from_millis(1);

/// A sender that always has the next datagram ready, so `recv` never waits. The datagrams before
/// number `real_at` are answers to another request; the later ones are the answer to ours, so a
/// loop without a deadline ends with an answer and not in a hang.
struct Flood {
    real_at: u32,
    sent: AtomicU32,
}

impl Datagrams for Flood {
    async fn recv(&self, buf: &mut [u8]) -> std::io::Result<usize> {
        // Blocks on purpose: a wait of tokio would give the timer a turn, and a flood gives none.
        std::thread::sleep(EACH);
        let n = self.sent.fetch_add(1, Ordering::Relaxed);
        let mut m = RFC5769_V4_RESPONSE;
        if n < self.real_at {
            m[8] ^= 1; // the transaction id
        }
        buf[..m.len()].copy_from_slice(&m);
        Ok(m.len())
    }
}

#[tokio::test]
async fn a_flood_of_other_answers_ends_at_the_deadline() {
    let wait = Duration::from_millis(100);
    // The real answer comes after 3 s at the earliest.
    let flood = Flood { real_at: 3_000, sent: AtomicU32::new(0) };
    let start = Instant::now();
    assert_eq!(answer(&flood, &RFC5769_TXID, wait).await, Err("timeout"));
    let took = start.elapsed();
    assert!(took >= wait && took < Duration::from_secs(2), "{took:?}");
}

#[tokio::test]
async fn an_answer_in_time_after_other_datagrams_is_taken() {
    let flood = Flood { real_at: 5, sent: AtomicU32::new(0) };
    assert_eq!(answer(&flood, &RFC5769_TXID, Duration::from_secs(20)).await.map(|a| a.port()), Ok(32853));
}
