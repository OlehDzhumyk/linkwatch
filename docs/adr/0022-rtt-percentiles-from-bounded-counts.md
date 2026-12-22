# 0022. RTT percentiles come from bounded counts per value

* Status: accepted (task 0238; decided by the coordinator, 2026-12-22)
* Date: 2026-12-22

## Context

The analyzer kept each RTT as an `f32` in a list per hour of the day, per band and under load: about
2 MB for each day of two paths at 1 s ticks, without a bound. The recorder writes an RTT with all
its digits, so most RTTs differ, and exact counts per value alone have no bound either.

## Decision

`RttCounts` (`crates/lw-core/src/analyze/rtt_counts.rs`) keeps how often each value came.

1. Up to 4096 different values a list is exact. Above that, it joins neighbour values.
2. Stated error (`MAX_RELATIVE_ERROR`): a median or a percentile is at most 1/256 (0.4 %) away from
   the exact one, for RTTs from 0.001 ms to 65 s. When the values are within a factor of 8, it is
   at most 0.05 %.
3. The state depends only on the values, not on their order or on the reads between them. So the
   live report and a full analysis are equal.
4. The day, the evening and the off-peak time read the lists of their hours together. No median of
   medians.
5. The rule for the percentile does not change (`engine::rank`).

## Consequences

* Good: at most 36 KiB per list and 1.7 MB per path for its hours, for any session length.
* Good: a session of about one hour is exact in every number, one of a day is exact in every number
  made from the hour lists. No golden file of the repository changes.
* Bad / cost: a longer session can show another last digit (0.4 % of 15 ms is 0.06 ms).
  A finding whose RTT is within 0.4 % of its limit can appear or disappear.
* The minute medians and the Wi-Fi and LAN readings still grow (docs/ROADMAP.md §9).
* Task 0615 uses the same lists for the rates of the router polls (Mbit/s, packets per second), with
  the same error. At a poll of 15 s the numbers are exact for at least the first 17 hours.

## Alternatives considered

* Buckets of a fixed width in ms: too coarse for a cable (0.2 ms) or too many for a slow line.
* A t-digest or a sampled sketch: the result depends on the order of the values, so a live report
  and a full analysis could differ.
* The median of the minute medians: another number, without an error bound.
