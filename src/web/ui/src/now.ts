// Now view: the first screen (title, plain sentence, since when, next step, path strip; numbers in
// Details), the current measurement and the latest network incidents of the running session.

import { byId, el, patch } from "./dom.js";
import { renderFirstRun } from "./first_run.js";
import type { IfaceStatus } from "./api/IfaceStatus.js";
import type { ReportEpisode } from "./api/ReportEpisode.js";
import type { ReportResponse } from "./api/ReportResponse.js";
import type { RunOrigin } from "./api/RunOrigin.js";
import type { StatusResponse } from "./api/StatusResponse.js";
import { fmtDur, fmtTimeShort, headlineLabel, isEvidenceCode, liveLabel, nextStep, secsSince, stateLabel, verdictLabel } from "./format.js";
import { type MsgKey, t, tDyn, tPlural } from "./i18n.js";
import { planItem, pointLabel, progressText, statusChip } from "./points.js";
import { episodeRow, verdictSentence } from "./report.js";
import { alertWords, canaryWords, loadEvents } from "./events.js";
import { LIVE, isStale, lastDataAt, state } from "./state.js";
import { renderTopology } from "./topology.js";
import { renderMarkBox } from "./mark.js";

/** An outage that ended less than this ago says how long ago; for an older one the clock time of
 * its start is enough. One hour: the time in which a person still asks "is it over?". */
const RECENT_OUTAGE_S = 3600;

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
  if (code.endsWith("_part")) return caveat; // a part of several paths proves the layer (ADR 0027)
  if (LAYER_CODES.includes(code)) return caveat;
  return LAYER_CODES.some((c) => code === "single_" + c) && !caveat;
}

/** The time of the open alert that the hero showed last; a change reloads the event list. */
let shownAlertAt: string | null = null;

/** The open outage alert as one line of the hero (task 0270): the run decides it, with or without
 * ntfy. Its full words are in Details and in the event list. It closes with the recovery. */
function renderAlertLine(): void {
  const a = state.status?.outage_alert ?? null; // an older monitor sends none
  const line = byId("hero-alert");
  const full = byId("hero-alert-text");
  line.hidden = full.hidden = a === null;
  line.textContent = a
    ? t(a.kind === "host_stalled" ? "hero.alert_open_host" : "hero.alert_open", { t: fmtTimeShort(a.at) })
    : "";
  const words = a ? alertWords(a) : null;
  full.textContent = words ? words.title + ". " + words.body : "";
  if ((a?.at ?? null) !== shownAlertAt) {
    shownAlertAt = a?.at ?? null;
    if (state.selectedSession === LIVE) void loadEvents();
  }
}

/** The live canary health mark of the last tick (task 0461), one line right after the alert line
 * (slot `hero-canary` in index.html, review 0461 r2 f4). No mark (an older monitor, or the start
 * check has not ended) and stale data show no line: never "healthy" by default. */
function renderCanaryLine(stale: boolean): void {
  const canaryBox = byId("hero-canary");
  const c = stale ? null : state.status?.canary ?? null;
  canaryBox.hidden = c === null;
  canaryBox.textContent = c ? canaryWords(c, "now.canary.healthy", "now.canary.not_healthy") : "";
  canaryBox.className = "small canary-live " + (c === null ? "" : c.healthy ? "ok muted" : "warn");
}

/** The newest network outage of the session, shown only under the title "All OK". */
function renderLastOutage(allOk: boolean, now: string): void {
  const line = byId("hero-last");
  const rep = state.liveReport;
  line.hidden = !allOk || rep === null;
  if (line.hidden || !rep) return;
  const newest = rep.episodes.filter((e) => e.network_caused)
    .sort((a, b) => Date.parse(b.end) - Date.parse(a.end))[0];
  if (!newest) {
    line.textContent = t("hero.no_outage");
    return;
  }
  const ago = secsSince(newest.end, now);
  const args = { layer: verdictLabel(newest.cause)[0], t: fmtTimeShort(newest.start), d: fmtDur(newest.duration_s) };
  line.textContent = ago < RECENT_OUTAGE_S
    ? t("hero.last_outage_recent", { ...args, ago: fmtDur(ago) })
    : t("hero.last_outage", args);
}

/** The report of the session, only when it agrees with the live verdict: the hero never shows two
 * different stories. The report may be up to a minute older than the status, so it must also
 * agree on the router caveat (task 0317) and on the stall view (task 0364). */
