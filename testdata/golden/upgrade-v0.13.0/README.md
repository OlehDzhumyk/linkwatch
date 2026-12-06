# upgrade-v0.13.0

One session, two writers (task 0308, docs/RELEASE-1.0.md C3): the v0.13.0 writer wrote the records
before 10:04:30 and stopped with the reason `upgrade` (run 1); the writer of master at commit
bf51057 (after v0.13.0) opened the same session, continued `seq` and wrote the rest (run 2). The
records are the synthetic ones of `../synthetic-dual-path` (no real data). The lines are frozen:
never write them again (docs/CONTRACTS.md "Session format"). Only `expect*.json` and
`snapshot*.json` may change, for an intended change of the analyzer.

## How it was made

1. Run 1: as in `../frozen-v0.13.0/README.md`, with `-e GEN_SESSION=upgrade-v0.13.0
   -e GEN_CUT=2026-01-15T10:04:30Z` and the same output folder `$S/out`.
2. Run 2: `generator/current_writer.rs` in a scratch copy of that commit:

```sh
mkdir -p "$S/cur"; git archive bf51057 | tar -x -C "$S/cur"
cp testdata/golden/upgrade-v0.13.0/generator/current_writer.rs "$S/cur/crates/lw-store/src/"
echo '#[cfg(test)] mod current_writer;' >> "$S/cur/crates/lw-store/src/lib.rs"
docker run --rm -v "$S/cur:/src" -v "$S/out:/out" \
  -v "$PWD/testdata/golden/synthetic-dual-path:/fixture:ro" -w /src \
  -e GEN_SRC=/fixture -e GEN_OUT=/out -e GEN_SESSION=upgrade-v0.13.0 \
  -e GEN_CUT=2026-01-15T10:04:30Z -e GEN_VERSION=0.13.0-bf51057 deskd-dev-check:latest \
  cargo test --release --locked -p lw-store --lib current_writer -- --nocapture
cp "$S/out/upgrade-v0.13.0/"*.jsonl "$S/out/upgrade-v0.13.0/meta.json" testdata/golden/upgrade-v0.13.0/
LINKWATCH_UPDATE_GOLDEN=1 cargo test -p lw-session golden   # in Docker; adopts expect.json
```
