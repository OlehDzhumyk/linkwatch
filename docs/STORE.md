# Store: accepted limits

For developers. The limits that a user meets are in [LIMITS.md](LIMITS.md).

The store (`crates/lw-store`) writes the files of a session. This page lists the limits that a
review found and that the project accepts, each with its reason. The thresholds and their reasons
are in `crates/lw-store/src/limits.rs`.

## 1. One extra heartbeat after a stall

Source: review 0497 r1 f3.

The heartbeat loop (`crates/lw-run/src/background.rs`) sets the next beat to the later of
"last due time + `heartbeat_s`" and "now". After a stall longer than `heartbeat_s`, it writes one
heartbeat at once and one more at its next turn. The comment "no burst" there means "at most one
extra line".

Reason to accept: a heartbeat line only marks a time when the monitor was alive. The restart gap
uses the latest heartbeat (the `heartbeat` file and the last line before a `start`), and no
analysis counts heartbeat lines. One more line costs some bytes and changes no result.

## 2. A clock step of exactly one day

Source: review 0497 r1 f4. Constant: `STEP_DAYS`.

A day file more than one day ahead of the day of a record is from a clock step. A step of exactly
one day forward and back is no step: it looks the same as a real midnight. The file of day D is
compressed at the step, and the rest of day D goes to the file of day D+1.

Reason to accept: no line is lost, and a reader orders the lines by their time. Only the daily
summary of day D misses those lines. To tell this step from a real midnight, the writer needs a
second clock (CLOCK_BOOTTIME) in this rule.

## 3. A stop during a long gzip can take more than 20 s

Source: review 0497 r3 f1. Constants: `CLOSE_COMPRESS_WAIT`, `OPEN_COMPRESS_WAIT`; for the
evidence bundles `STOP_BUNDLE_WAIT` (`crates/lw-run/src/session_run.rs`) and `EXIT_WAIT`
(`src/main.rs`).

The service has `TimeoutStopSec=20` (`deploy/linkwatch.service`). A stop waits at most 10 s for
the running gzip. A writer step that waits for the gzip of the day file it opens holds the stop
for 10 s more. systemd can then kill the process during the gzip wait.

The bundle wait adds nothing to a long gzip: it ends 10 s after the request to stop
(`STOP_BUNDLE_WAIT`), so a longer close leaves no time for it. Then the web server has at most 7 s.
At the end the process waits at most 2 s (`EXIT_WAIT`) for the work that still runs, also for a
bundle.

Reason to accept: the writer flushes and fsyncs every file before it waits for the gzip, so no
written line is lost. The next open removes the temporary file of the killed gzip. A bundle that
is not written has its `pending` entry; the next start removes the temporary file in `evidence/` and
writes the bundle, also of a closed session, until 1 h after the end of its window. The records
that the writer could not write are counted lost (a `DroppedRecords` event, or the close log line
when the events file is the one that waits).

Limit: the close releases `.lock` while the bundle jobs of the process can still run. A second
process that a person starts by hand on the same data folder can then work on the same bundles: a
bundle can be written two times, or an entry can keep a wrong state. The service has one process, so
this does not occur there.

## 4. The salt file `addr_salt` can test addresses

Source: tasks 0225 and 0687. File: `crates/lw-store/src/addr_salt.rs`.

A session has a file `addr_salt` (128 random bits, mode 0600) when linkwatch saw a public address in it: with
`targets.stun` (the address that a server saw), or with `router.enabled` (the outside address that the router says
over UPnP; it can also be a private one). Both use the same file. A
`public_addr` event holds the first 16 hex digits of SHA-256(salt || address). Who holds the salt
and the events can test every IPv4 address (2^32 hashes, seconds of work) and find the
address.

Reason to accept: the salt never leaves the host. It is not in `meta.json`, and no API answer,
support pack, guest view or evidence bundle reads the file (a guest view also clears the hash).
The hash only lets the analysis tell "the same address" from "another address" across a restart
of the same session. A person who can read the session folder can read the host anyway. A damaged
salt file is an error and is not replaced: a new salt would make every hash look like a change.
