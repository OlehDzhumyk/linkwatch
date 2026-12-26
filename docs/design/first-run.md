# First run: start check card and baseline card (task 0419, step 1)

Status: built (tasks 0419 and 0447 are done); accepted by the owner, 2026-12-08.
Contract: §2 to §4. History: §5 to §8 (the plan, the tests and the questions of the build).
Task: [tasks/done/0419-canary-first-run.md](../../tasks/done/0419-canary-first-run.md).
Fits: [EVIDENCE-AND-CANARY.md](EVIDENCE-AND-CANARY.md) §3 steps 3-5,
[first-screen.md](first-screen.md) (0270), [web-token.md](web-token.md) (0440, ADR 0014),
[web-pairing.md](web-pairing.md) (0443).

Fixed limits:

- No new `Verdict`, cause or `Attribution` value; the analyzer is frozen.
- The rule sources are the existing `check` (`crates/lw-check/src/lib.rs:58`) and its readiness
  advisor (`readiness::assess`, `crates/lw-check/src/readiness.rs:37`), and the existing report
  (`ReportResponse.ifaces[]`, type `ReportIface`). This task adds no threshold and no judgment
  word ("good", "weak"); it formats what these sources give.
- A failed or slow start check never stops the measurement.

## 1. The old "Done when", line by line

| # | Old line (short) | Status | Proof or replacement |
|---|---|---|---|
| 1 | Token made on the first start, in the data dir, mode 0600 | replaced | 0440 (ADR 0014): the postinst makes `/etc/linkwatch/web-credentials.toml`, 0640 `root:linkwatch`, 26 chars `a-z2-7` (`crates/lw-config/src/credentials.rs:10`, `:17`, `:272`; `packaging/deb/postinst:16-24`). Not the data dir: the service must not own the file that holds the owner secret (web-token.md §2) |
| 2 | `linkwatch url` prints the local and LAN link, or names the `listen` line | replaced | `sudo linkwatch web token` (0440), `--qr` (0444, `src/cli/web_token.rs:305`), the listen move asked from the running service (0445). Sign-in of more browsers: pairing (0443 step 2) |
| 3 | The service runs the preflight at start; the web UI shows it in a first-run card with the `fix:` lines | left | §2, §3, §4 |
| 4 | After 15 min the card shows a baseline per path in plain words (EN, UK), from the existing report | left | §2.3, §4 |
| 5 | Test that fails on master: first start writes a 0600 token file; `url` prints it | replaced | 0440 tests: `crates/lw-config/src/credentials_tests.rs:105`, `:130`, `:174`; `packaging/check-deb.sh:50-55`. New user-visible tests: §6 |
| 6 | `packaging/check-deb.sh` and `docs/INSTALL.md` match; security review of the token path | split: done + left | Done: the token path (`check-deb.sh:50-55`, `docs/INSTALL.md:72-75`, reviews `reviews/2026-12-08-0440-*`, `-0444-*`, `-0445-*`). Left: `docs/INSTALL.md` §5-6 names the start check card |
| 7 | Web UI chain: not parallel with another UI task; UI check, build, commit `dist` | left | Process rule; it stays in the new "Done when" |
| 8 | Shared files append-only, a list of 15 files | replaced | A shorter list: only the shared files that this spec touches (§5) |
| 9 | Owned files, a list of 23 files | replaced | The files of §5 |

Count: done 1 (line 6, token part), replaced 5 (lines 1, 2, 5, 8, 9), left 4 (lines 3, 4, 6 INSTALL
part, 7).

## 2. Flow

### 2.1 Start check at service start

1. `linkwatch run` starts. Before it calls `run::run`, the binary spawns the start check task
   (`src/cli/start_check.rs`, new). The measurement does not wait for it.
