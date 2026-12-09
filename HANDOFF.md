# HANDOFF

<!-- Read at the start of every session. Rewrite at the end of each wave, then run
     .claude/skills/coordinate/handoff-check.sh in the main checkout. Sections 1-6: max 80 lines.
     History: docs/process/history/handoff-2026-12.md, task files, CHANGELOG, git. No hand counters. -->

Updated: 2026-12-09 00:50 by coordinator thread 12 (night; owner asleep)

## 1. State
- master HEAD: b39c585eef61fd30555afc2a5ed651ec87e5ffa8 — CI: green at b39c585eef61fd30555afc2a5ed651ec87e5ffa8 (sugarlap) — on origin since: 2026-12-08 — last release: none
- Goal: linkwatch 1.0 (`docs/RELEASE-1.0.md`). Mode: coordinator plus waves of `delegate_task` workers;
  reviews by Opus, second family (gemini-4-neon) on verdict and risk paths. The lead does not code.
- Work items: `ak tasks next`, `ak tasks list`. Briefs: `.git/briefs/`. Reviews: `reviews/`.
- Wave 18 merged 0394 and 0399 (1bae17fc4d46ed0b7d3af633886b472be632173c, CI green; nits -> 0392, 0400). Wave 17 merged 0393 (63e319e521f71a2e4ad1ef24397f55df70c93e14; nits -> 0397), 0396 = redo of 0371 (1631a63, CI green 8232d75; six old musts closed by Opus trace check; old inputs as named rows go with 0394), 0222 (232fc4b47aa7bd4a6622309fa1db48add4e4671e; r1 f1 f2 closed by Opus re-check; f3 owner) and 0395 = redo of 0379 (t3/w15-0379, 3bc4fe8012bf06e2b80cc5b322f97b9c80e29c37; new task id per agent-kit advice, ak task 0199); old branch t3/w11-live-on-base deleted. Wave 16 merged 0390 (MIN_MEASURED_SHARE 0.05; r1 f1 owner question: sum over paths or best single path). Wave 15 merged 352b468 (0371 spec + stall_oracle, CI green), 0388 (round 3; r1 f1 and r2 f1 closed by ak review verify; f2 follow-up), 0389, 0391 (CI f2382b7), w14-cleanup 0132+0189+0246 (CI green, head above). Wave 12 merged 0383 (split from w11-live), 0353, 0212 (CI d52be8a), 0380, 0375 (CI 112e01a). Wave 13 merged 0198, 0199 (CI 3df1cc5), 0384, 0386, 0387 (CI aed31f5), 0385 (CI 2e3cb8b); local-k-a snapshot files edited by the coordinator for 0198 (one busy anomaly under 20 % removed). Arch review 12: `.git/handover/1-0-arch-review-12.md` (8/10; routed to 0384-0387, 0297). Local golden check on master (base f2d4921): ok, 968 tests (closes arch 11 f6). Wave 11 merged 0382, 0310, 0309 (CI 92e2009). Wave 10 merged 0381, 0278 (`verify-linkwatch` skill). Arch review 11 and the pre-release quality
  review: `.git/handover/1-0-arch-review-11.md` (findings routed to 0376, 0377, 0379, 0380, 0382, 0383).

- Owner decisions 2026-12-08 (questionnaire): N1 0371 spec approved with the recommended answers (Q1 `Closed`, Q6 delay from the first proof); N3/N4 0379 redo with a per-path open-run API field, new branch from master; N5 0388 one test-only round 3; N6 0383 share-of-time limit in `verdict::limits`; 0222 compare part only (advice in frozen lw-router after 1.0); 0261 the Sessions list reads the report when one exists; format additions allowed: 0297 null availability, 0376 pack readiness field, 0377 dBm text from the API.

- N2 answered by the agent-kit thread 2026-12-08: add `sh scripts/verify-linkwatch.test.sh` to `scripts/ci.sh` step "agent hook and script tests" and to `.github/workflows/ci.yml:94`; not an `ak check` gate (CI container has no `ak`). Also: ci.yml:94 lacks `test-handoff-check.sh` and `test-decision-log.sh`. Task 0389 (brief needs `Gate changes allowed:`).

- Lesson 2026-12-08: never put a merge or cherry-pick step in a worker brief (hook + classifier block it); the coordinator merges prerequisites to master first.

