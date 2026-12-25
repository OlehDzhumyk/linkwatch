# Store: files of the data folder and accepted limits

For developers. The limits that a user meets are in [LIMITS.md](LIMITS.md).

The store (`crates/lw-store`) writes the files of a session. Sections 1 to 4 list the limits that a
review found and that the project accepts, each with its reason. Section 5 lists all files of the data
folder. The thresholds and their reasons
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

## 5. The files of the data folder

Source: the code at base ec6a67a9 (task 0856). The data folder is `data_dir` of the config
(`/var/lib/linkwatch` with a package). The packages keep it when a person removes linkwatch, also at
a purge.

How to read the table:

- **Who deletes it**: "nobody" means that no code deletes the file. Only a person does.
- **Retention**: the pass of `crates/lw-store/src/retention/`. It runs only with `[storage.retention]`
  set. It deletes day files and written evidence bundles, and nothing else. No code deletes a session
  folder.
- **Pack**: the support pack. It never holds a file as it is. "Results" means that the pack has
  results made from the file, after the redaction.
- **Bundle**: the evidence bundle of one incident or mark.

### 5.1 In each session folder `<session>/`

| File | Content | Who deletes it | Pack | Bundle |
|---|---|---|---|---|
| `meta.json` | session id, start, host name, version, point, label, note, config, facts of the host (`SessionMeta`) | nobody | results | no |
| `samples-<day>.jsonl`, then `.jsonl.gz` | one line for each tick (stream `samples`) | plain file: the store after the gzip; plain file and `.gz`: retention | results | lines of the window |
| `events-<day>.jsonl[.gz]` | events (stream `events`) | as `samples` | results | lines of the window |
| `wifi-<day>.jsonl[.gz]` | Wi-Fi records (stream `wifi`) | as `samples` | results | lines of the window |
| `host-<day>.jsonl[.gz]` | records of the measuring host (stream `host`) | as `samples` | results | lines of the window |
| `speed-<day>.jsonl[.gz]` | speed tests (stream `speed`) | as `samples` | results | no (ADR 0018 D3) |
| `heartbeat` | the last time when the monitor was alive, and the boot | nobody; each beat replaces it | no | no |
| `summary.json` | the summary that the store writes at the close of the session | nobody; the next close replaces it | no | no |
| `addr_salt` | the salt of the address hashes, mode 0600 (section 4) | nobody | no | no |
| `daily/<day>.json` | the summary of one UTC day (`DailySummary`) | nobody, also when retention deleted the day. The key `storage.retention.daily_max_age_days` promises it, but no code reads the key (task 0860 corrects this) | no | no |
| `evidence/index.json` | the list of bundles: key, window, state, paths, report part | nobody | picks the bundles of the listed incidents | is the index |
| `evidence/<key>.json.gz` | one bundle; `<key>` starts with `outage`, `report` or `mark` | retention | yes: `admin` gets it as written, `isp` and `landlord` a short time line | is the bundle |
| `evidence/<key>.head.json.gz` | the first part of the bundle of a long outage | the store after it handles the bundle | no | its lines go into the bundle |
| `evidence/read/<key>` | empty; a person read the bundle | nobody | no | no |
| `*.tmp` in the session folder and in `evidence/` | a write that a crash stopped | the next open of the session; for `evidence/` also a pass over a closed session | no | no |
| `*.tmp` in `daily/` and in `evidence/read/` | a write that a crash stopped | nobody; the next write of the same file replaces it | no | no |

### 5.2 In the data folder itself

| File | Content | Written by | Who deletes it | Pack | Bundle |
|---|---|---|---|---|---|
| `.lock` | empty; the lock of the one writer | the store at open | nobody | no | no |
| `.retention-state.json` | clock state and reserved days of retention | the retention pass | nobody | no | no; its presence turns a missing day from `gap` into `not_kept` |
| `control.json` | the chosen point, label and note | the service, after a switch in the web UI | nobody; the next switch replaces it | no (the pack reads `meta.json`) | no |
| `evidence-level.json` | the level `deep` and its end | `linkwatch level deep`, the web UI | the service at its end; `linkwatch level deep --off`; the web UI | no | no |
| `marks/in/<time>-<pid>.json` | one request of `linkwatch mark` | the CLI | the service when it reads it (each 5 s) | no (the mark is an event) | no |
| `marks/in/<time>-<pid>.result` | the answer to that request | the service | the CLI after the read; else the service after 60 s | no | no |
| `.digest-state.json` | the last period with a digest | the service, only with a digest set in `[alerts]` | nobody | no | no |
| `web-guests.toml` | kind, label, times and SHA-256 hash of each browser key, mode 0600 | the service, only with the web UI | nobody; the service removes entries | no | no |
| `web-home.toml` | the home network: MAC of the router, SSIDs, hashes of declined networks, mode 0600 | the service, only with the web UI | nobody | no | no |
| `calibration.json` | idle baseline of the host and its paths; no analysis reads it | `linkwatch calibrate` | nobody; the next run replaces it | no | no |
| `cve-cache.json` | answers of the CVE lookup, valid for 24 h | the web UI, feature `cve` | nobody; the oldest entry goes at the entry limit | no | no |
| `kev-cache.json` | CVE ids of the CISA KEV list, valid for 24 h | the web UI, feature `cve` | nobody; the next fetch replaces it | no | no |
| `cve-bundle.json.gz` or `cve-bundle.json` | CVE records for a host with no Internet | a person; linkwatch only reads it (feature `cve`) | nobody | no | no |
| `cve/records.json.gz`, `cve/kev.json` | records of the new CVE check | library code of feature `cve`; no command and no page calls it yet (task 0620) | nobody | no | no |
| `cve/bundle.json.gz` | offline records of the new CVE check | a person; the library only reads it there (task 0620) | nobody | no | no |
| `.linkwatch-write-test` | one byte; tests the right to write | `linkwatch check` | the same check at once | no | no |

A crash can leave a temporary file beside a file of this table. The next write of the same file
replaces or removes it: `<name>.tmp`, `.evidence-level.json.tmp`, `.web-guests.toml.new`,
`.web-home.toml.new`; in `cve/` when it is older than 1 h. Nobody deletes a temporary file in
`marks/in/` (its name starts with a dot).

Files outside the data folder are not in this table: the config, `web-credentials.toml` and the
systemd drop-in of `linkwatch level`.

Not built: the device history file (task 0691) and `console.toml` with `meters.toml` (tasks 0717 to
0719). Each of these tasks adds its row here.
