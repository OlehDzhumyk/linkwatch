# Decisions (ADR)

One line for each record. The status is the line `Status` of the record; the record wins.
A new record starts from [0000-template.md](0000-template.md), takes the next number, and adds its line here.

| ADR | Title | Status |
|---|---|---|
| [0001](0001-pure-core-io-at-the-edges.md) | The decision logic is a pure core; IO stays at the edges | accepted |
| [0002](0002-layer-verdict-and-attribution.md) | Two verdict systems with one headline | accepted |
| [0003](0003-golden-snapshots-guard-refactors.md) | Golden snapshots guard refactors; behaviour changes are reviewed entry by entry | accepted |
| [0004](0004-extensions-behind-features.md) | Extensions sit behind cargo features | accepted; the freeze ended on 2026-12-21 (owner). The rest holds. |
| [0005](0005-verify-in-docker-not-on-the-measuring-host.md) | Verify in Docker CI, not on the measuring host | accepted; the place of the builds changed on 2026-12-22 (owner) |
| [0006](0006-size-limits-with-a-ratchet.md) | Size limits with a ratchet | accepted |
| [0007](0007-cargo-workspace-enforces-layers.md) | A cargo workspace enforces the layers | accepted (W1 to W11 done, task 0213) |
| [0008](0008-deterministic-gates.md) | Deterministic gates: clippy lists per crate, commit trailers for golden and baseline changes, hooks are a seatbelt | accepted |
| [0009](0009-unseen-isp-hop-is-upstream-not-line.md) | An unseen ISP hop gives `upstream_problem`, not `line_problem` | accepted |
| [0010](0010-one-path-names-a-layer-with-gateway-evidence.md) | One path names a layer only with the gateway evidence of its episode | accepted, amended by ADR 0027: two or more failing paths need the same evidence, and an answer of the ISP hop counts as a router answer; also with one path, only a real answer of the hop gives `internet_problem` |
| [0011](0011-an-episode-cut-by-a-monitor-gap-is-marked-not-joined.md) | An episode cut at its start by a monitor gap is marked, not joined | accepted |
| [0012](0012-ipv6-is-additive.md) | IPv6 results are additive fields of the same sample, judged as separate evidence | accepted |
| [0013](0013-continuous-mode-retention-and-daily-summaries.md) | Continuous mode keeps a data dir inside an age and a byte budget; daily summaries and bundles outlive day files | accepted |
| [0014](0014-automatic-token-and-home-network-listen-by-default.md) | A new install makes its own web token and listens on the home network by default | accepted; changed in part by ADR 0021 |
| [0015](0015-network-change-splits-the-session.md) | A network change splits the session | accepted |
| [0016](0016-pairing-by-code-the-new-browser-shows-the-owner-approves.md) | Pairing by code: the new browser shows, the owner approves | accepted; changed in part by ADR 0021 |
| [0017](0017-guest-credentials-in-a-service-written-file.md) | Guest credentials in a service-written file | accepted; changed in part by ADR 0021 |
| [0018](0018-evidence-bundle.md) | An incident evidence bundle is a versioned, redacted copy of the raw facts around an incident | approved by the owner 2026-12-09 (every owner question: answer a, the recommended one) |
| [0019](0019-tls-provider-pre-release-until-after-1-0.md) | The TLS provider stays the pinned pre-release `rustls-rustcrypto` for 1.0; a change to `ring` comes after 1.0 | decided by the coordinator 2026-12-10 on the owner's mandate (owner may revert); decision 3 done in task 0495, 2026-12-22: the provider is `ring` |
| [0020](0020-one-build-thread.md) | All whole-session web builds run on one long-lived thread | decided by the coordinator 2026-12-11 (owner may revert) |
| [0021](0021-own-key-for-each-browser-full-access-only-on-the-host.md) | Each browser has its own key; only the host gives full access | accepted (owner, 2026-12-21: decisions 2A and 3A of task 0564, the spec, and full access for everyone at home) |
| [0022](0022-rtt-percentiles-from-bounded-counts.md) | RTT percentiles come from bounded counts per value | accepted (task 0238; decided by the coordinator, 2026-12-22) |
| [0023](0023-a-healthy-third-path-keeps-the-verdict-mixed.md) | A healthy third path keeps the verdict `mixed` | accepted (task 0127; decided by the owner, 2026-12-22) |
| [0024](0024-the-session-stores-the-signals-its-platform-gives.md) | The session stores the signals that its platform gives | accepted (tasks 0405, 0626; the owner accepted the design, option a) for D1 to D5, 2026-12-22) |
| [0025](0025-a-busy-channel-is-judged-against-its-usual-level.md) | A busy channel is judged against its usual level | accepted (task 0636; the owner approved the change of the conclusions, 2026-12-22) |
| [0026](0026-device-history-in-one-file-after-a-yes-for-each-network.md) | The device history is one file, and each network needs its own yes | accepted (task 0690; the owner, 2026-12-22) |
| [0027](0027-two-paths-need-a-router-answer-to-name-a-layer-beyond-it.md) | Two failing paths name a layer beyond the router only with a router answer | accepted (task 0770; decisions 1, 3 and 4 changed by task 0816; decisions 1, 2 and 4 by task 0819). Amends ADR 0010. |
