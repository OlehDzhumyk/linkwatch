# First screen: the canary answer (design 0270, step 1)

Status: built (task 0270 is done); the draft is of 2026-12-08.
Task: [tasks/done/0270-ux3-a-person-without-network-knowledge-sees-one-problem-and.md](../../tasks/done/0270-ux3-a-person-without-network-knowledge-sees-one-problem-and.md).
Mockup: [first-screen.html](first-screen.html), screenshots `first-screen-1-ok.png` to
`first-screen-4-host.png`. All values are synthetic (demo host `canary-demo`, 192.0.2.0/24).

The first screen is the top of the Now view. It answers the canary question of
[EVIDENCE-AND-CANARY.md](EVIDENCE-AND-CANARY.md) 3.0 for a person without network knowledge:

1. **Where** is the problem (one problem only)?
2. **Since when and for how long?**
3. **Can I trust it?** (the canary health mark of 0435)
4. **What do I do next?** (one step)

Fixed limits:

- No new `Verdict`, cause or `Attribution` value; the analyzer is frozen. The "where" words are
  the existing words of the live verdict (`hero.live.*`), the headline codes (`vc.*`,
  `headline.*`) and the stall sentence (`vc.live_host_stalled`).
- The UI never computes the canary health. It shows the field of 0435 as it comes.
- The first sentence has no interface name, no RTT and no dBm (0267 critic items 1-3).
  Numbers and interface names go to **Details**.

## 1. Layout (top to bottom)

| # | Part | Answers | Words (EN key) | Source field |
|---|---|---|---|---|
| 1 | Title (1-3 words), tone colour | where | `verdict.<v>`, `headline.<code>`, new `canary.title_bad` | `status.verdict`, `status.host_stalled`, `report.verdict_code` (today: `headlineLabel`, `liveLabel`); `status.canary.healthy` (new, 0435) |
| 2 | Trust mark (pill next to the title) | trust | new `canary.ok`, `canary.bad`, `canary.pending`, `canary.reason.<code>` | new: `status.canary: CanaryMark \| null` (0435) |
| 3 | First sentence | where | `hero.live.<v>` (+ `hero.one_path`), `vc.live_host_stalled`, `vc.<code>` for the evidence codes of `HEADLINE` in `format.ts` | `status.verdict`, `status.router_not_excluded`, `status.host_stalled`, `report.verdict_code` |
| 4 | When line | since when, how long | `hero.since` (exists), new `hero.for` | `status.verdict_since`, `status.now`; when not healthy: new `status.canary.since` (0435) |
| 5 | Next step (boxed, one sentence or two) | what next | new `next.<key>` (section 4) | the key of part 1 (no new rule: one text per title) |
| 6 | Alert line (only while an alert is open) | — | new `hero.alert_open` | `status.outage_alert.at`, `.kind` (exists, 0420) |
| 7 | Last outage line (only when the title is "All OK") | since when, how long (past) | new `hero.last_outage`, `hero.no_outage` | newest `report.episodes[]` with `network_caused`: `start`, `end`, `duration_s`, `cause` |
| 8 | Path strip, simple: This device → Wi-Fi / Cable → Router → Provider → Internet; tone per hop, no numbers | where (picture) | `now.this_device`, new `strip.wifi`, `strip.cable`, `now.router`, `now.provider`, `now.internet` | `status.ifaces[].role`, `.state`, `.last` (exists) |
| 9 | Details (closed disclosure) | — | the report headline sentence (`vc.*`, may hold dBm or an interface name); today's strip with names, RTT, dBm, gateway | `report.verdict_code`, `report.verdict_args`; `status.ifaces` |

Below the first screen, nothing changes: Paths, Measuring, Last hour, Recent incidents.

Rules of the layout (formatting only, no rule of the analyzer):

1. The title and the first sentence tell one story. They come from the same source as today
   (`renderHero`: the report sentence only when it agrees with the live verdict).
2. When `status.canary.healthy` is `false`, the title is "Canary not healthy" for every verdict.
   The first sentence is `vc.live_host_stalled` when `host_stalled`, else new
   `canary.not_confirmed` ("The paths show: {layer}. This is not confirmed as a network fault.").
   The next step is `next.canary_bad`. Nothing on the first screen blames the network.
3. The open outage alert of 0420 is one line inside the hero (part 6), not a second banner with
   the same words. The full alert text stays in the event list.
4. The strip colours the hop of the headline. Under a Wi-Fi, cable, router, line or internet
   headline, a DNS failure is not a second warning: the Internet hop keeps the tone of the
   headline, and "DNS fails" moves to Details (section 3, hard case A).
