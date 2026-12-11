---
id: 0417
title: Design: all-evidence collection and the canary journey (download to daily use)
status: done
priority: p1
size: m
depends:
branch: t3/w25-0417
---

## Why

Owner 2026-12-08: finish the started tasks (0224, 0414), then shift the focus to (1) quality collection of all possible data for analysis and (2) convenient interaction with the person, from the download from the internet to daily use as an "internet canary". The analyzer scope is frozen: layer + blame + honest inconclusive; no new cause names before 1.0. Deterministic naming of every fault is an endless race; raw evidence helps the person when the verdict is inconclusive. Model: Opus. Kind: design (docs only); the owner approves before code.

## Done when

- [x] docs/design/EVIDENCE-AND-CANARY.md: data-source inventory, incident evidence bundle, person journey, gaps vs today, ranked task list, queue re-plan, at most 3 owner questions.
- [x] New task files (status todo) for the ranked list; ROADMAP and RELEASE-1.0 point to the design.
- [x] Owned files: docs/design/EVIDENCE-AND-CANARY.md, tasks/done/0417-*.md, tasks/done/0418-*.md, tasks/done/0419-*.md, tasks/done/0420-*.md, tasks/done/0421-*.md, tasks/done/0422-*.md, tasks/done/0423-*.md, tasks/done/0424-*.md, tasks/done/0425-*.md, tasks/0426-*.md, tasks/0427-*.md, tasks/done/0428-*.md, tasks/done/0429-*.md, tasks/0430-*.md, tasks/done/0431-*.md, tasks/done/0432-*.md, tasks/done/0433-*.md, tasks/done/0434-*.md, tasks/0435-*.md, tasks/0326-*.md, docs/ROADMAP.md, docs/RELEASE-1.0.md

## How to check

The owner reads the design and answers the questions.


## Result

Round 1: design and tasks 0418-0428. Round 2 (review r1, owner answers 2026-12-08): journal reader instead of D-Bus and /dev/kmsg (0423), alerts without digest (0420), statistics view (0429), Raspberry Pi image after 1.0 (0430), evidence levels, escalation advisor and playbooks (0431-0433), file ownership and parallel waves (design 4.1), sizes and fail-on-master tests per task, 0326 gets daily summaries and the bundle budget. One open owner question: journal group access.
Round 3 (owner corrections 2026-12-08): canary is the observation mode, not a level (levels `basic`, `diagnose`, `deep`); canary question and health mark at the centre (design 3.0, 0435); Wi-Fi not connected and hot-add (design 3.1, 0434); router access as its own opt-in step (design 7.5, after 1.0, no task); first-boot Wi-Fi setup in 0430.