function agreeingReport(s: StatusResponse): ReportResponse | null {
  const rep = state.liveReport;
  const agrees = rep !== null && rep.verdict === s.verdict && !caveatDiffers(rep.verdict_code, s.router_not_excluded === true)
    && (rep.verdict_code === "live_host_stalled") === s.host_stalled;
  return agrees ? rep : null;
}

function whenLine(s: StatusResponse): string {
  if (!s.verdict_since || !s.verdict || s.verdict === "unknown") return "";
  return t("hero.since", { t: fmtTimeShort(s.verdict_since) }) + " · "
    + t("hero.for", { d: fmtDur(secsSince(s.verdict_since, s.now)) });
}

export function renderHero(): void {
  const s = state.status;
  if (!s) return;
  const hero = byId("hero");
  const rep = agreeingReport(s);
  const [label, tone] = rep ? headlineLabel(rep.verdict, rep.verdict_code) : liveLabel(s);
  const evidence = rep !== null && isEvidenceCode(rep.verdict_code);
  // The first sentence has plain words (task 0270). The report sentence can hold numbers and
  // interface names, so it goes to Details; an evidence headline is its own first sentence.
  const sentence = evidence ? verdictSentence(rep) : liveSentence();
  const detail = rep ? verdictSentence(rep) : "";
  byId("hero-report").textContent = detail === sentence ? "" : detail;
  byId("hero-title").textContent = label;
  const last = isStale() ? lastDataAt() : null;
  byId("hero-next-text").textContent = nextStep({
    stale: last !== null, hostStalled: s.host_stalled, evidence,
    verdict: s.verdict, routerNotExcluded: s.router_not_excluded === true,
  });
  renderAlertLine();
  renderCanaryLine(last !== null);
  renderFirstRun();
  renderLastOutage(!last && !evidence && !s.host_stalled && s.verdict === "all_ok", s.now);
  renderTopology();
  if (last) {
    // Stale data is never shown as live (task 0269): grey, the time of the last data first.
    hero.className = "hero neutral stale";
    byId("hero-since").textContent = t("hero.last_data", { t: fmtTimeShort(last), d: fmtDur(secsSince(last)) });
    byId("verdict-explain").textContent = t("hero.stale") + " " + sentence;
    return;
  }
  hero.className = "hero " + tone;
  byId("hero-since").textContent = whenLine(s);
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
 * neutral row and is not counted. `rep` gives the network-caused episodes of the list and, per path,
 * the end of the newest one of the whole session (review 0510 f1): a run that starts at or before
 * it is that episode, also when the list of 100 does not hold it. Without fresh data the path state
 * is not the state now, so no run is listed as open.
 */
function openRuns(rep: ReportResponse, episodes: readonly ReportEpisode[]): { rows: HTMLElement[]; network: number } {
  const s = state.status;
  if (!s || isStale()) return { rows: [], network: 0 };
  let network = 0;
  const rows = Object.values(s.ifaces).flatMap((i) => {
    const run = i.open_run as IfaceStatus["open_run"] | undefined; // an older monitor sends none
    if (!run || !isListed(run.origin)) return [];
    const key = OPEN_RUN_KEY[run.origin];
    const since = new Date(run.since).getTime();
    if (episodes.some((e) => e.iface === i.name && new Date(e.end).getTime() >= since)) return [];
    const lastEnd = rep.ifaces.find((r) => r.iface === i.name)?.network_last_end; // an older server sends none
    if (lastEnd && new Date(lastEnd).getTime() >= since) return [];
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
  // The server applies the one rule "counts as network-caused" (task 0401) and counts the whole
  // session, also the episodes that are not in the cut list of 100 (task 0510).
  const net = rep.episodes.filter((e) => e.network_caused);
  const open = openRuns(rep, net);
  const total = rep.network_episodes_total ?? net.length;
  byId("now-inc-count").textContent = String(total + open.network);
  const rows = [...open.rows, ...net.slice(0, 5).map((e) => episodeRow(e, false, true))];
  // Review 0510 f2: network incidents only before the cut list are not "none in this session".
  const empty = total > 0 ? t("now.no_incidents_cut", { listed: rep.episodes.length, n: total }) : t("now.no_incidents");
  list.replaceChildren(...(rows.length ? rows : [el("li", { class: "empty small", text: empty })]));
  obs.hidden = rep.observer_incidents === 0;
  obs.textContent = tPlural("now.obs_one", "now.obs_other", rep.observer_incidents);
}

export function renderNow(): void {
  renderHero();
  renderNowMeasure();
  renderMarkBox();
  renderNowIncidents();
}