2. The task runs `check::check_at_start(&cfg)` (new, `crates/lw-check`): the same items as
   `check::check`, with these differences. `linkwatch check` itself does not change.
   - No web port item. Reason: `web_port` binds the port for a moment
     (`crates/lw-check/src/preflight_local.rs:103`); at service start this races with the web
     server bind and can leave the UI down for the whole run.
   - No Wi-Fi scan trigger, also not from "Check again". The "wifi scan <iface>" item is one
     `INFO` line: the scan part runs only with `linkwatch check`. Reason: a scan takes the radio
     off its channel, the run does not mark it (`scan_active`), and the analyzer could blame the
     Wi-Fi for the observer's own action.
   - No "target network" item about the next start. The other "target network" items stay.
     Reason: the service has its session already; the item compares with the session that is
     being written, and its fix "join its network before the start" is wrong in a card.
3. The task gives the items to `readiness::assess` (no change). It converts the result to the web
   type `StartCheck` (§3) in the binary, as `cli/wire.rs` does for the token file: lw-web does not
   import lw-check.
4. Time limit: `limits::START_CHECK_TIMEOUT_S = 60`. Reason: `check` has its own per-probe
   timeouts and ends in about 10 s on the lab; 60 s covers a slow router port probe. On timeout
   the phase is `timed_out`.
5. The task logs one journal line: `start check: GO|GO WITH CAVEATS|NO-GO; top action: <fix>`,
   then one line per blocking item. So a host with `--no-web` or with a locked UI still has a
   record. The line never holds the token (the token file item has no secret, test 5).
6. The result goes into a `tokio::sync::watch` channel. The web frontend gets the receiver and a
   re-check function in `WebRouterOpts` (§3). With `--no-web` only the journal line exists.

The check runs with the service user and its capabilities. So its result can differ from the
manual `sudo -u linkwatch ... check`. This is correct: the card shows what the service itself can
do.

### 2.2 Check again after a fix

1. The person fixes a line (for example turns off Wi-Fi power save).
2. The person presses "Check again" in the card (owner only).
3. `POST /api/start-check` runs `check_at_start` again through the re-check function. One run at
   a time (409 while one runs). A run that passed the time limit and still runs keeps the one run:
   `can_recheck` is false and the 409 names the device command. A refused request takes no rate
   slot. At most one start per 30 s (`limits::START_CHECK_MIN_GAP_S = 30`,
   reason: a check sends pings and port probes; a person needs one run per fix). The new result
   replaces the old one; `at` shows its time.
4. Without owner access (`Access::Open`, a guest of 0443 step 3) the button is not shown. The card
   names the device command.

### 2.3 Baseline after 15 min

1. For the first 15 min of the process (`limits::FIRST_RUN_BASELINE_S = 900`, the number of the
   old "Done when"), the card says "linkwatch keeps watching; the first summary comes at {t}",
   where {t} is `first_run.baseline_at`.
2. From then, the card shows one line per path. The UI formats them from `state.liveReport`
   (already loaded for the hero, `src/web/ui/src/report.ts:379`): `availability_pct`, `episodes`,
   `longest_s`, `gw_rtt_med`, `net_rtt_med`, and `signal_med` for a Wi-Fi path. No Rust rule.
3. A path in `status.ifaces` with no report row, or with `ticks = 0`, gets the "no data" line.
4. The report covers the session (since `status.session.started`), so the line says "Since {t}".
   This is the session start, not the process start: a continued session is older.

### 2.4 When the card shows

The server decides (one place, lw-web `start_check.rs`); the UI only reads `first_run`:

- `first_run` is not `null` for the first 60 min of the process (`limits::FIRST_RUN_CARD_S = 3600`,
  reason: the baseline is visible for 45 min after it comes), or while the level is `no_go`.
- Both limits count from the process start, not from the session start, with a monotonic clock.
- `baseline_at` is the wall time of the process start + 900 s: the same value in every answer of
  one process. Exception: when the wall clock is set by more than `limits::CLOCK_SET_S = 5` s
  (NTP after a boot), the value moves with the clock. Reason for 5 s: the drift between the wall
  and the monotonic clock stays far below it.