5. Stale data (0269) keeps today's rule: grey, "Last data at …" first; the trust mark shows
   `canary.pending`, the next step `next.stale`.

## 2. The four states (what the mockup shows)

Times are synthetic. "now" = 14:25.

| | 1. All good | 2. Wi-Fi of this device bad, cable good | 3. Internet down on all paths | 4. Canary not healthy (host stalled) |
|---|---|---|---|---|
| Live facts | `all_ok`, canary healthy | `wifi_problem`, since 14:18, canary healthy | `internet_problem`, since 14:11, alert open since 14:12, canary healthy | `host_stalled`, paths show `internet_problem`, canary not healthy since 14:23 (reason `host_stalled`) |
| Title EN | All OK | Wi-Fi problem | Internet problem | Canary not healthy |
| Title UK | Усе гаразд | Проблема Wi-Fi | Проблема інтернету | Канарка несправна |
| Mark EN | Canary healthy | Canary healthy | Canary healthy | The measuring host runs late |
| Mark UK | Канарка справна | Канарка справна | Канарка справна | Вимірювальний пристрій запізнюється |
| Sentence EN | All monitored paths answer normally. | The cable path works, Wi-Fi fails: the fault is on the wireless hop. | The provider answers, internet targets do not. | The measuring host ran late, so its probes can have timed out on the host. The paths show: Internet problem. This is not confirmed as a network fault. |
| Sentence UK | Усі шляхи відповідають нормально. | Кабель працює, Wi-Fi ні: збій на бездротовій ділянці. | Провайдер відповідає, а цілі в інтернеті ні. | Вимірювальний пристрій запізнювався, тому його проби могли не дочекатися відповіді через сам пристрій. Шляхи показують: Проблема інтернету. Збій мережі не підтверджено. |
| When EN | since 08:12 · for 6 h 13 min | since 14:18 · for 7 min | since 14:11 · for 14 min | since 14:23 · for 2 min |
| When UK | з 08:12 · уже 6 год 13 хв | з 14:18 · уже 7 хв | з 14:11 · уже 14 хв | з 14:23 · уже 2 хв |
| Next EN | Nothing to do. linkwatch keeps watching. | Restart the Wi-Fi on the router, or move this device closer. Do not call the provider: the cable works. | Wait 15 minutes. If it lasts, call the provider: your router and the line answer. | Do not restart the router or call the provider. Open Diagnostics → Observer & session. |
| Next UK | Нічого робити не треба. linkwatch і далі стежить. | Перезапустіть Wi-Fi на роутері або перенесіть пристрій ближче. Не телефонуйте провайдеру: кабель працює. | Зачекайте 15 хвилин. Якщо не минеться, телефонуйте провайдеру: ваш роутер і лінія відповідають. | Не перезапускайте роутер і не телефонуйте провайдеру. Відкрийте «Діагностика» → «Спостерігач та сесія». |
| Extra line | Last outage: Wi-Fi problem, 11:40, lasted 3 min. | — | Alert sent at 14:12. | — |
| Strip | all green | Wi-Fi red, Cable green, rest green | both paths green to Provider, Internet red | This device red, all other hops grey (not confirmed) |

The Rejects walk (can a reader answer the 4 questions from the mockup alone):

1. All good: where = nowhere ("All OK"); when = since 08:12, 6 h 13 min; trust = canary healthy;
   next = nothing to do.
2. Wi-Fi bad: where = the Wi-Fi between this device and the router; when = since 14:18, 7 min;
   trust = canary healthy; next = restart the router's Wi-Fi or move closer, do not call the
   provider.
3. Internet down: where = beyond the provider's first hop, not at home; when = since 14:11,
   14 min; trust = canary healthy; next = wait 15 min, then call the provider.
4. Host stalled: where = the measuring host, not the network; when = since 14:23, 2 min; trust =
   no (canary not healthy, reason named); next = leave the network alone, look at the host.
   No word blames the network.

## 3. Hard cases

