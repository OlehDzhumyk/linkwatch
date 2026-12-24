# HANDOFF

<!-- Read at the start of every session. Rewrite at the end of each wave, then run
     `ak handoff check` in the main checkout. Sections 1-6: max 80 lines.
     History: docs/process/history/handoff-2026-12.md, task files, CHANGELOG, git. No hand counters. -->

Updated: 2026-12-24 by coordinator thread 12

## 1. State
- master HEAD: a4bdbeb3 — CI: green at 5e3c90d9 (CI host); a series is open (0829 merged with `--no-ci`): do not push — last release: v1.1.1
- **ONE code-writing worker at a time (owner 2026-12-23); read-only reviewers may run beside it. No lab update and no recording until the owner says so.**
- Mode: coordinator plus `delegate_task` workers. The coordinator writes no code. Briefs: `.git/briefs/`. Reviews: `reviews/`.
- Models (owner 2026-12-22): Opus 5.6 for workers and reviewers.
- Reviews: neon only. While neon has no quota, an Opus read-only reviewer. At most 2 rounds, 3 for a risky task (owner 2026-12-23); open must after that: new brief. Back only for a must.
- No tag, release or lab deploy without the owner's word. Owner 2026-12-24: work until the backlog is empty, one worker at a time; `ak self-update` is permitted to the coordinator.
- Direction (owner 2026-12-22): first collect all possible data on each platform, then analysis, web UI last.
- Tests (owner 2026-12-24): a worker checks only the changed crates; merges with `--no-ci`, NO push of `master` while a series is open; one full CI (`ak merge --finish`) at the end of the day or after 5 merges (coordinator.md rule 4).
- Work items: `ak tasks next`, `ak tasks list`.
- The pause of 2026-12-22 is over (owner 2026-12-24): accepted specs may start, in the order of section 3. This permits no lab update, recording, release or GitHub setting.
- A decision has one record; what it replaces is deleted in the same commit (owner 2026-12-24).

## 2. In flight
| Task | Branch | T3 thread | Next action |
|------|--------|-----------|-------------|
| 0600 analyzer reads the new signals (paused at 6c438ec1) | `t3/task-0600-1` | "0600" | after the collectors: step 1, then 0656 and 0659, step 3, step 2, step 4 (`.git/handover/report-0654.md`). Private notes, read before a release: `.git/handover/private-2026-12-23-1.md`, `private-2026-12-24-1.md` |
| 0840 a guest sees no names of places | `t3/task-0840` | "0840" | the one worker now; brief `.git/briefs/0840.md` |
| 0825 scan listener after a driver reload | `t3/task-0825` | "0825" | round 2 done at 78e67a99; Opus review r2 runs (`.git/briefs/review-0825-r2.md`). It conflicts with 0827 in docs/LIMITS.md |
| 0827 durations after a clock step | `t3/task-0827` | "0827" | worker done at edf0b329; Opus review runs, then the series merge with one full CI |
| Trial of UI documents for `ak ui` (text only, `docs/ui/`) | `trial/ak-ui-docs` | agent-kit coordinator | done at 3762a96d, not pushed; keep the branch and its worktree. The owner decides the merge, not urgent. Its findings: 0767 |

CI host sugarlap runs Windows 11 with Linux in WSL2 since 2026-12-23 (alias `sugarlap-ci`); the trial of agent-kit is green, so it is first in `.git/handover/ci-hosts-lan.conf`; the full CI of be368348 was green there. fox-lab is the second host.
Lab does not record since 2026-12-22 22:33 UTC (owner): the service is stopped and disabled, the sessions stay on it. It is a CI host now.
Lab has no CPU pinning since 2026-12-24 (owner): restore it before a recording, `.git/handover/lab-cpu-pinning-2026-12-24.md`.
Before a new recording: take lab out of the CI hosts file, `ci-devices.sh off`, then enable the service (owner only).