- `null` otherwise, and for an older monitor (the field is absent).
- "Hide" in the card hides it in this browser until the next start (`localStorage` key with
  `first_run.baseline_at`; a per-viewer convenience, wrapped in `try`). After a clock set, a
  hidden card shows once more: accepted.

Every service start shows the card, not only the first install: an upgrade or a reboot is also a
moment when the host can change.

## 3. API shape

One field and one route. ts-rs types in `crates/lw-web/src/start_check.rs` (new), bindings in
`src/web/ui/src/api/`.

| Item | Type | Meaning |
|---|---|---|
| `StatusResponse.first_run` | `FirstRun \| null` | §2.4 |
| `FirstRun.phase` | `StartCheckPhase`: `"running" \| "done" \| "timed_out"` | state of the newest check run |
| `FirstRun.check` | `StartCheck \| null` | the newest finished result; kept while a re-check runs |
| `FirstRun.baseline_at` | `string` (RFC 3339) | process start + 900 s; names this start (§2.4) |
| `FirstRun.baseline_ready` | `boolean` | the process runs 900 s or longer (server monotonic clock, not the browser clock) |
| `FirstRun.can_recheck` | `boolean` | owner access, a re-check function exists, and no run is alive |
| `StartCheck.level` | `CheckLevel`: `"go" \| "go_with_caveats" \| "no_go"` | `ReadyLevel` |
| `StartCheck.at` | `string` (RFC 3339) | end time of this check run |
| `StartCheck.items` | `Array<StartCheckItem>` | `Readiness.top` first, then `Readiness.items` |
| `StartCheckItem` | `{ code: string, spoils: string, evidence: string, fix: string, blocking: boolean }` | `ReadyItem` as it is |
| `StartCheck.lines` | `Array<StartCheckLine>` | every `WARN` and `FAIL` item of the check, in check order: the `fix:` lines of the CLI |
| `StartCheckLine` | `{ level: "warn" \| "fail", name: string, detail: string, fix: string \| null }` | `Item` as `check::print` shows it |
| `POST /api/start-check` | body `{}`; 202 `{ "phase": "running" }`; 409 running; 429 with `Retry-After`; 403 no owner | `api/auth.rs` `require_post_auth` and `rate_limited` (exist) |

`first-screen.md` §5 rows `FirstRun.check`, `.fixes`, `.baseline` are replaced by this table.
Reasons: the `fix:` texts of `check` are English strings, not `Msg` codes, so `Array<Msg>` would
need a code per check line; the baseline needs no Rust because the report is already in the UI.

Hand-over to 0435: the canary mark reads `StartCheck.level`. The binary owns the `watch`
channel, so 0435 can pass a clone into `run` for the alert path. 0419 writes no session event.

## 4. UI: where the card sits and its words

Place on the Now view: inside the hero, below the next step and the alert and last-outage lines,
above **Details** (first-screen.md §3 case D). New element `<section id="first-run">` between
`#hero-last` and `#hero-details` in `src/web/ui/index.html`. The card never changes the title,
the first sentence or the next step of the hero: those stay with 0270 and 0435. A `no_go` level
makes the canary mark "not healthy" through 0435, not through this card.

Layout (top to bottom):

1. Title and check time: `first_run.title`, `first_run.checked_at`.
2. Level sentence: `first_run.running`, `.go`, `.caveats`, `.no_go` or `.timed_out`.
3. When there are items: `first_run.top` and the top item fix (monospace), its `spoils` and
   `evidence` below in small text; then `first_run.also` and the other items.
4. `first_run.lines` (a closed `<details>`): every `StartCheckLine`, `FAIL` first, with its fix.
5. Button `first_run.again` when `can_recheck`; else `first_run.no_control` with the command.
   While `phase` is `running`, show neither.
6. Baseline: `first_run.watching` before `baseline_ready`; after it `first_run.since` and one
   line per path.
7. `first_run.hide`.

The `spoils`, `evidence`, `detail` and `fix` texts come from `check` and are English in 1.0, as in
the CLI. In the UK UI they keep `lang="en"`. All text goes in by `textContent`, never HTML.