| Case | Title | First sentence | Mark | When | Next step | Notes |
|---|---|---|---|---|---|---|
| A. DNS fails while Wi-Fi is the headline | Wi-Fi problem | `hero.live.wifi_problem` | from `canary` | `verdict_since` | `next.wifi_problem` | Whose problem: the headline's. The DNS failure of the Wi-Fi path is part of the Wi-Fi fault. The Internet hop keeps the headline tone; "DNS fails" is in Details only. A `dns` headline comes only from the classifier (`Verdict::Dns`) |
| B. One-path layer (ADR 0010) | `verdict.<v>` | `hero.live.<v>` + `hero.one_path` ("With one path, the router itself is not excluded.") | from `canary` | `verdict_since` | `next.<v>` + new `next.one_path` ("Connect a cable to tell Wi-Fi from the line.") | The caveat stays in the first screen: it changes who may be to blame |
| C. Live verdict `unknown` at start | `verdict.unknown` (neutral) | `hero.waiting` | `canary.pending` until the field comes | empty | `next.unknown` ("Wait. The first answer comes in a few minutes.") | No alert (0420: `Unknown` gives none) |
| D. First 15 min (0419) | as C or the live verdict | as C or the live verdict | `canary.pending` or the mark | `verdict_since` | the first-run card of 0419 is above the Details, below the next step | Card: check result (`GO`, `GO WITH CAVEATS`, `NO-GO`) with its `fix:` lines; after 15 min the baseline per path. `NO-GO` makes the mark "not healthy" (0435), so no network blame |
| E. Outage ended 2 min ago | All OK | `hero.live.all_ok` | from `canary` | since 14:23 · for 2 min | `next.all_ok` | Part 7: "Last outage: Internet problem, 14:11, lasted 12 min, ended 2 min ago." The alert line is gone (recovery closed it); the event list has the recovery |
| F. Open alert banner of 0420 | from the live verdict | from the live verdict | from `canary` | `verdict_since` | from the title | One line in the hero: "Alert sent at {t}." An alert of kind `host_stalled` gives "Alert sent at {t}: measuring host, not the network." The separate banner goes |

## 4. Words (new keys, EN and UK)

Existing keys keep their words. New keys (all in `locale_en.ts` and `locale_uk.ts`):

| Key | EN | UK |
|---|---|---|
| `hero.for` | for {d} | уже {d} |
| `hero.alert_open` | Alert sent at {t}. | Сповіщення надіслано о {t}. |
| `hero.alert_open_host` | Alert sent at {t}: measuring host, not the network. | Сповіщення надіслано о {t}: вимірювальний пристрій, а не мережа. |
| `hero.last_outage` | Last outage: {layer}, {t}, lasted {d}. | Останній збій: {layer}, {t}, тривав {d}. |
| `hero.last_outage_recent` | Last outage: {layer}, {t}, lasted {d}, ended {ago} ago. | Останній збій: {layer}, {t}, тривав {d}, закінчився {ago} тому. |
| `hero.no_outage` | No outages in this session. | У цьому сеансі збоїв не було. |
| `hero.details` | Details | Подробиці |
| `strip.wifi` | Wi-Fi | Wi-Fi |
| `strip.cable` | Cable | Кабель |
| `canary.ok` | Canary healthy | Канарка справна |
| `canary.pending` | Canary check not done yet | Перевірку канарки ще не завершено |
| `canary.bad` | Canary not healthy: {reason} | Канарка несправна: {reason} |
| `canary.title_bad` | Canary not healthy | Канарка несправна |
| `canary.not_confirmed` | The paths show: {layer}. This is not confirmed as a network fault. | Шляхи показують: {layer}. Збій мережі не підтверджено. |
| `canary.reason.host_stalled` | The measuring host runs late | Вимірювальний пристрій запізнюється |
| `canary.reason.readiness_no_go` | The start check found a blocking problem | Перевірка на старті знайшла блокувальну проблему |
| `canary.reason.host_alert` | A host alert is open: {kind} | Відкрите сповіщення пристрою: {kind} |
| `canary.help` | The canary is this measuring device. Its answer counts only while it runs well. | Канарка — це цей вимірювальний пристрій. Його відповідь чогось варта, лише поки він працює справно. |
| `next.all_ok` | Nothing to do. linkwatch keeps watching. | Нічого робити не треба. linkwatch і далі стежить. |
| `next.wifi_problem` | Restart the Wi-Fi on the router, or move this device closer. Do not call the provider: the cable works. | Перезапустіть Wi-Fi на роутері або перенесіть пристрій ближче. Не телефонуйте провайдеру: кабель працює. |
| `next.wired_problem` | Check the cable and the router port. The Wi-Fi works. | Перевірте кабель і порт роутера. Wi-Fi працює. |
| `next.router_problem` | Restart the router. | Перезапустіть роутер. |
| `next.line_problem` | Call the provider: the line fails after your router. | Телефонуйте провайдеру: лінія обривається після вашого роутера. |
| `next.internet_problem` | Wait 15 minutes. If it lasts, call the provider: your router and the line answer. | Зачекайте 15 хвилин. Якщо не минеться, телефонуйте провайдеру: ваш роутер і лінія відповідають. |
| `next.upstream_problem` | Wait 15 minutes. If it lasts, call the provider: your router answers. | Зачекайте 15 хвилин. Якщо не минеться, телефонуйте провайдеру: ваш роутер відповідає. |
| `next.router_or_beyond` | Look at the lights of the router and open its page from a device on a cable. No page: restart the router. The page opens: look at its internet (WAN) status. | Подивіться на індикатори роутера і відкрийте його сторінку з пристрою на кабелі. Не відкривається: перезапустіть роутер. Відкривається: перевірте на ній стан інтернету (WAN). |
| `next.dns` | Restart the router. If names still fail, call the provider. | Перезапустіть роутер. Якщо імена й далі не розпізнаються, телефонуйте провайдеру. |
| `next.mixed` | Look at each path below: they fail at different points. | Перегляньте кожен шлях нижче: вони обриваються в різних місцях. |
| `next.single_path` | Connect a cable to tell Wi-Fi from the line. | Під'єднайте кабель, щоб відрізнити Wi-Fi від лінії. |
| `next.one_path` | Connect a cable to tell Wi-Fi from the line. | Під'єднайте кабель, щоб відрізнити Wi-Fi від лінії. |
| `next.unknown` | Wait. The first answer comes in a few minutes. | Зачекайте. Перша відповідь буде за кілька хвилин. |
| `next.canary_bad` | Do not restart the router or call the provider. Open Diagnostics → Observer & session. | Не перезапускайте роутер і не телефонуйте провайдеру. Відкрийте «Діагностика» → «Спостерігач та сесія». |
| `next.stale` | Check that linkwatch runs on the measuring host. | Перевірте, що linkwatch працює на вимірювальному пристрої. |
| `next.evidence` | Read the Details: the report found a fact outside the outages. | Прочитайте подробиці: звіт знайшов факт поза збоями. |

