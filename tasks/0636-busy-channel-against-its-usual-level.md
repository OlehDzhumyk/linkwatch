---
id: 0636
title: "A busy channel is judged against its usual level, not only against a fixed limit"
status: done
priority: p1
size: m
depends:
branch: t3/task-0636
---

## Why

Owner 2026-12-22: listening to the channel must be enough when no cable is possible.
In a recorded Wi-Fi session the channel is busy 0.1 % of the time (median). For 30 minutes it was busy 20 to 27 %,
with almost no own traffic. In ticks with 20 % or more, 7.9 % were bad; in the other ticks 0.15 % (most of it is one event).
The report did not name the channel: the blind and the cause need 70 %, the note 60 %, the stall rule 55 %, the finding a
median of 50 %. So the 19 outages of that half hour read as "network, low", with the signal drop only.

## Done when

- [x] One rule in one place says "the channel was much busier than usual": against the usual level of the session, with an absolute floor, with little own traffic. Each number is a named limit with a reason. The fixed limits still hold for a channel that is always busy.
- [x] An outage in such a time, on one Wi-Fi path, without proof beyond the router: the cause names the busy channel with both numbers (then and usual), and the router and the line are not judged.
- [x] An outage with proof beyond the router stays as before (ADR 0010). A short peak, our own traffic, our own speed test or scan give no such cause.
- [x] A session finding gives the time of the event, the busy share against the usual one, and the share of bad ticks in and out of it. It says "likely", and it does not name the source of the load.
- [x] Every surface: headline, Markdown, web, support pack, advisor, alerts, English and Ukrainian.
- [x] Each changed golden entry is explained.

## How to check

Table test with one row for each case; full CI; the local-Docker check with the private sessions.

## State table (written before the code)

Words. Two questions (coordinator, 2026-12-22, from task 0654): *was the air full?* uses every reading and gives the blind; *was it full
because of other senders?* uses the readings without our own load and gives the cause, the note and the finding.
*Usual level*: the median over the minutes of the session on this channel (frequency), without the readings of our own
load; it needs half an hour of minutes. *Busy time*: minutes in a row at the start limit or more (20 %, or twice the usual level
when that is more), which go on while a minute stays above the middle between the usual level and the start limit, up to the last
minute at the start limit, for at least 5 minutes. *Raised*: at least half of the outage and of the minute on each side of it is in a busy time. *Always high*: the median
around the outage is at 70 % or more (the fixed limit).

The rows are for a Wi-Fi path. "Before" means: the result of master, with the same text. The first row that fits counts.

| # | Busy level | Length | Own traffic | Speed test or own scan | Router proof | Other path | Blind | Cause | Confidence | Note `c_busy` | Session finding |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | raised | sustained | low | no | no | none | router and line, busy channel, both numbers | busy channel, both numbers | inconclusive, low | both numbers | yes, if the time had more failures |
| 2 | raised | sustained | low | no | no | healthy | none (the other path sees past the radio) | busy channel, both numbers | network, medium (before) | both numbers | as row 1 |
| 3 | raised | sustained | low | no | no | a cable (a path without radio) failed | none | none (before): the air cannot be the reason for both | network, high (before) | both numbers: a fact, no conclusion | none from these outages |
| 3b | raised | sustained | low | no | no | failed, Wi-Fi, on a calm channel | none | busy channel, both numbers | network, high (before) | both numbers | as row 1 |
| 4 | raised | sustained | low | no | no | failed, Wi-Fi, in its own busy time (or at the fixed limit), and the router did not answer it | as row 1: two paths on busy air are no proof against the router | busy channel, both numbers | inconclusive, low | both numbers | one for each path |
| 4b | raised | sustained | low | no | no | as row 4, but it failed beyond the router and the router answered it (also in less than 95 % of the ticks) | none: that path is a witness. It is no proof beyond the router (ADR 0010) | busy channel, both numbers | network, high (before) | both numbers | as row 1 |
| 5 | raised | sustained | low | no | yes | any | none (ADR 0010) | none (before) | before | both numbers: a fact, no conclusion | none from these outages: they have another cause |
| 6 | raised | one reading, or less than 5 minutes | low | no | any | any | none | none | before | before: only at 60 % or more and 25 points above the usual | none |
| 7 | raised | sustained | 1 Mbit/s or more, or the traffic counters were not read | no | no | none (or failed on busy air) | router and line: the air was full; the text has both numbers and says that a part of the load can be this computer | none: we cannot say that others sent | inconclusive, low | before | none |
| 8 | raised | sustained | any | yes, also a scan of another program | no | none (or failed on busy air) | as row 7, when the test or the scan does not explain the outage; else before (the host is the reason) | none | as row 7; else before | before | none |
| 8b | raised with a part of our own load | sustained | any | any | yes | any | none | none | before | before | none |
| 8c | raised with a part of our own load | sustained | any | any | no | healthy, or failed on calm air | none | none | before | before | none |
| 9 | usual | any | any | any | any | any | before | before | before | before | none |
| 10 | always high (70 % or more, and this is the usual level) | any | any | any | no | none | before: router and line, busy channel, one number | before | before | before | before: `f_busy`, `f_airtime` |
| 11 | always high | any | any | any | yes | any | before: none | before | before | before | before |
| 12 | unknown: no reading, or less than half an hour on this channel | any | any | any | any | any | before: only the fixed limits | before | before | before | none |

More states of the rows above:

| State | Row | Reason |
|---|---|---|
| A few minutes of the time are under 20 %, and the outage is in one of them | 1 | the start limit starts a busy time, the lower limit ends it |
| The outage starts in the busy time and goes on long after it | 9 | the smaller part is in the busy time |
| The channel changes or the host roams in the busy time | 12 or 9 | each frequency has its own usual level; the busy time ends at the change |
| The busy time is half of the session or more | 9 or 10 | then this is the usual level: only the fixed limits hold |
| The recording has a hole in the busy time | 1 on each side that has 5 minutes; 9 in the hole | nobody measured the channel in the hole |
| The readings come each second in the busy time (task 0558) | as without them | each minute counts once, for any number of readings |
| Another Wi-Fi path of this host sends much, or runs our speed test | 7, 8 | it is our own load on the air |
| The link is lost with a timeout only (no message of the access point), and the channel is busy (raised, or always high) | as without the timeout | a timeout says that this host heard no answer; a busy channel gives the same. A message of the access point is proof, as before |
| The same, and the channel is not busy or has no reading, also with a weak signal | before: network, high | the weak signal belongs to task 0656 |
| The outage is on a cable | before | the channel says nothing about a cable |