Path label: `strip.wifi` or `strip.cable` (exist, 0270) and the interface name: "Wi-Fi (wlan0)".
A path with no role: the name only. Numbers use the existing formatters (`fmtDur`, `ms` in `format.ts`).

| Key | EN | UK |
|---|---|---|
| `first_run.title` | Start check | Перевірка під час запуску |
| `first_run.checked_at` | Checked at {t} | Перевірено о {t} |
| `first_run.running` | Checking this device… | Перевіряємо цей пристрій… |
| `first_run.go` | Nothing found that spoils a conclusion. | Не знайдено нічого, що псує висновок. |
| `first_run.caveats` | The measurement works. Some conclusions will be weaker. | Вимірювання працює. Деякі висновки будуть слабшими. |
| `first_run.no_go` | A blocking problem. Fix it first: until then, no answer here blames the network. | Блокувальна проблема. Спершу виправте її: доти жодна відповідь тут не звинувачує мережу. |
| `first_run.timed_out` | The start check did not finish. Run it on the device: | Перевірка під час запуску не завершилася. Запустіть її на пристрої: |
| `first_run.top` | Do this first: | Спершу зробіть це: |
| `first_run.spoils` | Spoils: {s} | Псує: {s} |
| `first_run.evidence` | Found: {s} | Знайдено: {s} |
| `first_run.also` | Also: | Також: |
| `first_run.lines` | Check lines with a fix ({n}) | Рядки перевірки з виправленням ({n}) |
| `first_run.again` | Check again | Перевірити ще раз |
| `first_run.again_wait` | Check again in {s} s | Перевірити ще раз через {s} с |
| `first_run.no_control` | To check again, run on the device: | Щоб перевірити ще раз, виконайте на пристрої: |
| `first_run.watching` | linkwatch keeps watching. The first summary per path comes at {t}. | linkwatch і далі стежить. Перший підсумок для кожного шляху буде о {t}. |
| `first_run.since` | Since {t}: | З {t}: |
| `first_run.path` | {path}: answered {pct} of the time; outages: {n}, longest {d}. Router replies in {gw}, internet in {net}. | {path}: відповідав {pct} часу; збоїв: {n}, найдовший {d}. Роутер відповідає за {gw}, інтернет — за {net}. |
| `first_run.path_clean` | {path}: answered {pct} of the time, no outages. Router replies in {gw}, internet in {net}. | {path}: відповідав {pct} часу, збоїв не було. Роутер відповідає за {gw}, інтернет — за {net}. |
| `first_run.signal` | Signal {dbm} dBm. | Сигнал {dbm} дБм. |
| `first_run.no_value` | no value | немає даних |
| `first_run.no_data` | {path}: no data yet. This path has not answered since the start. | {path}: даних ще немає. Цей шлях не відповідав від запуску. |
| `first_run.not_connected` | {path}: not connected. Plug in the cable: linkwatch measures the path as soon as it has a link. | {path}: не підключено. Під'єднайте кабель: linkwatch почне вимірювати цей шлях, щойно з'явиться зв'язок. |
| `first_run.not_connected_wifi` | {path}: not connected. The device has joined no Wi-Fi network: join one in the system settings (the check lines show the command). linkwatch never asks for the Wi-Fi password. | {path}: не підключено. Пристрій не приєднаний до жодної мережі Wi-Fi: приєднайте його в налаштуваннях системи (команду показують рядки перевірки). linkwatch ніколи не питає пароль Wi-Fi. |
| `first_run.wait_report` | The summary is being prepared. | Підсумок готується. |
| `first_run.hide` | Hide | Сховати |

The command in `timed_out` and `no_control` is
`sudo -u linkwatch linkwatch --config /etc/linkwatch/linkwatch.toml check` (`docs/INSTALL.md`
§5), not translated.

## 5. Files per round, and collisions

Round 1 (one worker, Sonnet; full CI): Rust and generated types.