## 3. Next (ordered)
If `depends` of a task blocks it, `depends` wins. Waves and conflicts: `docs/design/feature-map.md` section 3.
1. Owner 2026-12-23, evening: 0816 and 0819 are merged; now the collection of data (items 2, 3, 5). The other corrections of the analysis (0784, 0787, 0703, 0769, 0799, 0821, 0823, in this order, one after another) come after the collectors.
2. Preparation (0750 to 0753 and 0184 are merged). 0822 with the first collector that changes IPv6.
3. Collectors (each new field has a doc comment with its meaning, its unit and what "absent" means; put this into each brief): 0840 (runs), 0832 (a test that fails by chance), 0677, 0683, 0684, 0685, 0643, 0668; then 0687 (brief ready), 0670, 0671, 0682, 0686, 0688, 0689. Briefs of 0642 to 0685 agree with the rules of 2026-12-24; fill `@BASE@`. 0760 before 0672. After the last one: 0841 and one recording of 7 days on lab (0755), the owner names the day.
4. Export for an AI (0820): postponed by the owner until the collectors are done; the proposal is `docs/design/ai-export.md` (branch `t3/task-0820-spec` holds the same text, nothing to merge). 0703 before the writer 0632. 0702 before 0644. 0701 before an analysis reads `adapter_at`.
5. macOS: 0756, 0757, 0761, then 0678, 0679 after 0632. CVE: 0705, 0620 (UI part: 0810), 0621.
6. Home device history 0691-0697 (ADR 0026, all fields accepted). First 0691, 0692, 0693. Briefs exist.
7. Load test between two own devices 0708-0715: after 0642 and the console 0717-0720 (accepted 2026-12-23; pairing code 4 digits, new each 60 s, SPAKE2); 0684 only before 0713.
8. CI and release: 0831, 0765, 0791, 0766. Fault lab 0740-0747 beside the collectors; 0768 with the owner. Installation 0758, 0790. UI last: 0805-0814.

## 4. Needs owner
| # | Question | Default |
|---|----------|---------|
| 2 | Release after 1.1.1 (2026-12-23: the owner said no to 1.1.2) | no release |
| 4 | Real computers: Windows (0680, 0681), cable (0221), Raspberry Pi and rpm host (0601), phone (0576) | wait |
| 12 | (Shown 2026-12-23, not chosen: no change until the owner asks) Support report for the provider and the landlord: hide IP addresses and Wi-Fi names by default (`strict`)? Today `standard` shows them | yes (0763) |
| 14 | (Shown 2026-12-23, not chosen: no change until the owner asks) GitHub: no force push and no deletion of `master`, `v*` tags only by a deliberate step; `SECURITY.md` and private vulnerability reports; a linter for promises without `await` (research 2026-12-23). `cargo mutants`: 0111 was dropped by the owner on 2026-12-21, stays dropped | yes |
| 19 | (The owner did not look at the mockup yet) Plan editor, decisions 1-5 in `docs/design/site-editor.md` section 12, and its mockup `site-editor.html` (0778, 0779, 0781-0783) | the recommended column: list first, then look, then the drawing |
| 6 | An older version of this file, in public git history, holds a Wi-Fi network name | leave history; no new names |

## 5. Known traps
- macOS: `macos.yml` runs at 01:23 UTC and by hand, not for each push (0764). A red night run can mean "no runner": read its job `result`. It does not stop `ak merge`.
- `ak merge` needs a clean main checkout: commit reviews before it starts; do not commit while it runs.
- Before `ak merge` with CI: `set -a; . .git/handover/ci-host.txt; set +a`. Run it with `FULL=1 AK_CI_PASS_ENV=FULL caffeinate -is`.
- Shell variables do not persist between tool calls: write full log paths.
- The report gate reads line 3 as `BRANCH: <name> (head ...)`: no comma after the name.
- Each brief has a `Files you own:` line (backticked paths only) and `Base:`.
- `review.max_rounds = 3` is the upper limit; the coordinator holds 2 for normal tasks. The spelling hook also checks review files.
- Local Docker: only the volume `lw-target-local`, image `rust:1.100.1-bookworm`.
- Owner-only files: `.agent-kit.toml`, `ci/remote.conf`, `ci/Containerfile`, `scripts/ci.sh`, `.github/workflows`.
- Workers: no rebase, merge or cherry-pick step in a brief.
- Held branches, do not merge or delete: `t3/w45-0326-2b-red`, `t3/task-0612-red`, `t3/w8-tick`, `t3/task-0340-on-base`, `t3/task-0316-f3`, `t3/task-0320`.
- Unmerged, owner decides: `t3/718c924f`, `t3/implement-task-0247`, `t3/implement-task-0283`, `t3/implement-task-0292-on-base`, `t3/review-0316-f3-restart-episode`, `t3/review-0322-verdict-refactor`, `t3/review-one-path-verdict-0323`. `t3/ed7720a7` has uncommitted test edits.

## 6. Pending
- Neon re-review, only if a later change touches these risk paths: 0379 r2, w12-pack, 0383, w12-tests, w13 (Opus reviewed them).
- Last architecture pass: review 15, 7/10, base 26c2572c (`.git/handover/arch-review-15.md`). Follow-ups: 0750 to 0753. Not in a task: UI text of new event kinds (UI pass).
