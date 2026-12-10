# HANDOFF

<!-- Read at the start of every session. Rewrite at the end of each wave, then run
     `ak handoff check` in the main checkout. Sections 1-6: max 80 lines.
     History: docs/process/history/handoff-2026-12.md, task files, CHANGELOG, git. No hand counters. -->

Updated: 2026-12-10 04:00 by coordinator thread 12 (night run to 1.0, owner mandate 2026-12-10)

## 1. State
- master HEAD: 5004a2fc — CI: green at 5004a2fc (sugarlap) — on origin since: 2026-12-10 — last release: none
- Goal: linkwatch 1.0 (`docs/RELEASE-1.0.md`). Mode: coordinator plus waves of `delegate_task` workers;
  reviews by Opus, second family (gemini-4-neon) on verdict and risk paths. The lead does not code.
- Work items: `ak tasks next`, `ak tasks list`. Briefs: `.git/briefs/`. Reviews: `reviews/`.
- Lesson 2026-12-08: never put a merge or cherry-pick step in a worker brief (hook + classifier block it); the coordinator merges prerequisites to master first.
- Owner 2026-12-08 (focus shift): finish 0224 and 0414; then focus on all-evidence collection and the person journey from download to daily "internet canary" use. Analyzer scope frozen (layer + blame + inconclusive; no new cause names before 1.0). Design 0417 (Opus) re-plans the queue; owner approves.
- Owner questionnaire 2026-12-08: analyzer frozen; evidence per incident = kernel log + network service journal + raw sample window (no packets); alerts = web UI + ntfy push (no Telegram); summary = canary statistics view per day, week, month (not in alerts; an opt-in push digest at most; owner clarification); person = technical first, ready Pi image after 1.0. Owner correction 2026-12-08: canary = the always-on observation mode (phone / router / internet, when and how long; trusted because the canary is healthy), not an evidence level; levels are basic / diagnose / deep; router access is its own opt-in step (after 1.0 beyond router-audit); Wi-Fi password stays with the OS (0434: hot-add, zero-path start, check step). Design 0417 merged (4 rounds, r1 13 and r2 9 findings closed; tasks 0418-0435). Open owner question: journal access for 0423 (a recommended: systemd-journal group only at level diagnose, template hits only).