- Owner answers 2026-12-08 (questionnaire 2): 0390 share = best single path (task 0398); 0222 f3 polluted observer can neither confirm nor deny (task 0399); 0379 power save stays network; deep sweep not in ci/remote.conf, run in local Docker before a release and after stall-hold changes.
- Wave 19 merged 0312, 0314 (0712509730aa1ab1b2e1515067b117fedb39fd84, CI green) 0398 (r2 approve; nit -> 0403) and 0313 (approve; f1-f3 -> 0403; R4 row reworded). Lab trial run (owner 2026-12-08: allowed with CI on the same host; noise is wanted): dev .deb of 0712509 (static musl, built in local Docker, version string 0.13.0), session 20261208T112858Z started 11:28 UTC; Ethernet has no carrier, so Wi-Fi only. Observer incidents from CI load are expected in it.
- Wave 20 merged 0235 (IpAddr types), 0400 (compare and pack agree), 0401 (Now view server flags); nits closed or -> 0403; review 0400 f2, f3 -> task 0412 (p2, Opus). Lesson: do not set a worker task to `doing` on master (each merge then conflicts on the status line).
- Wave 21 merged 0397 and 0392 (f79d7887c190ffcadcef1199339586152a5eb718, CI green; nits -> 0403). 0224 approved by the owner; starts after 0412.
- Wave 22 merged 0412 (62610bdda402c833fc5ff3033328af6bd4b62774, CI green, pushed); r2 f1 -> 0413 (p2), f2 -> 0403. 0413 merged (r1 Opus approve 8/10); r1 f1, f3, f4 -> 0415 (p2), f2 -> 0414 (p3). 0402 merged after round 3 (r1 send back, r2 send back, r3 small: coordinator checked the diff, no third review); live start after our own test, live end = episode end. 0415 merged (r1 Opus approve 8/10); r1 f1-f3 -> 0416 (p2). 0416 merged (r1 Opus approve 9/10; nits -> 0414).
- Owner answers 2026-12-08 (IPv6, ADR 0012): Q1, Q2, Q4 as recommended; Q3, Q5 recommended defaults. 0228 may start. Wave 19 finish: 6370b1db498ca91e24d6ed0cb92a34acc6f46aa6, CI green.
- Owner 2026-12-08: macOS and Windows observers and an .rpm (no Flatpak) after 1.0: tasks 0404-0411 (estimate 12-16 tasks; 0405 capability masking is the accuracy risk). Rule now: when the portable way costs nothing extra, take it (ARCHITECTURE 3.4).
- Owner 2026-12-08 (focus shift): finish 0224 and 0414; then focus on all-evidence collection and the person journey from download to daily "internet canary" use. Analyzer scope frozen (layer + blame + inconclusive; no new cause names before 1.0). Design 0417 (Opus) re-plans the queue; owner approves.
- Owner questionnaire 2026-12-08: analyzer frozen; evidence per incident = kernel log + network service journal + raw sample window (no packets); alerts = web UI + ntfy push (no Telegram); summary = canary statistics view per day, week, month (not in alerts; an opt-in push digest at most; owner clarification); person = technical first, ready Pi image after 1.0. Owner correction 2026-12-08: canary = the always-on observation mode (phone / router / internet, when and how long; trusted because the canary is healthy), not an evidence level; levels are basic / diagnose / deep; router access is its own opt-in step (after 1.0 beyond router-audit); Wi-Fi password stays with the OS (0434: hot-add, zero-path start, check step). Design 0417 merged (4 rounds, r1 13 and r2 9 findings closed; tasks 0418-0435). Open owner question: journal access for 0423 (a recommended: systemd-journal group only at level diagnose, template hits only).
- 0224 merged 2026-12-08 (3 rounds; r1 8 and r2 6 findings closed; DNS evidence only from classes the host uses; never-answered class is unknown; relay SERVFAIL majority -> dns_provider).
- 0414 and 0418 merged 2026-12-08 (Opus r1 merge; follow-ups in task 0436).
- Queue: in flight 0421, 0422, 0425 (merge by id), 0326 step 1 (ADR only; owner yes before code). Next: 0420 (0414 is in), 0423 step 1. Collector briefs: grant compat_tests.rs, session-fields.txt, api-fields.txt, session_run.rs (spawn_tasks; design 4.1 says lib.rs: wrong) up front; periodic data = own Record, not EventKind. Release steps (0133): update `V=` in README and INSTALL. Then wave A per docs/design/EVIDENCE-AND-CANARY.md 4.1: 0418, 0420, 0421, 0422, 0425, 0326, 0423 step 1; UI chain 0420, 0270, 0419, 0434, 0435, 0427, 0261, 0376, 0403, 0429, 0428, 0432, 0433. Follow-ups for wave briefs: check owned files of 0226, 0228, 0152, 0376, 0403; regenerate EventKind.ts and dist after parallel merges. Release steps 0244, 0133; after 1.0: 0404-0411, 0426, 0430.

