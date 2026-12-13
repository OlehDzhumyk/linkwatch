// Statistics panel of the Sessions tab (task 0429, docs/design/canary-mark-and-stats.md §2.2):
// day, week, month and the whole kept range, from the daily summaries. The server sums every
// number (`lw_session::stats`); this file only translates and lays them out. An outage with a
// canary that is not healthy, or of unknown health, shows its mark and is never network downtime.

import type { Stats } from "./api/Stats.js";
import type { StatsBlame } from "./api/StatsBlame.js";
import type { StatsOutage } from "./api/StatsOutage.js";
import { fetchStats } from "./client.js";
import { byId, el } from "./dom.js";
import { fmtDur, fmtTime, verdictLabel } from "./format.js";
import { t, tDyn } from "./i18n.js";
import { errorState } from "./ui.js";

/** How often the panel asks again: the daily summaries change once a day, as slowly as the session list. */
const STATS_REFRESH_MS = 300_000;

let shown: Stats | null = null;
/** The newest request. An older answer is dropped, so the last period choice wins. */
let latest = 0;
let loading = false;

const pct = (v: number | null): string => (v === null ? "–" : v.toFixed(2) + " %");

/** Where an outage was: the measuring host for an observer incident, else the layer words. */
function where(o: StatsOutage): string {
  return o.kind === "observer" ? t("stats.where_host") : verdictLabel(o.verdict)[0];
}

function canary(o: StatsOutage): string {
  if (o.canary === "healthy") return t("stats.canary_healthy");
  if (o.canary === "not_healthy") {
    const r = o.canary_reason ? tDyn("report.canary.reason." + o.canary_reason, o.canary_reason) : "–";
    return t("stats.canary_not_healthy", { reason: r });
  }
  return t("stats.canary_unknown");
}

function outageRow(o: StatsOutage): HTMLElement {
  return el("tr", null,
    el("td", { text: where(o) }),
    el("td", { text: fmtTime(o.start) }),
    el("td", { text: fmtDur(o.duration_s) }),
    el("td", { text: canary(o) }));
}

/** Network downtime; "at least" when a day lists only some of its outages (task 0487: the
 * server decides `network_s_lower_bound`). */
function network(b: StatsBlame): string {
  return b.network_s_lower_bound ? t("stats.at_least", { d: fmtDur(b.network_s) }) : fmtDur(b.network_s);
}

function parts(s: Stats): (HTMLElement | null)[] {
  const b = s.blame;
  const change = s.change
    ? s.change.paths.map((p) => t("stats.change_path", { iface: p.iface, before: pct(p.before_pct), now: pct(p.now_pct) })).join(" · ") +
      " · " + t("stats.change_outages", { before: s.change.outages_before, now: s.change.outages_now })
    : t("stats.no_change");
  const hours = s.worst_hours.map((h) => String(h.hour).padStart(2, "0") + ":00 UTC (" + fmtDur(h.bad_s) + ")").join(", ");
  return [
    el("p", { class: "small", text: t("stats.range", { from: s.from, to: s.to }) + " · " + t("stats.days", { m: s.days.measured, n: s.days.total, i: s.days.incomplete }) }),
    s.days.today ? el("p", { class: "small muted", text: t("stats.today") }) : null,
    s.newer_skipped ? el("p", { class: "small muted", text: t("stats.newer", { n: s.newer_skipped }) }) : null,
    el("ul", null, ...s.paths.map((p) => el("li", { text: p.iface + ": " + t("stats.available", { pct: pct(p.availability_pct) }) }))),
    el("p", { class: "small", text: t("stats.change") + ": " + change }),
    el("p", { class: "small", text: t("stats.blame", { net: network(b), host: fmtDur(b.observer_s), inc: fmtDur(b.inconclusive_s), bad: fmtDur(b.canary_not_healthy_s), unk: fmtDur(b.canary_unknown_s) }) }),
    b.network_s_lower_bound ? el("p", { class: "small muted", text: t("stats.lower_bound") }) : null,
    hours ? el("p", { class: "small", text: t("stats.worst_hours") + ": " + hours }) : null,
    s.outages.length
      ? el("table", { class: "tbl" },
          el("thead", null, el("tr", null, ...["stats.col_where", "stats.col_start", "stats.col_len", "stats.col_canary"].map((k) => el("th", { text: tDyn(k, k) })))),
          el("tbody", null, ...s.outages.map(outageRow)))
      : el("p", { class: "small muted", text: t("stats.no_outages") }),
    s.outages_more ? el("p", { class: "small muted", text: t("stats.more", { n: s.outages_more }) }) : null,
  ];
}

function render(): void {
  if (!shown) return;
  byId("stats-body").replaceChildren(...parts(shown).filter((x): x is HTMLElement => x !== null));
}

function loadingLine(): HTMLElement {
  return el("p", { class: "small muted", text: t("stats.loading") });
}

/**
 * Loads the period of the select. `shown` holds the numbers on screen and only those: the numbers
 * of another period leave the screen when a load starts, and the panel says "loading" until the
 * answer. A failed load keeps the numbers of the same period (a background refresh, like the
 * session list); the error state with retry shows only when no numbers are on screen.
 */
export async function loadStats(): Promise<void> {
  const period = (byId("stats-period") as HTMLSelectElement).value;
  const mine = ++latest;
  loading = true;
  if (shown && shown.period !== period) shown = null;
  if (!shown) byId("stats-body").replaceChildren(loadingLine());
  const s = await fetchStats(period);
  if (mine !== latest) return;
  loading = false;
  if (!s) {
    if (!shown) byId("stats-body").replaceChildren(errorState(t("stats.failed"), () => void loadStats()));
    return;
  }
  shown = s;
  render();
}

/** The period select. */
export function initStats(): void {
  const sel = byId("stats-period") as HTMLSelectElement;
  sel.replaceChildren(...["day", "week", "month", "all"].map((p) => el("option", { value: p, text: tDyn("stats.period." + p, p) })));
  sel.value = "week";
  sel.addEventListener("change", () => void loadStats());
}

/** The first load at page start (no session needed: the numbers are of all sessions), then every 5 minutes. */
export function startStats(): void {
  void loadStats();
  setInterval(() => void loadStats(), STATS_REFRESH_MS);
}

/** Re-draws the panel (after a language change). */
export function refreshStats(): void {
  const sel = byId("stats-period") as HTMLSelectElement;
  for (const o of Array.from(sel.options)) o.text = tDyn("stats.period." + o.value, o.value);
  if (shown) render();
  else if (loading) byId("stats-body").replaceChildren(loadingLine());
}
