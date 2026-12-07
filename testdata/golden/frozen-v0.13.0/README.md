# frozen-v0.13.0

A session written by the v0.13.0 writer (task 0308, docs/RELEASE-1.0.md C3). The records are the
synthetic ones of `../synthetic-dual-path` (no real data). The lines are frozen: never write them
again. A change of a reader that breaks them is a break of the session format
(docs/CONTRACTS.md "Session format"). Only `expect*.json` and `snapshot*.json` may change, for an
intended change of the analyzer, and `pack-hashes.txt`, for an intended change of the support pack
(task 0369).

## How it was made

`generator/v0130_writer.rs` feeds the source records through the v0.13.0 `Writer`, one record per
batch, with the test clock at the time a v0.13.0 run sends it. It adds what a v0.13.0 run adds:
`meta.json` with the whole default config, `Sample.t` (the line is written 120 ms after it), a
heartbeat every 10 s, the version in the `start` event. So the summary equals the one of
`synthetic-dual-path` (a test checks it); `snapshot.json` differs only in `to` (the last line is
written 120 ms later).

`mono_ns` is the real monotonic clock of the generator run: the order is right, but the lines span
about 25 ms of `mono_ns` and 600 s of `ts`. Today `mono_ns` gives only the order within a run. A
check that compares the two clocks would see a clock step here: do not use this fixture for it.
From the repository root, with Docker (the generator is not built here):

```sh
S=$(mktemp -d); mkdir -p "$S/v013" "$S/out"
git archive v0.13.0 | tar -x -C "$S/v013"
cp testdata/golden/frozen-v0.13.0/generator/v0130_writer.rs "$S/v013/src/store/"
echo '#[cfg(test)] mod v0130_writer;' >> "$S/v013/src/store/mod.rs"
docker run --rm -v "$S/v013:/src" -v "$S/out:/out" \
  -v "$PWD/testdata/golden/synthetic-dual-path:/fixture:ro" -w /src \
  -e GEN_SRC=/fixture -e GEN_OUT=/out -e GEN_SESSION=frozen-v0.13.0 deskd-dev-check:latest \
  cargo test --release --locked --bin linkwatch store::v0130_writer -- --nocapture
cp "$S/out/frozen-v0.13.0/"*.jsonl "$S/out/frozen-v0.13.0/meta.json" testdata/golden/frozen-v0.13.0/
LINKWATCH_UPDATE_GOLDEN=1 cargo test -p lw-session golden   # in Docker; adopts expect.json
```
