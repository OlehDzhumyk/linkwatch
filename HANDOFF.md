# HANDOFF

<!-- Read at the start of every session. Rewrite at the end of each wave, then run `ak handoff check`
     in the main checkout. Max 80 lines, 6000 bytes. No history: git, task files, CHANGELOG. -->

Updated: 2026-12-25 by coordinator thread 12 (at the context warning)

## 1. State
- master HEAD: 0848, 0685 and 0758 merged with `--no-ci`, plus task files — CI: green at c9147563 (0830, 0802), pushed. A series is open: do not push before `ak merge --finish` — last release: v1.1.1
- The coordinator writes no code. TWO code-writing workers at a time (owner 2026-12-25): one on collectors, one on small independent tasks, no shared files; a round 2 counts too; read-only reviewers may run beside it. Opus 5.6 for both.
- Rules for tests, merges, reviews and models: `docs/process/coordinator.md`. Neon has no quota: an Opus reviewer takes its place.
- Owner 2026-12-24 and 2026-12-25: work until the backlog is empty; accepted specs may start in the order of section 3; the coordinator may run `ak self-update`.
- NOT without the owner's word: tag, release, lab update, recording, deploy, GitHub setting, `maintain` pass.
- Context hook (`.claude/hooks/coordinator-context.py`): at the 200k warning finish the wave, write this file, and ask the owner for a new thread. `target.options.effort: "medium"` in each `delegate_task`.
- Direction: first collect all possible data on each platform, then analysis, web UI last.

## 2. In flight
| Task | Branch | T3 thread | Next action |
|------|--------|-----------|-------------|
| 0851 unstable route test | `t3/task-0851` | "0851" | worker runs |
| 0687 router over UPnP | `t3/task-0687` | "0687" | review r2: merge, but f1-f4 first. First free slot: send `.git/handover/msg-0687-r3.md` to its worker; then store r1 and r2, close them with `ak review verify`, merge with `--not-done-moved 0852` |
| 0846 with 0849: busy web port, texts | `t3/task-0846` | "0846" | worker does round 3 (r2 f1: remove the late start check), then the last short review; merge with `--test-change` (three replaced tests, r1 answer 8). Store the r1 to r3 records only with the merge |
| 0600 analyzer reads the new signals (paused at 6c438ec1) | `t3/task-0600-1` | "0600" | after the collectors; review r2 has open musts. Plan: `.git/handover/report-0654.md` |
| Trial of UI documents (`docs/ui/`) | `trial/ak-ui-docs` | agent-kit coordinator | 3762a96d, not pushed; keep it. The owner decides the merge. Findings: 0767 |

CI hosts: `.git/handover/ci-hosts-lan.conf` (sugarlap first, then fox-lab). Lab does not record since 2026-12-22.
Before a new recording (owner only): lab out of the CI hosts file, `ci-devices.sh off`, CPU pinning back (`.git/handover/lab-cpu-pinning-2026-12-24.md`), then enable the service.
Before a release read each `.git/handover/private-*.md`.

## 3. Next (ordered)
`depends` of a task wins. Waves and conflicts: `docs/design/feature-map.md` section 3.
1. First close the table above, one full CI, push. Then collectors: 0668 (needs 0687 merged; decisions a, b, c of its brief: as recommended; fill `@BASE@` and the Base line), 0844, 0684, 0643; 0847, 0670, 0671, 0682, 0686, 0688, 0689. 0760 before 0672. 0822 with the first collector that changes IPv6. Small, next 0700 (p1): 0801, 0831, 0842, 0845, 0850, 0852, 0853.
   Then 0841 and one recording of 7 days on lab (0755); the owner names the day.
2. Analysis, one after another: 0784, 0787, 0703, 0769, 0799, 0821, 0823, 0835.
3. Export for an AI (0820): postponed until the collectors are done (text also on `t3/task-0820-spec`, nothing to merge). 0703 before 0632. 0702 before 0644. 0701 before an analysis reads `adapter_at`.
4. macOS: 0756, 0757, 0761, then 0678, 0679 after 0632. CVE: 0705, 0620, 0621.
5. Home device history 0691-0697 (ADR 0026); briefs exist for 0691, 0692, 0693.
6. Load test between two own devices 0708-0715: after 0642 and the console 0717-0720.
7. CI and release: 0765, 0791, 0766. Fault lab 0740-0747; 0768 with the owner. Installation 0790. UI last: 0805-0814.

## 4. Needs owner
| # | Question | Default |
|---|----------|---------|
| 2 | Release after 1.1.1 | no release |
| 4 | Real computers: Windows (0680, 0681), cable (0221), Raspberry Pi and rpm host (0601), phone (0576) | wait |
| 12 | Not chosen: support report hides IP addresses and Wi-Fi names by default (0763) | yes |
| 14 | Not chosen: GitHub protection of `master` and `v*` tags; `SECURITY.md`; a linter for promises without `await` | yes |
| 20 | Mac disk (31 GB free on 2026-12-25): delete `target` in 3 old linkwatch worktrees (14.4 GB: `t3-b61b7ce0*`, `t3-54106b21*`, `t3-49418bd0*`)? | yes; no deletion without the answer |
| 19 | Plan editor: `docs/design/site-editor.md` section 12 and its mockup (0778, 0779, 0781-0783) | list first, then look, then the drawing |
| 6 | An older version of this file, in public git history, holds a Wi-Fi network name | leave history; no new names |

## 5. Known traps
- `macos.yml` runs at 01:23 UTC, not for each push. A red run can mean "no runner": read the job `result`.
- A change of a check configuration (`.config/nextest.toml`, `_typos.toml`) in a branch needs the yes of the owner, each time.
- `ak merge` needs a clean main checkout; do not commit while it runs. With CI: first `set -a; . .git/handover/ci-host.txt; set +a`, then `FULL=1 AK_CI_PASS_ENV=FULL caffeinate -is ak merge ...`.
- Report line 3 is `BRANCH: <name> (head ...)`: no comma after the name. A brief has `Files you own:` (backticked paths only) and `Base:`.
- Owner-only files: `.agent-kit.toml`, `ci/remote.conf`, `ci/Containerfile`, `scripts/ci.sh`, `.github/workflows`.
- Held branches, do not merge or delete: `t3/w45-0326-2b-red`, `t3/task-0612-red`, `t3/w8-tick`, `t3/task-0340-on-base`, `t3/task-0316-f3`, `t3/task-0320`.
- Unmerged, owner decides: `t3/718c924f`, `t3/ed7720a7` (uncommitted test edits), `t3/implement-task-0247`, `t3/implement-task-0283`, `t3/implement-task-0292-on-base`, `t3/review-0316-f3-restart-episode`, `t3/review-0322-verdict-refactor`, `t3/review-one-path-verdict-0323`.

## 6. Pending
- When neon has quota: one cumulative review of the risky changes since 2026-12-19.
- Briefs ready (`@BASE@` to fill) in `.git/briefs/`: 0684, 0685, 0643, 0668, 0687, 0678, 0691, 0692, 0693, 0784.
- Last architecture pass: `.git/handover/arch-review-15.md` (base 26c2572c).
