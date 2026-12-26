# GitHub CI: jobs and cargo cache

Task 0214. File: `.github/workflows/ci.yml`. `release.yml` has no cache and does not change.

## Jobs

`test` (format, clippy, tests, size ratchet) and `static` (musl release builds for amd64 and
arm64, Debian and rpm packages) run in parallel. Before 0214 one job did both: median 402 s, of
which the static builds were 237-305 s. The file has more jobs that run beside these two, for
example `gates` (the scenario tables against the tests).

## Cache design

| Cache | Path | Key | Saved by |
|---|---|---|---|
| registry | `~/.cargo/registry/{index,cache}` | `cargo-registry-v1-<hash of Cargo.lock>` | `test` |
| test target | `target` (dev profile) | `cargo-target-test-v1-<rustc>-<hash of Cargo.lock>` | `test` |
| static target | `target` (two musl release targets) | `cargo-target-static-v1-<rustc>-<hash of Cargo.lock>` | `static` |

`<rustc>` is a short hash of `rustc -vV`: a new stable toolchain gives a new key.

1. Only a push to `master` saves, and only when the exact key missed. Pull requests and other
   branches restore and never save, so a branch cannot write a cache that `master` reads.
2. The registry restores an older key when the exact key misses (most crates stay the same).
3. On `master` the target restores only the exact key. A saved target therefore holds the
   dependencies of one `Cargo.lock` and nothing older. Pull requests also take an older key.
4. Before a save, `ops/ci-cache/prune.py` removes what the next run builds again anyway: the
   artefacts of the workspace's own crates (`build/<package>/`, test binaries too), incremental
   data, top-level outputs, and `.crate` files that `Cargo.lock` does not name. Above the cap
   (registry 1 GiB, target 3 GiB, before compression) it skips the save and prints a warning.
   When it finds no workspace crate in the target, it stops with an error: then cargo has a new
   folder layout. (Cargo 1.100 changed it, and until task 0602 the target cache was not saved.)
5. The job `cache-purge` runs after each `master` push. It keeps the newest cache of each kind
   and deletes the others (an older `Cargo.lock` or toolchain). GitHub also evicts caches that
   no run used for 7 days, and caps a repository at 10 GB.
6. CI sets `CARGO_INCREMENTAL=0` and `CARGO_PROFILE_DEV_DEBUG=line-tables-only`. Panics still
   name the file and the line; the target is much smaller.

Bound: at most three caches live at a time, one of each kind, each under its cap.
To start again from empty: raise `v1` to `v2` in the keys, or delete the caches in
the repository's Actions settings (Caches).

## How to check after a merge

```sh
gh run list --workflow ci --branch master --limit 5
gh run view <run id> --log | grep -E 'Cache restored|Cache saved|cache not found|MB ->'
gh cache list --ref refs/heads/master
```

The first `master` run after a `Cargo.lock` change builds the dependencies and saves; the next
run restores them ("Cache restored from key").