## 2. In flight
Plan to 1.0: `.git/handover/plan-1.0.md` (Opus, 2026-12-09): 26 IN tasks, 8 build waves + 1 fix wave + release; owner questions D1-D6 in §4.
| Task | Branch / worktree | T3 thread | Agent status | Next action |
|------|-------------------|-----------|--------------|-------------|
| 0326 round 2b (+0450) | t3/w45-0326-2b | w45-0326-2b (Opus) | round 3: review r1 f1-f10 (task 0450); perf measured: VmHWM 30.6 MB day 30, 33.8 MB day 60 | re-review on task 0450 (r2), local golden, merge with floor 320 MiB (D1 default) |
| 0451 spec pack | t3/w46-0451 | w46-0451 (Opus) | ADR 0018, evidence levels, mark and stats docs | Opus review; owner questionnaire D4 |
| 0152 batch 1 | t3/w47-0152-b1 | w47-0152 (Sonnet) | fs_ tests A14 B11 C5 C6 C7 | Opus review, merge |
| 0423 step 1 | t3/w48-0423-s1 | w48-0423 (Opus) | journal reader crate note | read note, merge; step 2 in W3 |
| 0443 step 3 | - | - | guest view (ADR 0017) | after 0326 2b (UI chain), W1 |

0449 merged 2026-12-09 (r2 Opus merge, 0 findings; f3 reverted: exact probe = later task). Pushed 0c6d9f0f, CI green. Lab runs a dev .deb of 1f1509ad since 2026-12-09 00:36 UTC (same session).
0419 done 2026-12-08 (rounds 1-2; open: 2 UI test nits in reviews r2, phone-width look on lab). 0447 merged (findings in 0449).

Owner waits (2026-12-08 evening):
- 0443 spec §14: owner yes to all 3 (2026-12-08 evening). Step 2 in flight; step 3 (guest, ADR 0017) after it.
- Lab: deploy a dev deb of master (web token command, terminal QR, 0442 split) and test the sign-in by QR; needs the sudo password (request_secret). CI runner on lab restarted: `ci-devices.sh check-net runner@lab`.
- 0442 done (rounds 1-3, fbedda8). 0445 merged (f44f1f5). 0446 merged 2026-12-08 (Opus r1 merge, 0 must; open nit f2 for the owner: accepting vpn_active does not silence target_network). gemini-4-neon quota out until about 2026-12-12 21:00 UTC: Opus reviews alone.
- Lesson 2026-12-08 night: a worker changed ci/remote.conf in temporary commits for extra CI runs (not on the branch). Briefs now say: never change CI files, not even temporarily.
- Lesson 2026-12-08: never put a rebase step in a worker brief either (classifier denies it; linked-worktree merges are blocked by the pre-merge-commit hook). Merge the partial branch to master, then a short round from master. ak allows 2 review rounds per model and task: a third review's findings go to a new task.

Restart in the new session: scheduled task `linkwatch night heartbeat` (every 2 h, bound to coordinator thread 12): delete it in the morning or re-bind it.

Held branches (do not merge, do not delete):
- `t3/w10-0371-design` (7d0eac7): 0371 spec and exhaustive check; merge only after the owner approves the spec.
- `t3/w8-tick` (27fe17b): 0371 rounds 1-3; kept parts listed in the 0371 task file.
- `t3/task-0340-on-base`: old OverrunHold code with open r2 musts; reference only.
- `t3/task-0316-f3` (keep one episode; do not merge); `t3/task-0320` (gate part, `core-tree` gate).
Unmerged, read only (owner decides): `t3/718c924f`, `t3/implement-task-0247`,
`t3/implement-task-0283`, `t3/implement-task-0292-on-base`, `t3/review-0316-f3-restart-episode`,
`t3/review-0322-verdict-refactor`, `t3/review-one-path-verdict-0323`.
Merged but dirty worktree (uncommitted test edits, kept): `t3/ed7720a7`.

## 3. Next (ordered)
1. Before the v0.14.0 tag: 0379 merged as 0395; 0297 item 1 (null availability, owner yes);
   `verify-linkwatch`; then 0244 (release candidate on the copied lab session), then 0133 (v0.14.0; deploy with the owner).
2. Next free tasks: few without owner decisions; see ak tasks list (0127, 0132, 0184, 0189, 0199-type leftovers).
3. 0371 implementation after N1. Then 0376, 0377 (owner yes); 0297 (owner yes); 0326 design; 0222 (touches frozen lw-router: owner).
4. RELEASE-1.0 rest: IPv6 0228 (+0224, 0226, 0235); A8 0198, A5 0261, A7 0222, A6 0152, A1 0310;
   C4 0309; S3-S4 (0270, 0278 done); R3-R7; Q2-Q4; release prep (O6).

