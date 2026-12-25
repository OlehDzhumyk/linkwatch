//! A random model of a router and a host (task 0826, I5): no stored rate is above the true one. It has sleeps,
//! failed polls and answers, slow answers, resets at any moment, and overflows. A second run has a router that
//! answers 0 for a total that it cannot read (task 0829).

use super::super::counter_reset::ResetWatch;
use super::super::limits::{ANSWER_SHARE_MAX, MAX_BYTE_RATE, MAX_PKT_RATE};
use super::super::poll_time::Now;
use super::*;
use std::time::Duration;

const SEQUENCES: u64 = 40_000;
const SEQUENCES_WITH_ZEROS: u64 = 10_000;
const POLLS: usize = 12;

/// xorshift64*: a fixed sequence of numbers, so a failure comes again.
struct Random(u64);

impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16) % n
    }

    fn one_in(&mut self, n: u64) -> bool {
        self.below(n) == 0
    }
}

/// The router, the host and the true rates until now.
struct World {
    random: Random,
    now: Now,
    counters: [f64; 4],
    /// Where each counter starts again at 0.
    spans: [f64; 4],
    /// The fastest rate of each counter in this sequence.
    fastest: [f64; 4],
    /// The end of each time with one rate, and the rates in it.
    history: Vec<(Duration, [f64; 4])>,
    resets: bool,
    /// The router answers 0 for a total that it cannot read.
    zeros: bool,
}

impl World {
    fn new(seed: u64, zeros: bool) -> Self {
        let mut random = Random(seed * 2 + 1);
        let u32_span = (1u64 << 32) as f64;
        let bytes = if random.one_in(2) { u32_span } else { f64::MAX };
        let line = [0.001, 0.02, 0.1, 1.0][random.below(4) as usize];
        let start = |random: &mut Random| match random.below(4) {
            0 => random.below(1000) as f64,
            1 => u32_span - 1.0 - random.below(100_000_000) as f64,
            _ => random.below(1 << 32) as f64,
        };
        let mut counters = std::array::from_fn(|_| start(&mut random));
        if bytes > u32_span && random.one_in(2) {
            counters[0] += 90e9;
        }
        let resets = random.one_in(2);
        let fastest = [MAX_BYTE_RATE, MAX_BYTE_RATE, MAX_PKT_RATE, MAX_PKT_RATE].map(|max| max * line);
        let now = Now { real: Duration::from_secs(1000), awake: Duration::ZERO };
        Self { random, now, counters, spans: [bytes, bytes, u32_span, u32_span], fastest, history: Vec::new(), resets, zeros }
    }

    /// `ms` pass, sometimes with a sleep, and the router counts on. It can clear its counters before.
    fn pass(&mut self, ms: u64) {
        if self.resets && self.random.one_in(60) {
            self.counters = [0.0; 4];
        }
        let asleep = match self.random.below(60) {
            0 => self.random.below(20_000),
            1 => self.random.below(8 * 3_600_000),
            _ => 0,
        };
        self.now.awake += Duration::from_millis(ms);
        self.now.real += Duration::from_millis(ms + asleep);
        let secs = (ms + asleep) as f64 / 1000.0;
        let rates = self.fastest.map(|max| max * self.random.below(1001) as f64 / 1000.0);
        for ((counter, span), rate) in self.counters.iter_mut().zip(self.spans).zip(rates) {
            *counter = (*counter + rate * secs) % span;
        }
        self.history.push((self.now.real, rates));
    }

    /// The router reads the counter at any moment between the request and the answer.
    fn reading(&mut self, i: usize) -> Reading {
        let longest = if self.random.one_in(5) { 1500 } else { 20 };
        let (before, after) = (self.random.below(longest), self.random.below(longest));
        let start = self.now;
        self.pass(before);
        let failed = self.zeros && self.random.one_in(8);
        let total = if failed { 0 } else { self.counters[i] as u64 };
        self.pass(after);
        let total = if self.random.one_in(25) { Err(NoRateCause::NoTotal) } else { Ok(total) };
        Reading { total, time: PollTime { start, end: self.now } }
    }

    /// The highest true rate of counter `i` since `from`.
    fn highest(&self, i: usize, from: Duration) -> f64 {
        self.history.iter().rev().take_while(|(end, _)| *end > from).map(|(_, rates)| rates[i]).fold(0.0, f64::max)
    }
}

#[test]
fn no_rate_is_above_the_highest_true_rate() {
    let overflows = run(SEQUENCES, false);
    assert!(overflows > 1000, "the model has certain overflows: {overflows}");
}

/// Task 0829. Without a reset no poll has the mark of one.
#[test]
fn a_router_that_answers_0_gives_no_rate_above_the_true_one_and_no_false_reset() {
    run(SEQUENCES_WITH_ZEROS, true);
}

/// Checks each rate and each reset mark. The result is the number of rates over an overflow.
fn run(sequences: u64, zeros: bool) -> u64 {
    let (mut rates, mut overflows, mut largest) = (0u64, 0u64, 0.0f64);
    for seed in 0..sequences {
        let mut world = World::new(seed, zeros);
        let (mut before, mut resets) = (None, ResetWatch::default());
        let mut last: Option<Readings> = None;
        for _ in 0..POLLS {
            let pause = 5000 + world.random.below(40_000);
            world.pass(pause);
            if world.random.one_in(15) {
                continue;
            }
            let start = world.now;
            let readings: Readings = std::array::from_fn(|i| world.reading(i));
            let time = PollTime { start, end: world.now };
            let mut sample = RouterSample::default();
            let mark = resets.note("r", readings.map(|r| r.total.ok()), time);
            assert!(mark != Some(true) || world.resets, "seed {seed}: a reset mark without a reset");
            note(&mut before, "r".into(), readings, resets.doubts(), &mut sample);
            let bytes = |mbps: Option<f64>| mbps.map(|r| r * 1e6 / 8.0);
            let got = [bytes(sample.wan_rx_mbps), bytes(sample.wan_tx_mbps), sample.wan_rx_pps, sample.wan_tx_pps];
            let NoRates { rx_mbps, tx_mbps, rx_pps, tx_pps } = sample.no_rate;
            for (i, (rate, cause)) in got.into_iter().zip([rx_mbps, tx_mbps, rx_pps, tx_pps]).enumerate() {
                assert_eq!(rate.is_some(), cause.is_none(), "seed {seed}, counter {i}: a rate or a cause: {rate:?} {cause:?}");
                let Some(rate) = rate else { continue };
                let (old, new) = (last.expect("a rate has a poll before")[i], readings[i]);
                let (old_total, new_total) = (old.total.expect("a rate has two totals"), new.total.expect("a rate has two totals"));
                // One count more: a total has no part of a byte.
                let highest = world.highest(i, old.time.start.real) + 1.0;
                rates += 1;
                overflows += u64::from(new_total < old_total);
                largest = largest.max(rate / highest);
                assert!(rate <= highest * (1.0 + ANSWER_SHARE_MAX), "seed {seed}, counter {i}: {rate} is above {highest}");
            }
            last = Some(readings);
        }
    }
    println!("{sequences} sequences, {rates} rates, {overflows} of overflows, largest rate / true rate {largest:.3}");
    overflows
}