## 2. In flight
Plan to 1.0: `.git/handover/plan-1.0.md` (Opus, 2026-12-09): 26 IN tasks, 8 build waves + 1 fix wave + release; owner questions D1-D6 in §4.
| Task | Branch / worktree | T3 thread | Agent status | Next action |
|------|-------------------|-----------|--------------|-------------|
| 0500 | t3/implement-task-0500 | task 0500 r3 debounce (Opus) | r2 e2350c1c FULL GREEN; review r1 merge (no must); round 3 (last): f1 mid-run Unknown neutral in Debounce::feed (coordinator decision), f4 test | merge after r3; f2 f3 -> follow-ups; brief .git/briefs/0500-r3.md |
| 0502 | t3/task-0502-driver-reset-bound | task 0502 r2 live origin (Opus) | r1 RED 1/1867: live open_run still observer after 60 s; coordinator gave open_run.rs + open_run/** (0500 does not touch them); round 2 running | review when it reports; synthetic-three-paths -> follow-ups |
| 0501 | t3/web-per-ip-share-body-timeout | task 0501 (Sonnet) | ab4cc71d FULL GREEN; review r1 VERDICT merge (no must) | merge after 0498; CHANGELOG; f2 INSTALL.md proxy sentence at merge; f1 (IPv6 /64 share) -> follow-ups |
| arch review A/B/C | done | release arch review, 3 parts (Opus x3) | all "ready after musts": A 8/6/8/7/8/6, B 8/6/7/7/7/7, C 7/5/7/7/6/6; musts -> 0496-0499; shoulds -> after 1.0 list below |
| release security review | done | release security review (Opus) | APPROVED 8/10, no must; S5 -> ADR 0019 + task 0495 (after 1.0); shoulds -> task 0493, merged 2c479f0a (3 rounds, CI green 248 s) |
Merged 2026-12-10: 0498 (64266b0a; r2 merge; CI green sugarlap 415 s), 0497 (204a1131; 3 rounds, r3 merge; CI green on sugarlap 309 s after lab left the network mid-run), 0496 (031e71cd; r1 merge, f1/f3 -> 0502, f2/f4 known limits), 0499 (76c447a0), 0494 (527da423), batch 11 (a2f818d2; CI green on lab 669 s; rust-toolchain.toml pin, owner image step done by coordinator), 0493 (2c479f0a; review r2 merge, rest -> cleanup batch), 0491 (05c617ff; uevent alias, guest pack strict), 0490 (b9b57ff9), 0486 (41913d91; 4 rounds, rest -> 0491), 0479 (247315fe), 0226 (7c461160; follow-ups 0483), batch 6 (2a32f835; ak check fast green on master). 0427b (ed26c4fa; review recorded as 0427 r2; f4 decision: pack carries bundles of listed incidents only). batch 8 (66b1463e: 0326 2d bundle retention, 0483 f2 f6 f8; review 0326 r3; rest of 0483 after batch 7). batch 7 (35d6cb00: 0429 stats, 0428 marks, 0427 a2, 0483 f1; review 0428 r1, fix round r1; EventKind::Mark added, SpeedResult moved out of model.rs). batch 10 (4bb04ef8: 0483 rest; review 0483 r1; f5b and r1 f1 left in task 0483). 0489 (91dc1bed: pack rows from counted sessions, DNS router-or-upstream and relay headlines, assigned DHCP DNS words; review r1 f1 must fixed). 0462 (3b727f3b: IPv6 sample fields, collect only; review r1 f1 must fixed in fix round; neon review pending, quota, run on master later). batch 9 (fc9955e5: 0432 escalation advisor, 0433 playbooks; review 0432 r1, fix round r1 f1 f2 f4; f3 f5 nits dropped).
Release reviews done 2026-12-10: arch 16 (7/10) -> 0486, 0487, 0488 (after 1.0); quality (7/8/8) -> 0489, 0486, 0487. Next: after 0462: 0486 (Opus, privacy) and 0489 (Opus, pack accuracy), not in parallel if files overlap; 0484 + 0487 (Sonnet); security review; 0403, 0437, 0482 rest (one Sonnet batch); then release reviews (architecture, quality, security), 0244 rc replay, 0133 rc.1 (owner). Owner: 0152 filter step, CI image on lab and fox-lab, local Docker image (rustc 1.100.1). After 1.0: CVE check over open repositories.
Follow-ups for the cleanup batch (0403, 0437, 0482): b11 r3: "while the clock is new" still in kept.rs:193 (Msg f_retention_age_waits_slow), its locale key and lw-check -> "newly synced" everywhere; kept.rs:66-70 count bundles by `RetentionDeletion.bundle`, not by `bundle_*` rule names.; events.ts:70 also count `bundle_age`/`bundle_share` rows without the field as bundles (lab dev-build events, b11 r3 f2). 0494 r1 (reviews/2026-12-10-0494-claude-opus-5-5.md): f1 test that the sign-in paths answer the same for owner, guest and stale cookie; f2 web-token.md:158 wording; f3 INSTALL.md:350 and LIMITS.md: cookie rule and the unbounded many-address peer. 0498 r1 f2: repeater words EN only in ev.detail (needs the typed security note, arch C f8; after 1.0). 0497 r1 f2 (left day file stays plain after a 2+ day forward step), f3 (one extra heartbeat after a stall), f4 (1-day step goes to D+1 file); worker: FAILURE-SCENARIOS D-row for fs_d07 clock step, protect.rs future .gz never deleted by age (bounded, not filling), negative gap_s. 0499 LIMITS rows (report-0499.md "## LIMITS": MAX_CONNECTIONS 64, HEADER_READ_TIMEOUT 10 s, LimitNOFILE 4096). 0496: docs/INCIDENT-ATTRIBUTION.md suspend and overlap rows, threshold table; a_suspend locale text. 0497 r3 (reviews/2026-12-10-0497-claude-opus-5-5-r3.md): f1 CLOSE_COMPRESS_WAIT stop-budget doc in lw-store limits.rs:8; f2 test for the claim_for_append timeout path (DroppedRecords); f3 done in CHANGELOG. 0502: synthetic-three-paths line incident row. 0498 r2: f1 Unknown arm of target_watch.rs:106 also needs the subnet compare (gateway-less LAN to another gateway-less LAN gives a false high alert); f2 Wi-Fi target with no SSID never checks a rogue DHCP-gateway. 0500 r1: f2 hop-memory test needs an ICMP fake (CI host has no ping permission), f3 keep the reason of an unmeasured IPv4 tick (count field or one host event). local-k-a/b snapshots stale on master (coverage keys): refresh after rc.1. 0501 r1 f1: per-IP share by IPv6 /64.
After 1.0 from the arch review (.git/handover/arch-review-{A,B,C}.md): A f5 labelled nights + masking count, f6 Pi RSS; B f4 target count limits (u8 wrap), f5 stopped-disk event, f6 Sample::new, f7 heavy nice, f8 lw-live speed schedule, f9 lw-store lib.rs 500/500, f10 fail_file count; C f5 advisor bufferbloat wired RTT + one-path words, f6 advisor via Msg, f7 one minute fold, f8 typed security note, f9 pack min_tick_s, f10 freqToChannel parity. Cheap ones (B f4, B f5, C f9) may join the cleanup batch.
Merged 2026-12-10: 0496 (031e71cd; r1 merge, f1/f3 -> 0502, f2/f4 known limits), 0499 (76c447a0), 0494 (527da423), batch 11 (a2f818d2; CI green on lab 669 s; rust-toolchain.toml pin, owner image step done by coordinator), 0493 (2c479f0a; review r2 merge, rest -> cleanup batch), 0486 (41913d91; 4 rounds, rest -> 0491), 0470 (c766561b; r1 f1 must fixed in round 2, f2 spec exception); batch 3 = 0481, 0437 items 2 4 9, 0431 f9 (bc738bfc; r1 f1 must fixed in round 2); batch 5 = 0403 part A, 0482 part A (69ebf297); batch 4 UI = 0461 UI, 0261 UI, 0152 b3 UI, 0437 item 3, 0481 f7 (d08046f4; coordinator fixed 0461 r2 f1-f3); batch 2 = 0480, 0376, 0377 (a12d8d3b); 0461 (b71c779e; r1 open, f1-f8 -> 0481); batch 1 = 0465, 0467, 0473 (b567d883); 0294 (f556eea0); 0478 (fb938820); 0476, 0152 b3, 0261, 0477 (series 002b93f1, --plan --build); 0431 (2b20b783); 0435 part A (bd82a63e); 0474, 0475, specs 0226a + 0470 (5004a2fc); 0427a (9e816623; part a2 and b open). Rate limit 2026-12-10 01:xx-06:30 stopped 4 workers; resumed 08:05 in the same worktrees. Merged 2026-12-09: 0152b2, 0228, 0423, 0463, 0464, 0466, 0468, 0469, 0471.


Owner waits (2026-12-08 evening):
- Lab: dev .deb of b0689d14 installed 2026-12-09 14:37 UTC (session 20261208T112858Z continues). Night report: Wi-Fi 99.978% (3 outages 3-4 s), Ethernet 99.999%. Doubts: Ethernet ~4 h without link still shows 99.999%; 13:12 outage blamed on the observer at -61 dBm and 60% busy channel.

Held branches (do not merge, do not delete):
- `t3/w45-0326-2b-red` (fecfce4a): red proof of 0326 2b tests; delete after 0326 2b merges (owner or coordinator).
- `t3/w10-0371-design` (7d0eac7): 0371 spec and exhaustive check; merge only after the owner approves the spec.
- `t3/w8-tick` (27fe17b): 0371 rounds 1-3; kept parts listed in the 0371 task file.
- `t3/task-0340-on-base`: old OverrunHold code with open r2 musts; reference only.
- `t3/task-0316-f3` (keep one episode; do not merge); `t3/task-0320` (gate part, `core-tree` gate).
Unmerged, read only (owner decides): `t3/718c924f`, `t3/implement-task-0247`, `t3/implement-task-0283`, `t3/implement-task-0292-on-base`, `t3/review-0316-f3-restart-episode`, `t3/review-0322-verdict-refactor`, `t3/review-one-path-verdict-0323`.
Merged but dirty worktree (uncommitted test edits, kept): `t3/ed7720a7`.

## 3. Next (ordered)
Waves W1-W8 and release steps: `.git/handover/plan-1.0.md` §2 and §4. Next after the night wave: W1 = 0443 s3 (chain) + 0326 2c + 0436 after 0326 2b merges.

## 4. Needs owner
| # | Question | Options | Default |
|---|----------|---------|---------|
| - | Answered by the owner 2026-12-09 (questionnaire): D1 keep 320 MiB; D2 IPv6 collect only; D3 expose `groups` to pack_rules; D4 all 12 spec answers (a); D5 skip 0.14.0, go 1.0.0-rc.1; D6 one lab night only; D7 drop 0172, 0283, 0284, 0182, close 0441; D8 apply the CI Rust 1.100.1 patch; D9 24-hour; D10 accept; A2 yes (patch to write); A7 leave | applied in 6e88a27d (A2: owner edits `~/.config/agent-kit/projects/linkwatch.toml` per `.git/handover/A2-ci-remote-command.md`) | - |
| - | Answered by the owner 2026-12-09 (questionnaire 2): 0226 collect only (spec 0226a first); no-link time = not measured + coverage line (0470); USB tethering ignored by default (0471); 13:12 observer blame: investigate (0472) | applied | - |
| A3 | `ak` in GitHub CI (needs a token for the private agent-kit) | token / no | no |
| A9 | 4 old stash entries (3 from 0292 gates, 1 scaffold WIP) and `w8ui-0361-red` | drop / keep | keep |
| A10 | Drop-rate bands differ: UI 0.5 and 2 per hour, pack 0.25 and 1 (found in 0347) | one band / keep both | keep both (refactor kept results) |

## 5. Known traps (keep short; move stable rules to AGENTS.md)
- ak cfeccd7f (2026-12-10; 0146 skips a CI host that does not answer, 0219 `--plan --build`): CI_HOST=auto in ci-host.txt and `merge.ci_host = "auto"` (hosts: ~/.config/agent-kit/ci-hosts.conf). Since 8f853848: a conflict is resolved in the BRANCH worktree (`git -C <W> merge --no-ff --no-commit master`, resolve, `commit --cleanup=strip --no-edit`), then `ak merge --merge-resolution`; a must closes only by `ak review verify`, not "closed by hand". Project config (owner allowed): `merge.ci_host = "auto"`, `review.max_rounds = 3`. Image rust:1.100.1-bookworm has no clippy and runs as root: local golden = tests phase only; one lw-sense journal permission test fails as root (0474 code; give it to 0476 review).
- Local Docker: sdjournal 0.1.24 (0423) needs rustc 1.100.1; `deskd-dev-check` and `rust:1.100.0-bookworm` are 1.100.0. Use `rust:1.100.1-bookworm` (pulled 2026-12-09) for lab builds and checks; `verify-changed.sh` needs `IMAGE=` with clippy, or an owner image update.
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
- Workers: never a rebase, merge or cherry-pick step; never change CI files, not even in temporary commits (lessons 2026-12-08).

## 6. Pending
- gemini-4-neon quota spent 2026-12-08 02:00 (resets about 2026-12-13); Opus reviews go on. review pending: 0379 gemini-4-neon r2 re-check, after 2026-12-13 (Opus did the r2 re-check); w12-pack (r1, r2), 0383, w12-tests, w13 gemini-4-neon r1, after 2026-12-13 if they touch risk paths
- Last architecture pass: review 12, 2026-12-08, 8/10 (`.git/handover/1-0-arch-review-12.md`); merges since: 6 (0380+0375, 0198+0199, 0384+0386+0387, 0385, 0371 spec, 0388+0389); arch review 14 done 7/10, no must (`.git/handover/1-0-arch-review-14.md`; f1 -> 0401, S1+f2,f3,f7 -> 0402, f4,S2-S4 -> 0403, f6 -> 0397); arch review 13 running (d52be8a..b48afe0a383700ece3b1a1bb7f0efb6be06127f3)
- round-1 must report: sent 2026-12-07; since: 0278 r1 0 musts (1 branch)
