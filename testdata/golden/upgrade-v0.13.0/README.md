# upgrade-v0.13.0

One session, two writers (task 0308, docs/RELEASE-1.0.md C3), with the records of
`../synthetic-dual-path` (no real data). The lines are frozen: never write them again
(docs/CONTRACTS.md "Session format"). Only `expect*.json` and `snapshot*.json` may change, for an
intended change of the analyzer, and `pack-hashes.txt`, for an intended change of the support pack
(task 0369).

- Run 1, the v0.13.0 writer: the records before 10:05:08, a heartbeat every 10 s, one
  `channel_change` in the v0.13.0 form, then `stop` (`sigterm`) at 10:05:07.
- Upgrade: no line from 10:05:08 to 10:05:17, inside the outage of both paths (10:05:00-10:05:20).
- Run 2, the writer of master at commit bf51057 (after v0.13.0; its version string is also
  0.13.0): it keeps the `meta.json` of run 1, continues `seq` under a new `run`, writes `start` with
  `gap_s` 18 (since the last heartbeat of run 1, at 10:05:00), the rest of the records, and one
  `channel_change` seen by a poll (`not_before`, a field that v0.13.0 did not have).

What the report shows (read in `expect.json`): the outage of both paths is two episodes per path,
8 s and 2 s, around the gap; the report names the gap ("monitor was not running for 11s", blind
`monitor_gap`). The stored `gap_s` is 18 (since the heartbeat at 10:05:00); the reader counts from
the last line of run 1, the `stop` at 10:05:07 (task 0331). The 2 s parts start at the first tick
of run 2, so they are cut at their start (ADR 0011, task 0332): blind `timing` by `monitor_gap`,
confidence `medium`. They still count as incidents (3 network incidents, 2 upstream).

## How it was made

1. Run 1: as in `../frozen-v0.13.0/README.md`, with `-e GEN_SESSION=upgrade-v0.13.0
   -e GEN_CUT=2026-01-15T10:05:08Z` and the same output folder `$S/out`.
2. Run 2: `generator/current_writer.rs` in a scratch copy of that commit:

```sh
mkdir -p "$S/cur"; git archive bf51057 | tar -x -C "$S/cur"
cp testdata/golden/upgrade-v0.13.0/generator/current_writer.rs "$S/cur/crates/lw-store/src/"
echo '#[cfg(test)] mod current_writer;' >> "$S/cur/crates/lw-store/src/lib.rs"
docker run --rm -v "$S/cur:/src" -v "$S/out:/out" \
  -v "$PWD/testdata/golden/synthetic-dual-path:/fixture:ro" -w /src \
  -e GEN_SRC=/fixture -e GEN_OUT=/out -e GEN_SESSION=upgrade-v0.13.0 \
  -e GEN_RESUME=2026-01-15T10:05:18Z deskd-dev-check:latest \
  cargo test --release --locked -p lw-store --lib current_writer -- --nocapture
cp "$S/out/upgrade-v0.13.0/"*.jsonl "$S/out/upgrade-v0.13.0/meta.json" testdata/golden/upgrade-v0.13.0/
LINKWATCH_UPDATE_GOLDEN=1 cargo test -p lw-session golden   # in Docker; adopts expect.json
```
