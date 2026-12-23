---
id: 0768
title: "Verify the numbers: a script that compares a session with a packet capture, and one session by hand"
status: blocked
priority: p2
size: m
depends:
branch:
---

## Why

Nobody has compared the numbers of linkwatch with an independent program. The fault lab (0740 to 0748) tests the conclusions; this task tests the numbers under them.
The owner accepted the session and its limits on 2026-12-23. Blocked until the pause ends and the owner names the day: the owner takes part. Specification: [docs/design/reference-tools.md](../docs/design/reference-tools.md), sections 3 to 6.

## Done when

- [ ] A script reads the output of `tshark` and a session, makes the pairs of section 5 and gives bias, limits of agreement, percentiles and each disagreement about a loss. It is a tool, not a part of the product.
- [ ] Tests with invented data: a constant error of 20 ms fails (the correlation is 1 there); a reply after 900 ms is explained; more than 1 % without a pair makes the run invalid; a capture that lost packets makes the run invalid.
- [ ] The pass limits stand in the script and in git before the run. They do not change after it.
- [ ] The three parts of section 5 ran once on a Linux computer with a second Linux computer on a cable. The owner was present. lab and the other CI hosts had no CI job at that time.
- [ ] The report has the table of limits with the results, without addresses, names and models. The capture stays outside the repository and is deleted after the report.
- [ ] Each result outside a limit has its cause (first the reference, then linkwatch) or a new task.

## How to check

The tests of the script; a second person runs it on the same files and gets the same table.

Files you own: new `tools/reference/**`, `docs/design/reference-tools.md` (results), `tasks/0768-*.md`
