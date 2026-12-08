// Now view: the verdict hero (one sentence + path strip), the current measurement and the
// latest network incidents of the running session.

import { byId, el, patch } from "./dom.js";
import type { IfaceStatus } from "./api/IfaceStatus.js";
import type { ReportEpisode } from "./api/ReportEpisode.js";
import type { RunOrigin } from "./api/RunOrigin.js";
import { fmtDur, fmtTimeShort, headlineLabel, liveLabel, secsSince, stateLabel, verdictLabel } from "./format.js";
import { type MsgKey, t, tDyn, tPlural } from "./i18n.js";
import { planItem, pointLabel, progressText, statusChip } from "./points.js";
import { episodeRow, verdictSentence } from "./report.js";
import { alertWords, loadEvents } from "./events.js";
import { LIVE, isStale, lastDataAt, state } from "./state.js";

/** Short live explanation while no report exists yet (first minute of a session). A layer that
 * one path alone proves gets the router caveat; the monitor decides it (ADR 0010, task 0317).
 * The stall view wins over it: one sentence names the host and the layer as not confirmed
 * (task 0364 rule 5). */
function liveSentence(): string {
  const s = state.status;
  if (!s?.verdict) return t("hero.waiting");
  if (s.host_stalled) return t("vc.live_host_stalled", { layer: verdictLabel(s.verdict)[0] });
  return tDyn("hero.live." + s.verdict, t("hero.waiting")) + (s.router_not_excluded ? " " + t("hero.one_path") : "");
}

/** Headline codes of the layers that one path can prove; `single_<code>` adds the router caveat. */
const LAYER_CODES = ["line", "internet", "upstream", "dns"];

/** The report sentence of a layer disagrees with the live router caveat (task 0317). Other
 * sentences (evidence such as `dhcp_server_changed`) have no caveat to compare. */
function caveatDiffers(code: string, caveat: boolean): boolean {
  if (LAYER_CODES.includes(code)) return caveat;
  return LAYER_CODES.some((c) => code === "single_" + c) && !caveat;
}

/** The time of the open alert that the banner showed last; a change reloads the event list. */
let shownAlertAt: string | null = null;

/** The open outage alert as a banner above the hero (task 0420): the words the run decided, in the UI
 * language. It closes with the recovery; the event list keeps both. */
function renderOutageAlert(): void {
  const a = state.status?.outage_alert ?? null; // an older monitor sends none
  const box = byId("outage-alert");
  box.hidden = a === null;
  if (a) {
    const w = alertWords(a);
    box.className = "alert-banner " + (a.kind === "network" ? "bad" : "warn");
    byId("outage-alert-title").textContent = w.title;
    byId("outage-alert-body").textContent = w.body;
  }
  if ((a?.at ?? null) !== shownAlertAt) {
    shownAlertAt = a?.at ?? null;
    if (state.selectedSession === LIVE) void loadEvents();
  }
}

export function renderHero(): void {
  const s = state.status;
  const hero = byId("hero");
  if (!s) return;
  renderOutageAlert();
  const rep = state.liveReport;
  // The report sentence describes the whole session; it is only used when it agrees with the
  // live verdict, so the hero never shows two different stories. Title and tone follow the
  // sentence that is shown. The report may be up to a minute older than the status, so it must
  // also agree on the router caveat (task 0317).
  // The report must also agree on the stall view: its code is `live_host_stalled` exactly when
  // the status says that the host stalled (task 0364).
  const agrees = rep !== null && rep.verdict === s.verdict && !caveatDiffers(rep.verdict_code, s.router_not_excluded === true)
    && (rep.verdict_code === "live_host_stalled") === s.host_stalled;
  const [label, tone] = agrees ? headlineLabel(rep.verdict, rep.verdict_code) : liveLabel(s);
  const sentence = agrees ? verdictSentence(rep) : liveSentence();
  byId("hero-title").textContent = label;
  const last = isStale() ? lastDataAt() : null;
  if (last) {
    // Stale data is never shown as live (task 0269): grey, the time of the last data first.
    hero.className = "hero neutral stale";
    byId("hero-since").textContent = t("hero.last_data", { t: fmtTimeShort(last), d: fmtDur(secsSince(last)) });
    byId("verdict-explain").textContent = t("hero.stale") + " " + sentence;
    return;
  }
  hero.className = "hero " + tone;
  byId("hero-since").textContent = s.verdict_since ? t("hero.since", { t: fmtTimeShort(s.verdict_since) }) : "";
  byId("verdict-explain").textContent = sentence;
}

