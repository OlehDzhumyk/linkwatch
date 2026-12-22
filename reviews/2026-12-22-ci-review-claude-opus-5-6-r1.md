---
task: ci-review
model: claude-opus-5-6
round: 1
date: 2026-12-22
branch: t3/ci-review
head: c708ce84
status: done
outcome: sent-back
---
Opus 5.6 read-only reviewer (neon had no quota). No gate is removed or weakened, and the total gain (290 s to about 200 s) is comparable. Must (F1): `check-portable.sh` uses `--all-features`; after task 0495 `ring` compiles C in `cargo check`, so the check goes red on GitHub, and with the new image on each device CI run. Should: `lw-tls` is not its own target and the text says "the workspace" (F2); an old `.rpm` in the restored cache gives a false red (F3); the 300 s limit is shorter than the 600 s limit inside the `heavy_queue` test (F4); the gain of incremental builds in the report is too high (F5). Nits: platform-seam section 6 (F6), shellcheck is not pinned on GitHub (F7). Merge order: this branch with the prune patch, then 0495 with its patch, then the image patch with the higher target limit.
