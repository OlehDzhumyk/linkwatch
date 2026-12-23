# HANDOFF

<!-- Read at the start of every session. Rewrite at the end of each wave, then run
     `ak handoff check` in the main checkout. Sections 1-6: max 80 lines.
     History: docs/process/history/handoff-2026-12.md, task files, CHANGELOG, git. No hand counters. -->

Updated: 2026-12-23 by coordinator thread 12

## 1. State
- master HEAD: 0a8c5c85 — CI: green at 0a8c5c85 (CI host and GitHub), later commits change only text — last release: v1.1.1
- **PAUSE (owner 2026-12-22): all started work is finished. Start no task, no worker and no lab update until the owner says so.**
- Mode: coordinator plus `delegate_task` workers. The coordinator writes no code. Briefs: `.git/briefs/`. Reviews: `reviews/`.
- Models (owner 2026-12-22): Opus 5.6 for workers and reviewers.
- Reviews: neon only. While neon has no quota, an Opus read-only reviewer. At most 2 rounds, 3 for a risky task (owner 2026-12-23); open must after that: new brief. Back only for a must.
- No tag, release or lab deploy without the owner's word.
- Direction (owner 2026-12-22): first collect all possible data on each platform, then analysis, web UI last.
- Work items: `ak tasks next`, `ak tasks list`. No task has the status `doing`, except 0600 (section 2).

## 2. In flight
| Task | Branch | T3 thread | Next action |
|------|--------|-----------|-------------|
| 0600 analyzer reads the new signals (paused at 6c438ec1) | `t3/task-0600-1` | "0600" | after the pause: step 1, then 0656 and 0659, step 3, step 2, step 4 (`.git/handover/report-0654.md`) |
| Trial of UI documents for `ak ui` (text only, `docs/ui/`) | `trial/ak-ui-docs` | agent-kit coordinator | done at 3762a96d, not pushed; keep the branch and its worktree. The owner decides the merge, not urgent. Its findings: 0767 |

Lab does not record since 2026-12-22 22:33 UTC (owner): the service is stopped and disabled, the sessions stay on it. It is a CI host now.
Before a new recording: take lab out of the CI hosts file, `ci-devices.sh off`, then enable the service (owner only).

