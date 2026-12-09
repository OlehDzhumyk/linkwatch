---
id: 0455
title: G10 test can never fail: test the support pack where it reads files (review 0443 r2 f1)
status: done
priority: p3
size: xs
depends:
branch: t3/w53-0455
---

## Why

## Done when

- [ ] 
- [ ] Owned files: 

## How to check


## Why

Review 0443 r2 f1 (.git/handover/review-0443-s3-opus.md): `crates/lw-support-report/src/guest_file_tests.rs` calls `build_pack` with sessions in memory; `build_pack` reads no file, so G10 (web-pairing.md §12) can never fail. Also the nits f2-f5 of the same review.

## Done when

- [ ] G10 runs the pack entry that reads the data dir (CLI or web download) and fails if `web-guests.toml` content reaches the pack.

## How to check

Full CI on the CI host; make the pack include the file in a temporary commit and see the test fail.