- `crates/lw-check/src/start.rs` (new: `check_at_start`), `crates/lw-check/src/lib.rs` (one
  `mod`, one `pub use`; append-only).
- `src/cli/start_check.rs` (new: spawn, timeout, journal line, `Readiness` → `StartCheck`,
  re-check function), `src/cli/mod.rs` (one `mod`), `src/cli/wire.rs` (opts field),
  `src/main.rs` (`Cmd::Run`: spawn before `run::run`).
- `crates/lw-web/src/start_check.rs` (new: types, holder, `first_run` rule of §2.4, route),
  `start_check_tests.rs` (new), `lib.rs` (opts field, state), `api/mod.rs` (route), `api/live.rs`
  (status field), `limits.rs`, `api/tests/ts_bindings.rs`.
- `src/web/ui/src/api/` (generated: `FirstRun`, `StartCheck`, `StartCheckItem`, `StartCheckLine`,
  `StartCheckPhase`, `CheckLevel`, `StatusResponse`).
- `CHANGELOG.md` (Unreleased, append).

Round 2 (one worker, Sonnet; UI chain, after round 1): the card.

- `src/web/ui/index.html`, `src/web/ui/src/first_run.ts` (new: pure formatter and render),
  `now.ts` (one call), `client.ts` (POST), `locale_en.ts`, `locale_uk.ts`, `style.css`,
  `src/web/ui/test/views.mjs`, `src/web/ui/dist/`.
- `docs/INSTALL.md` §5-6 (the card, and that the service runs the check itself),
  `docs/design/first-screen.md` (§5: pointer to §3 here), `CHANGELOG.md`, `tasks/done/0419-*.md`.

Collisions:

| Other work | Its files | Shared with 0419 | Rule |
|---|---|---|---|
| 0443 step 2 (in flight) | `crates/lw-web/**`, `src/main.rs`, `src/cli/**` | round 1: `crates/lw-web/src/{lib.rs,limits.rs,api/mod.rs}`, `src/main.rs`, `src/cli/mod.rs`, `src/cli/wire.rs` | Round 1 starts after 0443 step 2 merges |
| 0443 step 3 | `crates/lw-web/**`, `src/main.rs`, `src/web/ui/src/{measure.ts,locale_*.ts}`, `dist` | both rounds | Not parallel: one UI chain; 0419 rounds go before or after step 3, never beside it |
| 0326 round 2a | `crates/lw-store/**`, `crates/lw-config/**`, `crates/lw-run/src/{session_run.rs,tick.rs}`, one `mod` line in `crates/lw-check/src/lib.rs` | `crates/lw-check/src/lib.rs` (append lines only), `CHANGELOG.md` | May run beside round 1; merge by task id, 0419 rebases and keeps both added lines |

0419 touches no file of lw-store, lw-config, lw-run, lw-live or lw-model.

## 6. Tests (one row per case; "wrong build" = the defect the row catches)

Route and holder tests in `crates/lw-web/src/start_check_tests.rs` (fake check function, fake
clock, `test_util` router); binary tests in `src/cli/start_check.rs`; UI tests in
`src/web/ui/test/views.mjs` (fake DOM).

