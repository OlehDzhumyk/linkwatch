---
id: 0699
title: "The secret scan of the full history is green in a manual run"
status: todo
priority: p3
size: xs
depends: 0612
branch:
---

## Why

A manual run of `ci.yml` scans the full history. It reports lines of `pack-hashes.txt` in commit c2bbf91e (found by task 0612, runs 51137003583 and 51137009164). One of the two was read: a content hash, not a key. A run that is always red hides a real secret.

## Done when

- [ ] Both reported lines are read; the report says what each one is, without the value.
- [ ] If both are hashes: an allow rule for exactly this file and this form, with a reason. No rule for a full commit or a folder.
- [ ] A false key in another file still makes the scan red (tried, not committed).

## How to check

The scan of the full history on this Mac, then the job `secrets` of a manual run.

Files you own: `.gitleaks.toml`, `CHANGELOG.md`, `tasks/0699-*.md`
