# HANDOFF

<!-- Read at the start of every session. Rewrite at the end of each wave, then run `ak handoff check`
     in the main checkout. Max 80 lines, 6000 bytes. No history: git, task files, CHANGELOG. -->

Updated: 2026-12-26 by coordinator thread 16 (wave closed)

## 1. State
- No code worker runs. Full CI green: ff89bdc5 (2026-12-26), pushed; after it only documents and task files — last release: v1.1.1
- TWO code-writing workers at a time (owner 2026-12-25): one on collectors, one on small independent tasks; a round 2 counts too. Opus 5.6. Other rules: `docs/process/coordinator.md`. Opus reviews each branch; neon one time at the end of a wave (rule 5).
- Owner: work until the backlog is empty; `ak self-update` is allowed.
- NOT without the owner's word: tag, release, lab update, recording, deploy, GitHub setting, `maintain` pass.
- At the 200k warning: finish the wave, ask for a new thread. Tests in `src/cli` changed: also the macOS and Windows lines of `scripts/check-portable.sh`.
- Direction: collectors, then analysis, web UI last.

## 2. In flight
| Task | Branch | T3 thread | Next action |
|------|--------|-----------|-------------|
| 0600 analyzer reads the new signals | `t3/task-0600-1` (6c438ec1) | "0600" | row B12 of the batches; review r2 has open musts. Plan: `.git/handover/report-0654.md` |

CI hosts: `.git/handover/ci-hosts-lan.conf` (sugarlap first, then fox-lab). Lab does not record since 2026-12-22.
Before a new recording (owner only): lab out of the CI hosts file, `ci-devices.sh off`, CPU pinning back (`.git/handover/lab-cpu-pinning-*`), then enable the service.
Before a release read each `.git/handover/private-*.md` (router item: 0852; journal item: 0859).

## 3. Next (ordered)
`depends` of a task wins. Conflicts between tasks: `docs/design/feature-map.md` section 3.
**The order and the batches of all open tasks: `.git/handover/audit-1226/batches.md`** (lane A collectors, lane B independent; "waits for", "not beside", "Not ready"). Take the next row of each lane. Sonnet checked all tasks on 2026-12-26: a paragraph "Correction, 2026-12-26" wins over older text.
1. Lane A: 0874 (p1), 0871 + 0872, 0873, 0862 + 0863, 0861, 0852, 0844, 0643, 0760, 0670 ... Then one recording of 7 days on lab (0755); the owner names the day.
2. Lane B: 0860 (p1), 0875 (p1), 0869 + 0707, 0854, 0857, 0831, 0850, 0859 ... Analysis (B11 and later) starts after the collectors.
   Concept: `docs/design/analysis-concept.md`; 0865, 0866 (stop point), then 0629.
3. Export for an AI (0820): postponed. 0701 before an analysis reads `adapter_at`.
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
| 24 | Guests see a neutral computer name, not the real one (0873) | neutral name |
| 20 | Public git history of this file holds a Wi-Fi network name | leave history; no new names |

## 5. Known traps
- `macos.yml` runs at 01:23 UTC, not for each push. A red run can mean "no runner": read the job `result`.
- `ak merge` needs a clean main checkout; do not commit while it runs. With CI: first `set -a; . .git/handover/ci-host.txt; set +a`, then `FULL=1 AK_CI_PASS_ENV=FULL caffeinate -is ak merge ...`.
- `ADJACENT:` in a report needs `<path>: <reason>` of a changed file; other notes go under `FOLLOW-UPS:`. Report line 3 is `BRANCH: <name> (head ...)`: no comma after the name. A brief has `Files you own:`, `Adjacent files:` (both: backticked paths only) and `Base:`; test it with `ak merge --lint`.
- Owner-only files (a yes each time): `.config/nextest.toml`, `_typos.toml`, `.agent-kit.toml`, `ci/remote.conf`, `ci/Containerfile`, `scripts/ci.sh`, `.github/workflows`.
- A merge needs a task file with `Owned files:` and a review file, also for documents. After round 2 set the closed findings to `closed` in the round 1 file too; a place is `<file>:<line>`.
- Held branches, do not merge or delete: `t3/w8-tick`, `t3/task-0340-on-base`, `t3/task-0320`. Owner decides: `t3/ed7720a7`; `trial/ak-ui-docs` (on master as 0855, can go). Deleted ones: `.git/handover/cleanup-2026-12-25.bundle`.
- Claude Code blocks a bulk removal of worktrees: give the owner a list and the command.

## 6. Pending
- Function over 80 lines: only the full CI finds it; a gate with `lizard`: ak thread, owner.
- Brief: `python3 .git/handover/mkbrief.py <id> .git/briefs/heads/h<id> ["what others work on"]` right before the start. Heads ready: 0844, 0860, 0861, 0862 (with 0863), 0871, 0872, 0873, 0874.
- Before 0755: a real check of 0668 on a device (ICMP error on a ping socket, sleep, load).
- Briefs ready (`@BASE@` to fill) in `.git/briefs/`: 0643, 0678, 0691, 0692, 0693, 0784.
- Last architecture and quality pass: 2026-12-26 (`.git/handover/arch-review-16.md`), next base d361d265. Last neon run: 2026-12-26, pass; base of the next: ff89bdc56.