## 3. Next, only after the pause (ordered)
Waves, conflicts, shortest paths: `docs/design/feature-map.md` section 3 (draft). First day without a decision: 0667, 0756, 0692, 0693, 0703. With #8: 0750 in place of 0667.
1. Lab update with the collectors 0641, 0648, 0698 and a new recording: only when the owner says so.
2. Proposed, not approved (section 4, #8): preparation before the collectors, 0750, then 0751; 0752 before 0668.
3. Collectors, one after another (they share files): 0667, 0642, 0649, 0650, 0677, 0683, 0684, 0685, 0643, 0668; then 0682, 0686-0689. Briefs exist for the first ten. Fill `@BASE@` and the open decisions first, and narrow `lw-run/src/**` in 0642, 0643, 0649, 0650 to exact files. 0760 before 0672.
4. 0703 before the writer 0632. 0702 before 0644. 0701 before an analysis reads `adapter_at`.
5. macOS: 0756 (needs no decision), 0757 (section 4, #10), 0761, then 0678, 0679 after 0632 (split 2026-12-23: it does not wait for the analysis; 0754 has the rest). CVE: 0705, then 0620 (the owner looks at the UI before the merge), 0621.
6. Home device history 0691-0697: the owner accepted all of it (ADR 0026, 2026-12-22). First 0691 (its stored format: section 4, #9), 0692, 0693. They do not wait for #2. Briefs exist.
7. Load test between two own devices 0708-0716 (`docs/design/load-and-pair-tests.md`, accepted 2026-12-22): after 0642 and the console 0717-0720; 0684 only before 0713 (no typed code: the console approves the test).

## 4. Needs owner
| # | Question | Default |
|---|----------|---------|
| 2 | Release after 1.1.1 | no release |
| 4 | Real computers: Windows (0680, 0681), cable (0221), Raspberry Pi and rpm host (0601), phone (0576) | wait |
| 5 | Installation, D1-D5 in `docs/design/installation.md` section 1: signatures, first start, news of a version, Raspberry Pi image and its first sign-in (0790-0798, 0409-0411, 0430) | the recommended column; cost now 0, later 99 USD per year for Apple |
| 7 | Console and meters, D1-D4 in `docs/design/console-and-meters.md`, with the changes K10 and K13 of `docs/design/feature-map.md` | option a for each |
| 8 | Preparation 0750-0753 before the collectors, and open 0184 again (one test constructor)? | yes to both |
| 9 | Device history file: the added fields in `docs/design/home-devices.md` section 7.3, before 0691 | yes |
| 10 | macOS and Windows: one small crate may use `unsafe` (0757)? The macOS service runs as its own user, not as root? (`docs/design/platform-facts.md`, section 5) | yes to both |
| 11 | Commands read the service configuration without `--config` (0758)? | yes |
| 12 | Support report for the provider and the landlord: hide IP addresses and Wi-Fi names by default (`strict`)? Today `standard` shows them | yes (0763) |
| 13 | Fault lab, decisions 1-5 in `docs/design/fault-lab.md` section 1 (1: new workflow file and one line in `scripts/ci.sh`); 0740-0748 are blocked until then | the recommended column |
| 14 | GitHub: no force push and no deletion of `master`, `v*` tags only by a deliberate step; `SECURITY.md` and private vulnerability reports; a linter for promises without `await` (research 2026-12-23). `cargo mutants`: 0111 was dropped by the owner on 2026-12-21, stays dropped | yes; after the pause |
| 15 | Map of features: drop 0716, 0726, 0559; two collectors may run together when only the registration files are common (K9); one recording window of 7 days on lab after the last Linux collector (K21) | yes to all three |
| 16 | Change of `.github/workflows`: macOS job at night and before a release, not for each push (0764: 9 false red runs of 58); run the packaged binary before publication (0765) | yes to both; after the pause |
| 17 | One session of comparison by hand after the pause (0768): two Linux computers, `irtt`, `iperf3`, `tshark`, root (`docs/design/reference-tools.md`) | yes |
| 18 | First work after the pause: 0769, 0770, 0784, 0787, 0799 (false "clean" and false blame, audit of 2026-12-23), before new collectors | yes |
| 19 | Plan editor, decisions 1-5 in `docs/design/site-editor.md` section 12, and its mockup `site-editor.html` (0778, 0779, 0781-0783) | the recommended column: list first, then look, then the drawing |
| 20 | Screens of all planned features: mockup `docs/design/ui-pass.html`, decisions 1-5 in `ui-pass.md` section 13. The 10 steps of section 12 get task files after the yes; UI work stays last | the recommended column |
| 21 | Two written rules change (INCIDENT-ATTRIBUTION): A28, a clock step alone explains no outage (0787); A20, two failing paths stay network, but with a second host sign the confidence is not `high` (0785) | yes to both |
| 22 | One private finding of 2026-12-23 (`.git/handover/private-2026-12-23-1.md`): a small repair during the pause? | yes |
| 6 | An older version of this file, in public git history, holds a Wi-Fi network name | leave history; no new names |

## 5. Known traps
- A red `ci` on `master` with only `native (macos-26)` cancelled and 0 steps: no runner, not a code defect (0764). Look at the other jobs.
- `ak merge` needs a clean main checkout: commit reviews before it starts; do not commit while it runs.
- Before `ak merge` with CI: `set -a; . .git/handover/ci-host.txt; set +a`. Run it with `FULL=1 AK_CI_PASS_ENV=FULL caffeinate -is`.
- Shell variables do not persist between tool calls: write full log paths.
- The report gate reads line 3 as `BRANCH: <name> (head ...)`: no comma after the name.
- Each brief has a `Files you own:` line (backticked paths only) and `Base:`.
- `review.max_rounds = 3` is the upper limit; the coordinator holds 2 for normal tasks. The spelling hook also checks review files.
- Laptop: about 5 workers, one with local Docker (`lw-target-local`). Use image `rust:1.100.1-bookworm`.
- Owner-only files: `.agent-kit.toml`, `ci/remote.conf`, `ci/Containerfile`, `scripts/ci.sh`, `.github/workflows`.
- Workers: no rebase, merge or cherry-pick step in a brief.
- Held branches, do not merge or delete: `t3/w45-0326-2b-red`, `t3/task-0612-red`, `t3/w8-tick`, `t3/task-0340-on-base`, `t3/task-0316-f3`, `t3/task-0320`.
- Unmerged, owner decides: `t3/718c924f`, `t3/implement-task-0247`, `t3/implement-task-0283`, `t3/implement-task-0292-on-base`, `t3/review-0316-f3-restart-episode`, `t3/review-0322-verdict-refactor`, `t3/review-one-path-verdict-0323`. `t3/ed7720a7` has uncommitted test edits.

## 6. Pending
- Neon re-review, only if a later change touches these risk paths: 0379 r2, w12-pack, 0383, w12-tests, w13 (Opus reviewed them).
- Last architecture pass: review 15, 7/10, base 26c2572c (`.git/handover/arch-review-15.md`). Follow-ups: 0750 to 0753. Not in a task: UI text of new event kinds (UI pass).
