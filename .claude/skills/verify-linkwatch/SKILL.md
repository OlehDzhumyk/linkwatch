---
name: verify-linkwatch
description: Run the built linkwatch daemon on a fake config in local Docker, check the live API and one report against exact expected values, and print one result line. Use before a release candidate check (task 0244), after a change to the run loop, the web API, the headline or the analyze report, or when tests pass but you doubt the whole program.
---

# /verify-linkwatch

Tests check parts. This skill checks the running program: build, daemon, live API, report.

## When to run it

- Before the release candidate check (task 0244).
- After a change to `lw-run`, `lw-web`, `verdict::headline` or `analyze` that tests may not see.
- Not while `ssh lab` records a live session: the check runs in local Docker on this machine only.
- One local-Docker job at a time per machine (it waits for an `ak heavy` slot).

## How to run it

1. Commit your work, or accept that the build takes the working tree with uncommitted files.
2. Run `sh scripts/verify-linkwatch.sh` from the worktree. It takes about 30 s with a warm build.
3. Read the last line. It names the commit (with `+uncommitted` if the tree had changes).

The script:

1. Builds `linkwatch` from a copy of the working tree, in the build folder of this worktree in
   volume `lw-target-local` (the folders of `scripts/verify-changed.sh`). It never runs an old
   binary: the run container checks the hash of the binary of this build.
2. Starts the daemon with `testdata/verify-linkwatch/linkwatch.toml` in its own container with
   no network. Inside it, it adds `dummy0`: a link with carrier and `192.0.2.2/24` that drops every packet.
3. Waits until `dummy0` has 25 ticks, then saves `GET /api/status` and `GET /api/report`.
4. Stops the daemon with SIGTERM, then saves `linkwatch analyze --json` and the Markdown report.
5. Compares the rows of `testdata/verify-linkwatch/expect.tsv` with the saved files.

## What linkwatch must say in the container

The container has no real Wi-Fi and no real Ethernet. That is the case under test, not a skip:

- `wlan0` does not exist: state `link_down`, finding `f_never_link`.
- `dummy0` has link and an address, but no probe gets an answer. The gateway never answered, so
  the state is `wan_down` (a gateway that never answers says nothing about the LAN).
- One path is measured: verdict `single_path`, headline code `single_health_no_wifi`, up 0.000%,
  one network incident, no observer incident.

No row for a session in which no path has link (`nothing_measured`, task 0383): the one config
has `dummy0` with link, and a second config needs a second daemon run (`testdata/verify-linkwatch/`
has one). Tests cover it: `verdict::tests::nothing_measured` (live, cached, JSON, Markdown) and
`a_session_without_a_measured_path_gets_the_web_headline_in_the_pack` (support pack).

`expect.tsv` holds the exact values: the verdict, the headline code, its arguments, the full
headline sentence (live API, JSON report, Markdown report), the path states and the episode.
It does not compare times, durations, the longest outage or host health.

## Pass and fail

- Pass, exit 0: `compare: 39 values, 0 wrong`, then `verify-linkwatch: ok on <commit>; evidence: <dir>`.
- A wrong value, exit 1: one line per row, for example
  `FAIL report.json verdict_summary: want "...", got "..."`, then `verify-linkwatch: FAIL on <commit>: a wrong value`.
- The daemon misbehaves, exit 1: one reason line, for example `the API did not answer within 20 s`,
  `the daemon did not stop within 15 s of SIGTERM`, or `the run took more than 180 s`.
- The check cannot run, exit 2: no Docker or `ak`, the build failed (last lines of the log), or a bad row in `expect.tsv`.

A FAIL is a finding about linkwatch. Do not change `expect.tsv` to make it pass. Change it only
for an intended behaviour change, and name the change in the commit message.

## Evidence

A new folder per run under `<git common dir>/verify-linkwatch/<UTC time>-<commit>/`, outside the
tree (`VERIFY_LINKWATCH_OUT=<dir>` names another one): `status.json`, `report.json`,
`analyze.json`, `analyze.md`, `daemon.log`, `build.log`, `run.log`, `compare.txt`, `commit.txt`,
`binary.txt`. Delete old folders when you need the space.

## Rules

- No private data: the config uses only documentation addresses (RFC 5737), the names `wlan0` and
  `dummy0`, and the container host name `verify-linkwatch`. Never put a real config, a LAN
  address, an SSID or a home path into `testdata/verify-linkwatch/`.
- Docker: only volume `lw-target-local`, the cargo registry `lw-cargo`, and the two containers
  of the run (`lw-verify-linkwatch-build-<pid>`, `lw-verify-linkwatch-run-<pid>`).
- The compare step has its own test: `sh scripts/verify-linkwatch.test.sh` (no Docker).