## 4. Needs owner
| # | Question | Options | Default |
|---|----------|---------|---------|
| A7 | CI hosts skipped by `CI_HOST=auto` (lab, fox-lab) | fix / leave | leave (one host is enough) |
| A2 | Device CI runs the host gates (review 0327 f1, task 0302) | set `merge.ci_remote_command` / no | set it |
| A3 | `ak` in GitHub CI (needs a token for the private agent-kit) | token / no | no |
| A9 | 4 old stash entries (3 from 0292 gates, 1 scaffold WIP) and `w8ui-0361-red` | drop / keep | keep |
| A10 | Drop-rate bands differ: UI 0.5 and 2 per hour, pack 0.25 and 1 (found in 0347) | one band / keep both | keep both (refactor kept results) |
| D1 | 0326 2b floor RETENTION_MIN_BYTES | keep 320 MiB / 128 MiB | keep 320 MiB (merging with it; reversible) |
| D2 | 0228 IPv6 under the analyzer freeze | full ADR 0012 / collect only / after 1.0 | collect only |
| D3 | 0176 pack asks need incident groups | expose `groups` to pack_rules / key per Episode / after 1.0 | expose `groups` |
| D4 | Spec pack 0451 (bundle, levels, mark, digest, blinds removal) | one questionnaire / per task | one questionnaire |
| D5 | Release path | skip 0.14.0, go 1.0.0-rc.1 / 0.14.0 first | skip 0.14.0 |
| D6 | Device checks | one lab night with rc.1, Pi memory "not measured" in LIMITS / also a Pi run | lab night only |
| D7 | Drops proposed by plan | drop 0172, 0283, 0284, 0182; close 0441 / keep | drop and close |

## 5. Known traps (keep short; move stable rules to AGENTS.md)
- `ak merge --finish` needs `set -a; . .git/handover/ci-host.txt; set +a` first; without it CI runs on the Mac and fails (netlink).
- The global `coordinate` skill is the canon text: briefs are in `.git/briefs/` (not `.briefs/`), merge with `ak merge` (not merge-agent.sh), level 1 review is `.claude/agents/branch-reviewer.md` via `Agent` or an Opus `delegate_task`. Worker rules: `.claude/agents/worker.md` (added 2026-12-08).
- A small task (no brief) still needs a `.git/briefs/<id>.md` with a `Files you own:` line for `ak merge`.
- `ak review add` wants `fN: <kind> <CONFIRMED|PLAUSIBLE> <open|closed> <file:line> <text>`; it stops at round 2 (round 3 goes into the r2 file).
- After a rebase, the review gate needs `head` set to the equal commit (check with `git range-diff`).
- Local golden check: per-worktree target (0360), content-based file times (0366).
- `delegate_task` worktrees start from the parent's commit: every brief has `Base:` and the switch line.
- Report gate: exactly `NOT DONE: none`. Tasks gate: no `status: done` while a box is open.
- Owned files in a brief: backticked paths only. `ak privacy` runs inside the worktree.
- Laptop: about 5 workers; only one worker runs local Docker; refactors skip local Docker.
- Owner-only files (`.agent-kit.toml`, CI files incl. `scripts/ci.sh`): a patch in `.git/handover/`.

## 6. Pending
- gemini-4-neon quota spent 2026-12-08 02:00 (resets about 2026-12-13); Opus reviews go on. review pending: 0379 gemini-4-neon r2 re-check, after 2026-12-13 (Opus did the r2 re-check); w12-pack (r1, r2), 0383, w12-tests, w13 gemini-4-neon r1, after 2026-12-13 if they touch risk paths
- canon: no CHANGES.md rows after e3848da (checked 2026-12-08)
- Last architecture pass: review 12, 2026-12-08, 8/10 (`.git/handover/1-0-arch-review-12.md`); merges since: 6 (0380+0375, 0198+0199, 0384+0386+0387, 0385, 0371 spec, 0388+0389); arch review 14 done 7/10, no must (`.git/handover/1-0-arch-review-14.md`; f1 -> 0401, S1+f2,f3,f7 -> 0402, f4,S2-S4 -> 0403, f6 -> 0397); arch review 13 running (d52be8a..b48afe0a383700ece3b1a1bb7f0efb6be06127f3)
- round-1 must report: sent 2026-12-07; since: 0278 r1 0 musts (1 branch)
