# 0025. A busy channel is judged against its usual level

* Status: accepted (task 0636; the owner approved the change of the conclusions, 2026-12-22)
* Date: 2026-12-22

## Context

A Wi-Fi channel was a cause and a blind of an outage only at 70 % busy, a note at 60 %, a reason for
a stall at 55 % and a finding at a session median of 50 %. A recorded channel is busy 0.1 % of the
time. For half an hour it is busy 20 to 27 %, with almost no traffic of this host, and the path
fails again and again. The report said "network, low" and did not name the channel.

On this path nothing else can say more: there is no cable, and the router is silent in the outages.
So what we hear on the channel must be enough to say "do not blame the router or the line for this".

## Decision

**The usual level** of a channel is the median over the minutes of the session on this channel.
Each minute counts once, with the median of its readings. It needs half an hour of minutes. The one
public function is `analyze::usual_busy_levels`; another part that needs the value calls it.

**A busy time** starts at a minute of 20 % or more, or of twice the usual level when that is more.
It goes on while the minutes stay above the middle between the usual level and this start limit. It
ends with its last minute at the start limit, and it has at least 5 minutes. One missing minute does
not end it, a longer hole does.

**Two questions, two answers.**

1. *Was the air full?* Every reading counts, whoever sends. Full air hides the router and the line.
   This gives the blind.
2. *Was it full because of other senders?* A reading in the time of our own speed test, a scan or
   own traffic of 1 Mbit/s or more, on any Wi-Fi path of this host, does not count. This gives the
   cause, the note and the finding. The usual level has no such reading either.

When only the first answer is yes, the text gives both numbers, says that a part of the load can be
this computer, and the channel is no cause. One question for both had a hole: own traffic from 1 Mbit/s up
to the limit of the suspect `self_traffic` (10 Mbit/s) gave no blind and no suspect, so the network
was blamed.

We use the traffic of the ticks: some drivers count the frames of other networks in `rx_pct`, so
`busy - rx - tx` is not the load of others. A tick with link, 0 bytes and no packet count has no
traffic counters. Its time answers question 1 and not question 2: "not read" is not "no traffic".

**On a busy channel a timeout is no act of the access point.** `independent` in the masking took each AP
disconnect as proof, also one that is only a timeout. A timeout says that this host heard no answer,
and a busy channel gives the same. So it does not remove the blind of a busy channel (much busier than
usual, or at the fixed limit). It stays evidence in the list. On another channel nothing changes, also
with a weak signal: task 0656 decides that.

**Another path is a witness** when it did not fail, when it failed on calm air, or when it failed beyond
the router and the router answered it in the outage. The last one is evidence and not the proof of
ADR 0010: it removes the blind, and it does not say "beyond the router".

**A path without radio that failed too** (a cable) has no busy channel. So the channel is no likely
reason for that outage, and the outage does not count for the session finding. The note stays: it is
a fact.

**An outage is in the busy time** when at least half of it, with one minute on each side, is. The
judgement does not use the level in the outage window alone: the window can be under the floor for a
minute while the event is clear.

What follows for such an outage:

| Evidence | Cause | Router and line | Result |
|---|---|---|---|
| none beyond the radio | busy channel, both numbers, "a likely reason" | not judged | inconclusive, low |
| a healthy path, or a failed Wi-Fi path on calm air | the same | judged as before | as before |
| a failed second Wi-Fi path on busy air, and the router answered it | the same | judged as before | as before |
| a failed second Wi-Fi path on busy air, without a router answer | the same | not judged | inconclusive, low |
| a failed cable | as before | judged as before | as before |
| none beyond the radio, and a part of the load can be ours | none | not judged | inconclusive, low |
| proof beyond the router (ADR 0010) | as before | as before | as before |

**The session finding** gives each busy time in which the path failed more: the time, the busy share
and the usual one, and the failed share in and out of it. It needs 3 outages that name the channel
(or 3 very late answers on an idle link) and twice the failed share of the other time. When the
signal was weaker too, a second line says so and does not say which of the two was the reason.

The fixed limits (70, 60, 55, 50 %) stay. They hold for a channel that is always busy, and for a
session that has no usual level.

All of it is in `lw-core/src/analyze/busy.rs`, `busy/` and `attribution/busy.rs`. Each limit is in
`busy/limits.rs` with its reason. No limit was fitted to the recorded event. A floor of 10 or 15 %
gives the same event, 25 % gives the middle 14 minutes of it, and 30 % gives none. With half or twice
the value the other limits give the same event; only the limit to go on, at its double, splits it in two.

## Rejected

* **A lower fixed limit** (for example 20 %): a channel that is always at 30 % would hide each fault
  of the router and the line.
* **A share of the session (p95, p99) as the limit:** each session has a p99, also a calm one.
* **"It is the cause":** we hear that the channel is busy. We do not hear who sends, and a weaker
  signal came at the same time. So the text says "likely" and names no source.
* **The usual level of all channels together:** after a channel change it is the level of another
  channel.

## Consequences

* Good: the report does not blame the router or the line for the time of a busy channel, with one
  Wi-Fi path and no second device.
* Bad / cost: a real fault of the router in a busy time reads as `inconclusive` when nothing else
  proves it.
* Bad / cost: two Wi-Fi paths that are both on busy air, without a router answer, are no second witness
  for each other. This and the rule of the timeout are new for the fixed limit too.
* Limit: a busy time that is half of the session or more is itself the usual level. Then only the
  fixed limits hold.
* Limit: the usual level belongs to the frequency. After a move to another access point on the same
  frequency it is the level of both places.
* Without readings (a driver without a survey, macOS, Windows) nothing changes: no cause, no blind,
  and no sentence that the channel was calm (ADR 0024).
