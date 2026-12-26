# HANDOFF

<!-- Read at the start of every session. Rewrite at the end of each wave, then run `ak handoff check`
     in the main checkout. Max 80 lines, 6000 bytes. No history: git, task files, CHANGELOG. -->

Updated: 2026-12-26 by coordinator thread 15 (wave closed: 0855 merged; 0763 waits for the owner; 0864 goes on as 0868)

## 1. State
- No code worker runs. Full CI: see the last lines of `.git/handover/finish-2026-12-26.log` — last release: v1.1.1
- TWO code-writing workers at a time (owner 2026-12-25): one on collectors, one on small independent tasks; a round 2 counts too. Opus 5.6. Other rules: `docs/process/coordinator.md`. Neon has no quota: an Opus reviewer.
- Owner: work until the backlog is empty; `ak self-update` is allowed.
- NOT without the owner's word: tag, release, lab update, recording, deploy, GitHub setting, `maintain` pass.
- At the 200k warning of the context hook: finish the wave, write this file, ask for a new thread. Tests in `src/cli` changed: also the macOS and Windows lines of `scripts/check-portable.sh`.
- Direction: collectors, then analysis, web UI last.

## 2. In flight
| Task | Branch | T3 thread | Next action |
|------|--------|-----------|-------------|
| 0763 strict support pack | `t3/task-0763` (c1a80f61) | "0763" | review r3: merge. Waits for question 21. Yes: the worker removes it and sets `done`; then merge |
| 0864 signal catalogue | `t3/task-0864` (02f1584e) | "0864" | do not merge; 0868 continues it. Brief: `.git/briefs/0868.md` |
| 0600 analyzer reads the new signals | `t3/task-0600-1` (6c438ec1) | "0600" | after the collectors; review r2 has open musts. Plan: `.git/handover/report-0654.md` |

CI hosts: `.git/handover/ci-hosts-lan.conf` (sugarlap first, then fox-lab). Lab does not record since 2026-12-22.
Before a new recording (owner only): lab out of the CI hosts file, `ci-devices.sh off`, CPU pinning back (`.git/handover/lab-cpu-pinning-*`), then enable the service.
Before a release read each `.git/handover/private-*.md` (router item: 0852; journal item: 0859).

## 3. Next (ordered)
`depends` of a task wins. Conflicts between tasks: `docs/design/feature-map.md` section 3.
0. 0868 (before 0862, 0863), 0857 (before 0755). Concept approved 2026-12-26: `docs/design/analysis-concept.md`. Its preparation: 0862, 0863, 0861, and the new boxes in 0669, 0688, 0760.
1. Collectors: 0844, 0643, 0651, 0669, 0670, 0671, 0673, 0674, 0760 (before 0672), 0762 (before 0686), 0847, 0688, 0692 (before 0682), 0686 (split it: heat and power; cable and bus; L5; L6). 0822 with the first collector that changes IPv6.
   Small: 0699, 0854, 0801, 0831, 0841, 0845, 0850, 0852, 0860, 0859 (before a release), 0858.
   Then one recording of 7 days on lab (0755); the owner names the day.
2. Analysis: 0865, 0866 (stop point), then 0629; 0784, 0787, 0703, 0769, 0799, 0821, 0823, 0835.
3. Export for an AI (0820): postponed until the collectors are done. 0703 before 0632. 0701 before 0644 and before an analysis reads `adapter_at`.
4. macOS: 0756, 0757, 0761, then 0678, 0679 after 0632, then 0689. CVE: 0705, 0620, 0621.
5. Home device history 0691-0697 (ADR 0026); briefs exist for 0691, 0692, 0693.
6. Load test between two own devices 0708-0715: after the console 0717-0720.
7. CI and release: 0765, 0791, 0766. Fault lab 0740-0747; 0768 with the owner. Installation 0790. UI last: 0805-0814.

## 4. Needs owner
| # | Question | Default |
|---|----------|---------|
| 2 | Release after 1.1.1 | no release |
| 4 | Real computers: Windows (0680, 0681), cable (0221), Raspberry Pi and rpm host (0601), phone (0576) | wait |
| 14 | Not chosen: GitHub protection of `master` and `v*` tags; `SECURITY.md`; a linter for promises without `await` | yes |
| 19 | Plan editor: `docs/design/site-editor.md` section 12 and its mockup (0778, 0779, 0781-0783) | list first, then look, then the drawing |
| 20 | Public git history of this file holds a Wi-Fi network name | leave history; no new names |
| 21 | 0763: may `testdata/compat/cli.txt` (the 1.0 list) lose the line `support-report --redact default=standard`? Recommended: yes | wait, no merge |
| 22 | Must the support dialog warn that the router is a suspect at `router_or_beyond`? Recommended: yes, a small task | no change |
| 23 | Reflect: add to the `brief` skill, step 3: "a changed CLI default: `testdata/compat/cli.txt`; a removed line needs the owner's yes first"? Recommended: yes | no change |

## 5. Known traps
- `macos.yml` runs at 01:23 UTC, not for each push. A red run can mean "no runner": read the job `result`.
- `ak merge` needs a clean main checkout; do not commit while it runs. With CI: first `set -a; . .git/handover/ci-host.txt; set +a`, then `FULL=1 AK_CI_PASS_ENV=FULL caffeinate -is ak merge ...`.
- `ADJACENT:` in a report needs `<path>: <reason>` of a changed file; other notes go under `FOLLOW-UPS:`. Report line 3 is `BRANCH: <name> (head ...)`: no comma after the name. A brief has `Files you own:`, `Adjacent files:` (both: backticked paths only) and `Base:`; test it with `ak merge --lint`.
- Owner-only files (a yes each time): `.config/nextest.toml`, `_typos.toml`, `.agent-kit.toml`, `ci/remote.conf`, `ci/Containerfile`, `scripts/ci.sh`, `.github/workflows`.
- Held branches, do not merge or delete: `t3/w8-tick`, `t3/task-0340-on-base`, `t3/task-0320`. Owner decides: `t3/ed7720a7`. Deleted ones: `.git/handover/cleanup-2026-12-25.bundle`.
- Claude Code blocks a bulk removal of worktrees: give the owner a list and the command.

## 6. Pending
- Function over 80 lines: only the full CI finds it; a gate with `lizard`: ak thread, owner.
- Trial: end-of-wave check, wave 2 of 3 done: `.git/handover/trial-end-of-wave-check.md`.
- Before 0755: a real check of 0668 on a device (ICMP error on a ping socket, sleep, load); the CI container cannot do it.
- When neon has quota: one cumulative review of the risky changes since 2026-12-19.
- Briefs ready (`@BASE@` to fill) in `.git/briefs/`: 0643, 0678, 0691, 0692, 0693, 0784.
- The architecture and quality pass is due (rule 5). Last one: `.git/handover/arch-review-15.md` (base 26c2572c).