export function renderNowMeasure(): void {
  const box = byId("now-meas-body");
  const c = state.control;
  const m = state.status?.session;
  const point = c?.point ?? m?.point ?? null;
  const started = c?.started ?? m?.started ?? null;
  const label = c?.label ?? m?.label ?? null;
  const it = point ? planItem(point) : undefined;
  const rows: HTMLElement[] = [
    el("div", { class: "point", text: point ? pointLabel(point) : t("ctx.no_point") }),
  ];
  const facts = [label, started ? t("now.running_for", { d: fmtDur(secsSince(started)) }) : null].filter(Boolean).join(" · ");
  if (facts) rows.push(el("div", { class: "small muted", text: facts }));
  if (it) {
    rows.push(el("div", { class: "row-wrap" }, statusChip(it.status), el("span", { class: "small", text: progressText(it) })));
    rows.push(el("progress", {
      class: "plan-prog " + it.status,
      max: it.target_s ?? Math.max(it.measured_s, 1),
      value: Math.min(it.measured_s, it.target_s ?? it.measured_s),
      "aria-label": progressText(it),
    }));
  }
  if (c && !c.enabled) rows.push(el("div", { class: "small muted", text: t("now.read_only") }));
  patch(box, el("div", { class: "meas-sum" }, ...rows));
}

/** The text key of an open run by its origin; `not_in_verdict` is not listed (task 0379). */
const OPEN_RUN_KEY = {
  network: "now.open_run",
  own_load: "now.open_run_own_load",
  observer: "now.open_run_observer",
} as const satisfies Partial<Record<RunOrigin, MsgKey>>;

/** Whether the Now view lists an open run of this origin. An origin without a text, also one from
 * a newer monitor, is not listed. */
export function isListed(origin: RunOrigin): origin is keyof typeof OPEN_RUN_KEY {
  return Object.prototype.hasOwnProperty.call(OPEN_RUN_KEY, origin);
}

/**
 * The open runs that the monitor sends (task 0379) and that no report episode covers yet: the
 * report closes an episode only when it ends, so an open one is listed from the live state while
 * it lasts (task 0269). The monitor decides the origin of each run; only a network run is a
 * network incident (bad tone, counted). A run of our own load or of the measuring host is a
 * neutral row and is not counted. `episodes` are the network-caused episodes of the report. Without
 * fresh data the path state is not the state now, so no run is listed as open.
 */
function openRuns(episodes: readonly ReportEpisode[]): { rows: HTMLElement[]; network: number } {
  const s = state.status;
  if (!s || isStale()) return { rows: [], network: 0 };
  let network = 0;
  const rows = Object.values(s.ifaces).flatMap((i) => {
    const run = i.open_run as IfaceStatus["open_run"] | undefined; // an older monitor sends none
    if (!run || !isListed(run.origin)) return [];
    const key = OPEN_RUN_KEY[run.origin];
    const since = new Date(run.since).getTime();
    if (episodes.some((e) => e.iface === i.name && new Date(e.end).getTime() >= since)) return [];
    const isNet = run.origin === "network";
    network += Number(isNet);
    const text = t(key, { state: stateLabel(i.state)[0], t: fmtTimeShort(run.since), d: fmtDur(secsSince(run.since)) });
    return [el("li", null, el("div", { class: "inc-item " + (isNet ? "bad" : "neutral"), "data-key": "open:" + i.name },
      el("span", { class: "mono small inc-iface", text: i.name }), " ", el("span", { text })))];
  });
  return { rows, network };
}

export function renderNowIncidents(): void {
  const list = byId("now-incidents");
  const rep = state.liveReport;
  const obs = byId("now-obs");
  if (!rep) {
    list.replaceChildren(el("li", { class: "empty small", text: t("report.analyzing") }));
    byId("now-inc-count").textContent = "0";
    obs.hidden = true;
    return;
  }
  // The server applies the one rule "counts as network-caused" (task 0401).
  const net = rep.episodes.filter((e) => e.network_caused);
  const open = openRuns(net);
  byId("now-inc-count").textContent = String(net.length + open.network);
  const rows = [...open.rows, ...net.slice(0, 5).map((e) => episodeRow(e, false, true))];
  list.replaceChildren(...(rows.length ? rows : [el("li", { class: "empty small", text: t("now.no_incidents") })]));
  obs.hidden = rep.observer_incidents === 0;
  obs.textContent = tPlural("now.obs_one", "now.obs_other", rep.observer_incidents);
}

export function renderNow(): void {
  renderHero();
  renderNowMeasure();
  renderNowIncidents();
}