| # | Case | Expect | Wrong build it catches |
|---|---|---|---|
| 1 | Preflight fails at start: fake check gives `NO-GO` (`icmp_permission`, `blocking`) | `first_run.phase = done`, `check.level = no_go`, top item fix present; live ticks still grow; journal line starts `start check: NO-GO` and holds the fix | NO-GO stops the run; the card hides a NO-GO; NO-GO shown as GO |
| 2 | Check output changes after a fix: fake gives `NO-GO`, then `GO`; owner `POST /api/start-check` | 202; then `level = go`, `at` later than before, items empty | the card keeps the start result; a re-check does not replace it |
| 3 | Second POST while one runs; POST again within 30 s after it ends | 409; 429 with `Retry-After` | re-checks without a limit load the measuring host |
| 4 | POST without a cookie, with a cross-site `Origin`, under `Access::Open` | 401 / 403 / 403; the fake check function is never called; `can_recheck = false` under `Open` | anyone on the LAN starts checks |
| 5 | `Access::Locked` (bad token file at start) | `GET /api/status` is not 200 (sign-in page); the journal line holds the `web token` FAIL fix and no part of any secret | the card leaks data without a token; the log leaks the token |
| 6 | A path with no data at 15 min: `status.ifaces` has `wlan0`, `eth0`; report has `eth0` only, or `wlan0` with `ticks = 0` | `wlan0` line is `first_run.no_data`; `eth0` line has numbers | a missing path is silent; `NaN` or `0 %` that reads as an outage |
| 7 | Baseline time: 899 s and 900 s after the process start | `baseline_ready` false, then true | a baseline from 2 min of data; a browser clock decides |
| 8 | Card window: 3601 s after the process start with `go`; the same with `no_go` | `first_run = null`; then present | a NO-GO card goes away; the card stays for ever |
| 9 | The check never ends (test timeout 0) | `phase = timed_out`; the UI shows `first_run.timed_out` and the command | "Checking…" for ever |
| 10 | `check_at_start` with a test listener on the web port, and with the port free | no `web port` item in either; after the call a new bind of the free port succeeds | the start check takes the UI port |
| 11 | A `FAIL` line without a readiness code and level `go` (`no IPv4 address` has the code `iface_no_ipv4` since 0447) | the line is in `StartCheck.lines` and in the card's lines block; `level` stays `go` | `fix:` lines lost from the card; a new rule made in the UI |
| 12 | Older monitor: status without `first_run` | no card, no script error | the UI breaks on an older service |
| 13 | Evidence text `<img src=x onerror=alert(1)>` | shown as text | HTML injection into the owner's page |
| 14 | `--no-web`: the summary line from a `Readiness` with one blocker | `start check: NO-GO; top action: <fix>` | a host without web has no record of the check |
| 15 | Locale parity (`scripts/check-ui.mjs`) | every `first_run.*` key in EN and UK, no Russian-only letters | a missing UK text |

The user-visible test that fails on master: rows 1 and 6 (master has no `first_run` field and no
card).

## 7. Hit every surface

Entry points: CLI no new command (the journal line only), web API yes (field, route), live
monitor yes (the check runs in `run`). Verdicts: none new. Strings: UI keys EN and UK. API types:
yes, generated and committed. Features: no feature gate; `--no-default-features` passes. Docs:
`docs/INSTALL.md`, `first-screen.md` pointer, CHANGELOG. No ADR: no new decision beyond this spec
(owner question 1 may make one).

## 8. Owner questions

Owner 2026-12-08: yes to 1, 2 and 3. Question 3 is task 0447.

1. "Check again" button with `POST /api/start-check` (owner only, one run per 30 s)?
   Recommended: yes. Reason: the person sees the result of a fix at once, with no restart and no
   gap in the measurement. Alternative: no route; the card says "restart the service" (a gap) or
   the service re-checks every 10 min by itself (load on the measuring host with no person
   asking).
2. Show the card at every service start (60 min, longer for NO-GO), not only after the first
   install? Recommended: yes. Reason: an upgrade, a reboot or a moved device can change the host;
   "first install" needs a new stored flag for no gain.
3. `FAIL` lines without a readiness code (`interface not present`, `no IPv4 address`, a gateway
   that does not answer: `crates/lw-check/src/preflight_net.rs:47`, `:57`, `:84`) leave the level
   `GO`. Give them codes in `RULES` (`crates/lw-config/src/config/risks.rs:13`) in a small task
   before round 2? Recommended: yes, as its own task after 0326 round 2a (it owns lw-config).
   Reason: without it the card title and the 0435 mark say GO on a host with a dead path; this
   spec only shows the lines (row 11) and makes no rule.
   Done (task 0447): the codes `iface_missing`, `iface_no_ipv4` and `gateway_silent` change the level.