`next.evidence` is for the evidence headlines of `HEADLINE` in `format.ts` (`other_network`,
`dhcp_server_changed`, `router_resets`, `nothing_measured`, `little_measured`, `nothing_read`,
`little_read`, `all_points_polluted`). The next-step key is a function of the title only: one text per title,
no new rule.

## 5. API fields

Existing (no change): `StatusResponse.verdict`, `verdict_since`, `now`, `router_not_excluded`,
`host_stalled`, `ifaces[].role|state|last`, `outage_alert`; `ReportResponse.verdict_code`,
`verdict_args`, `episodes[]` (`start`, `end`, `duration_s`, `cause`, `network_caused`).

New (each by the task that owns the rule):

| Field | Type | Task | Meaning |
|---|---|---|---|
| `StatusResponse.canary` | `CanaryMark \| null` | 0435 | `null`: older monitor, or not decided yet (UI: `canary.pending`) |
| `CanaryMark.healthy` | `boolean` | 0435 | the one rule of design 3.0, live inputs only |
| `CanaryMark.since` | `string \| null` (RFC 3339) | 0435 | when the mark last changed; the "when" of state 4 |
| `CanaryMark.reasons` | `Array<CanaryReason>` | 0435 | empty when healthy; most serious first |
| `CanaryReason` | `{ code: "readiness_no_go" \| "host_stalled" \| "host_alert", kind: HostAlertKind \| null }` | 0435 | `kind` only for `host_alert` |
| `StatusResponse.first_run` | `FirstRun \| null` | 0419 | the start check card; its fields and the time that it shows: [first-run.md](first-run.md) §2.4 and §3 (they replace the first draft here) |

## 6. Split of the code work

| Work | Task | Files (main) |
|---|---|---|
| New hero layout (parts 1-9), Details disclosure, simple strip, alert line in the hero (no second banner), last outage line, `next.*` and `hero.*` keys, `canary.pending` slot hidden while `status.canary` is absent from the API type | 0270 step 2 | `src/web/ui/index.html`, `src/web/ui/src/now.ts`, new `src/web/ui/src/next_step.ts`, `src/web/ui/src/topology.ts`, `locale_en.ts`, `locale_uk.ts`, `style.css`, `dist`, CHANGELOG |
| First-run card (check result, `fix:` lines, baseline after 15 min) in the slot under the next step; `status.first_run` | 0419 | as in task 0419 |
| `canary_health.rs` rule, `status.canary`, the mark and the not-healthy title, `canary.*` keys, the not-healthy next step | 0435 | as in task 0435 |

0270 step 2 adds no Rust: it uses existing fields only. Until 0435 adds `status.canary`, the
mark slot is empty. After 0435, `null` shows `canary.pending`. The UI never shows "healthy"
without the field: a missing signal is unknown, never good.
