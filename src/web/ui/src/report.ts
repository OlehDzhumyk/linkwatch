// Session report (Sessions view): verdict sentence, KPIs, hourly profile, incidents, findings,
// and the per-point table of the Map view. Also the shared incident row and verdict sentence.

import type { Attribution } from "./api/Attribution.js";
import type { CanaryState } from "./api/CanaryState.js";
import type { Confidence } from "./api/Confidence.js";
import type { NetworkCause } from "./api/NetworkCause.js";
import type { ReportEpisode } from "./api/ReportEpisode.js";
import type { ReportIface } from "./api/ReportIface.js";
import type { ReportResponse } from "./api/ReportResponse.js";
import type { TrustLevel } from "./api/TrustLevel.js";
import { fetchReport } from "./client.js";
import { byId, el } from "./dom.js";
import { type Tone, fmtDur, fmtTime, fmtTimeShort, headlineLabel, ms, secsSince, stateLabel, verdictLabel } from "./format.js";
import { type MsgKey, getLang, t, tDyn, tMsg } from "./i18n.js";
import { renderReportMarks } from "./mark.js";
import { availTone, dropsTone, pointLabel, progressText, statusChip } from "./points.js";
import { LIVE, bus, state } from "./state.js";
import { incidentsTone, printedDbm, sigTone } from "./status.js";
import { type TipKey, tip } from "./tips.js";
import { emptyState, errorState } from "./ui.js";

const HOURS = Array.from({ length: 24 }, (_, h) => h);

/**
 * Translated verdict sentence of a report (server code + args), English text as fallback. The
 * one-path health names the inconclusive incidents when the server sends their number.
 */
export function verdictSentence(rep: ReportResponse): string {
  const args: Record<string, string> = { ...rep.verdict_args };
  const inc = args["inconclusive"];
  args["inconclusive_clause"] = inc === undefined ? "" : t("report.single_inconclusive", { n: inc });
  // A clean single path advises by its role (task 0294): no cable advice when it is Ethernet.
  // An older server sends no `advice` arg: the cable advice, as before.
  if (rep.verdict_code === "single_clean" || rep.verdict_code === "single_load") {
    args["advice_clause"] = t(args["advice"] === "second_path" ? "report.single_advice_second" : "report.single_advice_cable");
  }
  // The stall sentence names the layer (task 0364): the label, not the server value.
  if (args["layer"] !== undefined) args["layer"] = verdictLabel(args["layer"])[0];
  return tDyn("vc." + rep.verdict_code, rep.verdict_summary, args);
}

/** The paths that have a measured tick: a configured path with no link has none, and its 0 % is
 * not a measurement (task 0261, as the support pack and the session list). */
function measured(ifaces: readonly ReportIface[]): ReportIface[] {
  return ifaces.filter((i) => i.ticks > 0);
}

/** "measured N% of the time" for a path that did not measure at least a minute (task 0470); the
 * server decides when (`coverage_note_pct`), the page only formats it. */
function coverageSub(i: ReportIface | null): string | null {
  const pct = i?.coverage_note_pct;
  return pct === null || pct === undefined ? null : t("cov.of_time", { pct });
}

/** The parts of the time of a path, for the hint of the availability tile: what was measured and
 * why the rest was not, then what availability counts. */
function coverageHint(i: ReportIface): string {
  const c = i.coverage;
  const parts: [MsgKey, number][] = [["cov.measured", c.measured_s], ["cov.no_link", c.no_link_s], ["cov.no_result", c.no_result_s],
    ["cov.observer", c.observer_s], ["cov.no_data", c.no_data_s]];
  return i.iface + ": " + parts.map(([k, v]) => t(k) + " " + fmtDur(v)).join(" · ") + ". " + t("cov.tip");
}

/** The path that sets the headline numbers: the measured one with the lowest availability. On a
 * tie it is the first Wi-Fi path, as in `availability::lowest_path` of the server. */
function worstIface(ifaces: readonly ReportIface[]): ReportIface | null {
  return measured(ifaces)
    .sort((a, b) => a.availability_pct - b.availability_pct || Number(b.role === "wifi") - Number(a.role === "wifi"))[0] ?? null;
}

function kpi(label: string, tkey: TipKey | null, value: string, unit: string, sub: string | null, tone: string, onclick?: () => void): HTMLElement {
  const children = [
    el("span", { class: "lbl" }, label, tkey ? tip(tkey) : null),
    el("span", { class: "val " + tone }, value, unit ? el("span", { class: "unit", text: unit }) : null),
    sub ? el("span", { class: "sub", text: sub }) : null,
  ];
  if (!onclick) return el("div", { class: "kpi" }, ...children);
  // A button may not contain the ⓘ button, so the whole tile is covered by a separate
  // transparent button and the tip sits above it.
  return el("div", { class: "kpi kpi-link" },
    el("button", { type: "button", class: "kpi-hit", "aria-label": label + ": " + value + (unit ? " " + unit : ""), onclick }),
    ...children);
}

const TRUST_KEY = {
  clean: "report.trust.clean",
  caution: "report.trust.caution",
  polluted: "report.trust.polluted",
} as const satisfies Record<TrustLevel, MsgKey>;

const ATTR_KEY = {
  network: "report.attr.network",
  network_despite_host: "report.attr.network_despite_host",
  host_and_network: "report.attr.host_and_network",
  observer_likely: "report.attr.observer_likely",
  observer_confirmed: "report.attr.observer_confirmed",
  inconclusive: "report.attr.inconclusive",
} as const satisfies Record<Attribution, MsgKey>;

const CONF_KEY = {
  low: "report.conf.low",
  medium: "report.conf.medium",
  high: "report.conf.high",
} as const satisfies Record<Confidence, MsgKey>;

const NCAUSE_KEY = {
  router_reboot: "report.ncause.router_reboot",
  router_wan_down: "report.ncause.router_wan_down",
  router_log: "report.ncause.router_log",
  ap_disconnect: "report.ncause.ap_disconnect",
  channel_switch: "report.ncause.channel_switch",
  carrier_loss: "report.ncause.carrier_loss",
  roam: "report.ncause.roam",
  dhcp: "report.ncause.dhcp",
  weak_signal: "report.ncause.weak_signal",
  busy_channel: "report.ncause.busy_channel",
  dns_router: "report.ncause.dns_router",
  dns_provider: "report.ncause.dns_provider",
  dns_all: "report.ncause.dns_all",
} as const satisfies Record<NetworkCause, MsgKey>;

const scrollTo = (id: string) => (): void => byId(id).scrollIntoView({ behavior: "smooth", block: "start" });

/** Seconds the shown session has run (live) or lasted; the report span when the list lacks it. */
function sessionSpanS(rep: ReportResponse): number {
  if (state.selectedSession === LIVE) return state.status?.started ? secsSince(state.status.started) : 0;
  return state.sessions.find((s) => s.id === state.selectedSession)?.duration_s ?? rep.hours * 3600;
}

/** Seconds after which a session without samples has no records, not only a young report. */
const FIRST_REPORT_S = 60;

function renderKpis(rep: ReportResponse): void {
  const box = byId("report-kpis");
  if (!rep.ifaces.length) {
    // The empty text follows the cause (task 0269): a young session, or a session without records.
    const young = sessionSpanS(rep) < FIRST_REPORT_S;
    box.replaceChildren(young
      ? emptyState(t("report.no_data"), t("report.no_data_hint"))
      : emptyState(t("report.no_records"), t("report.no_records_hint")));
    return;
  }
  const net = worstIface(rep.ifaces);
  const wifi = rep.ifaces.find((i) => i.role === "wifi") ?? null;
  const micro = rep.ifaces.reduce((a, i) => a + i.micro_drops, 0);
  const netSub = [
    net?.peak_net_rtt_p95 !== null && net?.peak_net_rtt_p95 !== undefined ? t("report.p95", { v: ms(net.peak_net_rtt_p95) }) : null,
    net?.loaded_net_rtt_med !== null && net?.loaded_net_rtt_med !== undefined ? t("report.loaded_rtt", { v: ms(net.loaded_net_rtt_med) }) : null,
  ].filter(Boolean).join(" · ") || null;
  const cards = [
    kpi(t("report.avail"), "availability", net ? net.availability_pct.toFixed(2) : "–", net ? "%" : "",
      [net && measured(rep.ifaces).length > 1 ? t("report.worst_path", { iface: net.iface }) : null, coverageSub(net)].filter(Boolean).join(" · ") || null,
      availTone(net?.availability_pct) ?? "", scrollTo("h-timeline")),
    kpi(t("report.net_inc"), "micro_drops", String(rep.network_incidents), "",
      micro ? t("report.micro_n", { n: micro }) : null, incidentsTone(rep.network_incidents, micro) ?? "", scrollTo("h-incidents")),
    kpi(t("report.gw_med"), "router_rtt", net?.gw_rtt_med !== null && net?.gw_rtt_med !== undefined ? ms(net.gw_rtt_med) : "–", "", null, ""),
    kpi(t("report.net_med"), "net_rtt", net?.net_rtt_med !== null && net?.net_rtt_med !== undefined ? ms(net.net_rtt_med) : "–", "",
      netSub, ""),
  ];
  if (wifi && wifi.signal_med !== null) {
    cards.push(kpi(t("report.wifi_med"), "signal", printedDbm(wifi.signal_med), "dBm",
      wifi.busy_med !== null ? t("report.busy_n", { n: Math.round(wifi.busy_med) }) : null, sigTone(wifi.signal_med) === "bad" ? "bad" : ""));
  }
  if (rep.load_incidents) {
    cards.push(kpi(t("report.load_inc"), null, String(rep.load_incidents), "", t("report.load_excluded"), ""));
  }
  if (rep.inconclusive_incidents) {
    cards.push(kpi(t("report.inc_inc"), null, String(rep.inconclusive_incidents), "", t("report.inc_excluded"), "warn"));
  }
  if (rep.observer_incidents) {
    cards.push(kpi(t("report.obs_inc"), null, String(rep.observer_incidents), "", t("report.obs_excluded"), ""));
  }
  const trust = rep.observer_trust;
  if (trust) {
    const first = trust.reasons[0];
    const more = trust.reasons.length > 1 ? " (+" + String(trust.reasons.length - 1) + ")" : "";
    const sub = first ? tMsg(first) + more : t("report.trust_clean_sub");
    const tone = trust.level === "polluted" ? "bad" : trust.level === "caution" ? "warn" : "ok";
    cards.push(kpi(t("report.trust"), null, t(TRUST_KEY[trust.level]), "", sub, tone));
  }
  if (rep.router && rep.router.wan_rx_mbps_med !== null) {
    cards.push(kpi(t("report.wan_med"), "wan_traffic", rep.router.wan_rx_mbps_med.toFixed(1), "Mbit/s",
      rep.router.wan_rx_mbps_p95 !== null ? t("report.p95", { v: rep.router.wan_rx_mbps_p95.toFixed(1) }) : null, ""));
  }
  if (net && coverageSub(net) && cards[0]) cards[0].title = coverageHint(net);
  box.replaceChildren(...cards);
}

const CANARY_TONE = { healthy: "ok", not_healthy: "warn", unknown: "" } as const satisfies Record<CanaryState, string>;

/**
 * The canary health mark of the session (task 0435): the measuring host, trusted or not. A mark
 * that is not healthy says why and says that linkwatch does not blame the network; it never
 * gives a network answer of its own.
 */
export function canaryText(rep: ReportResponse): string {
  const c = rep.canary;
  if (c.state === "healthy") return t("report.canary.healthy");
  if (c.state === "unknown") return t("report.canary.unknown");
  const code = c.reason ?? "";
  return t("report.canary.not_healthy", { reason: tDyn("report.canary.reason." + code, code) });
}

function renderCanary(rep: ReportResponse): void {
  const box = byId("report-canary");
  box.textContent = canaryText(rep);
  box.className = ("verdict-explain canary-mark " + CANARY_TONE[rep.canary.state]).trim();
  box.hidden = false;
}

/** Session-wide limits (masking): what this session cannot prove, listed once. */
function renderBlinds(rep: ReportResponse): void {
  const box = byId("report-blinds");
  const blinds = rep.session_blinds;
  box.hidden = blinds.length === 0;
  if (!blinds.length) {
    box.replaceChildren();
    return;
  }
  box.replaceChildren(
    el("p", { class: "blind-title", text: t("report.blinds") }),
    el("ul", null, ...blinds.map((b) => el("li", { text: tMsg(b.msg) }))),
  );
}

function renderHourly(rep: ReportResponse): void {
  const box = byId("hourly-bars");
  const wrap = byId("hourly-wrap");
  const byHour = new Map<number, { ticks: number; bad: number; ep: number; micro: number }>();
  for (const iface of rep.ifaces) {
    for (const h of iface.hours) {
      if (!h.ticks) continue;
      const cur = byHour.get(h.hour) ?? { ticks: 0, bad: 0, ep: 0, micro: 0 };
      cur.ticks += h.ticks;
      cur.bad += Math.round((h.loss_pct / 100) * h.ticks);
      cur.ep += h.episodes;
      cur.micro += h.micro_drops;
      byHour.set(h.hour, cur);
    }
  }
  if (!byHour.size) {
    wrap.hidden = true;
    box.replaceChildren();
    return;
  }
  wrap.hidden = false;
  const hh = (hr: number): string => String(hr).padStart(2, "0");
  const cells = HOURS.map((hr) => {
    const d = byHour.get(hr);
    if (!d || !d.ticks) {
      return el("div", { class: "hr-cell empty", title: hh(hr) + ":00 · " + t("report.no_data_short") },
        el("span", { class: "hr-bar lv-0" }),
        el("span", { class: "hr-lbl", text: hr % 3 === 0 ? hh(hr) : "" }));
    }
    const lossPct = (d.bad / d.ticks) * 100;
    const tone = d.ep > 0 || lossPct >= 1 ? "bad" : lossPct > 0 || d.micro > 0 ? "warn" : "ok";
    const lv = lossPct >= 5 || d.ep >= 3 ? "lv-5"
      : lossPct >= 1 || d.ep >= 1 ? "lv-4"
        : lossPct >= 0.2 || d.micro >= 2 ? "lv-3"
          : lossPct > 0 || d.micro > 0 ? "lv-2"
            : "lv-1";
    const tipTxt = hh(hr) + ":00 · " + t("report.hour_tip", { loss: lossPct.toFixed(2), ep: d.ep, micro: d.micro });
    return el("div", { class: "hr-cell", title: tipTxt },
      el("span", { class: "hr-bar " + tone + " " + lv }),
      el("span", { class: "hr-lbl", text: hr % 3 === 0 ? hh(hr) : "" }));
  });
  box.replaceChildren(...cells);
}

/** One incident: time, path, duration, cause; a click marks it on the timeline. */
export function episodeRow(ep: ReportEpisode, withContext = true, live = false): HTMLElement {
  const isObs = ep.origin === "observer";
  const [cLbl, cTone]: readonly [string, Tone] = isObs
    ? [t("report.observer"), "neutral"]
    : ep.load_provoked
      ? [t("report.load_badge"), "warn"]
      : verdictLabel(ep.cause); // always set; `unknown` shows the label of that verdict
  const fin = ep.finding as ReportEpisode["finding"] | undefined; // old saved reports have none
  const attr = fin?.attribution;
  const attrBadge = fin && attr && attr !== "network"
    ? el("span", {
      class: "badge badge-attr",
      text: attr === "host_and_network"
        ? t(ATTR_KEY[attr]) + " · " + t("report.attr.split", { host: fmtDur(fin.host_s), net: fmtDur(fin.network_s) })
        : t(ATTR_KEY[attr]),
      title: t(CONF_KEY[fin.confidence]),
    })
    : null;
  // The first bad state, when the failure moved (not for old reports without the field).
  const onset = ep.onset_state as ReportEpisode["onset_state"] | undefined;
  const onsetBadge = onset && onset !== ep.state && onset !== "unknown"
    ? el("span", { class: "badge", text: t("report.onset", { state: stateLabel(onset)[0] }) })
    : null;
  // Cut at the start of the kept data (ADR 0013 D4 rule 1): the real start is earlier.
  const cut = fin?.blinded?.some((b) => b.msg.code === "b_data_kept_from") ?? false;
  const ctx = withContext ? ep.context.slice(0, 4).map((c) => el("span", { class: "inc-ctx", text: tMsg(c) })) : [];
  if (withContext && fin) {
    const cause = fin.network_causes?.[0];
    if (cause) ctx.push(el("span", { class: "inc-ctx inc-cause", text: t(NCAUSE_KEY[cause]) }));
    for (const b of fin.blinded?.slice(0, 1) ?? []) ctx.push(el("span", { class: "inc-ctx inc-blind", text: tMsg(b.msg) }));
    for (const e of fin.evidence.slice(0, 3)) ctx.push(el("span", { class: "inc-ctx inc-evid", text: tMsg(e.msg) }));
    if (fin.flip) ctx.push(el("span", { class: "inc-ctx inc-flip", text: tMsg(fin.flip) }));
  }
  // A layer that one path named alone: the router itself is not excluded (ADR 0010; the server
  // decides it, `Episode::is_one_path_layer`). An older server sends no field.
  if (withContext && ep.one_path_layer === true) ctx.push(el("span", { class: "inc-ctx inc-caveat", text: t("hero.one_path") }));
  return el("li", null, el("button", {
    type: "button",
    class: "inc-item " + cTone,
    onclick: () => bus.dispatchEvent(new CustomEvent<string>(live ? "focus-live-time" : "focus-time", { detail: ep.start })),
  },
  el("div", { class: "inc-top" },
    el("span", { class: "inc-meta" },
      el("span", { class: "mono small", text: cut ? t("report.before", { t: fmtTime(ep.start) }) : fmtTime(ep.start) }),
      el("span", { class: "mono small inc-iface", text: ep.iface }),
      ep.band ? el("span", { class: "badge", text: ep.band }) : null,
      ep.speedtest_active ? el("span", { class: "badge badge-warn", text: t("report.load_tag") }) : null,
      attrBadge,
      onsetBadge,
      el("strong", { class: "small", text: (cut ? "≥ " : "") + fmtDur(ep.duration_s) })),
    el("span", { class: "pill small " + cTone, text: cLbl })),
  ctx.length ? el("div", { class: "inc-ctxs" }, ...ctx) : null));
}

/** ADR 0013 D4 rule 3: the first line of the list names the start of the kept data. */
function keptFromLine(rep: ReportResponse): HTMLElement | null {
  return rep.kept_from ? el("li", { class: "empty small inc-kept", text: t("report.kept_from", { from: fmtTime(rep.kept_from) }) }) : null;
}

/** The badge and the empty text of the incident list (tasks 0507, 0510). A cut list says "100 of
 * 124"; `shown` is the count in the brush range. Only a brush range empties a cut list, and older
 * episodes are not in it: it never says "none in this session" (review 0507 f1). */
function incidentTexts(rep: ReportResponse, shown: number | null): { badge: string; empty: string } {
  const listed = rep.episodes.length;
  const total = rep.episodes_total ?? listed;
  if (total <= listed) return { badge: shown === null ? String(listed) : `${shown} / ${listed}`, empty: t("report.inc_empty") };
  const badge = shown === null ? t("report.inc_count_cut", { listed, total }) : t("report.inc_count_brush_cut", { shown, listed, total });
  return { badge, empty: t("report.inc_empty_cut", { listed, total }) };
}

function renderIncidents(rep: ReportResponse): void {
  const list = byId("incidents");
  const br = state.brushRange;
  const shown = br
    ? rep.episodes.filter((e) => {
        const s = new Date(e.start).getTime();
        const end = s + e.duration_s * 1000;
        return isFinite(s) && s <= br[1] && end >= br[0];
      })
    : rep.episodes;
  const texts = incidentTexts(rep, br ? shown.length : null);
  byId("inc-count").textContent = texts.badge;
  const kept = keptFromLine(rep);
  const first = kept ? [kept] : [];
  if (!shown.length) {
    list.replaceChildren(...first, el("li", { class: "empty small", text: texts.empty }));
    return;
  }
  list.replaceChildren(...first, ...shown.slice(0, 60).map((e) => episodeRow(e)));
}

/** Updates the incidents list for the active brush zoom range. */
export function renderIncidentsForCurrentReport(): void {
  if (state.report) renderIncidents(state.report);
}

function renderFindings(rep: ReportResponse): void {
  const box = byId("report-findings");
  // Observer notes are already part of the findings (the analyzer adds them there).
  const lines = [
    ...rep.findings.map((f) => (f.code.startsWith("o_") ? t("report.obs_finding", { o: tMsg(f) }) : tMsg(f))),
    ...rep.patterns.map((p) => t("report.pattern", { p: tMsg(p) })),
  ];
  byId("findings-disc").hidden = lines.length === 0;
  box.replaceChildren(...lines.map((x) => el("li", { text: x })));
}

function sessionTitle(): { title: string; sub: string } {
  if (state.selectedSession === LIVE) {
    const m = state.status?.session;
    return {
      title: t("report.title_live"),
      sub: [m?.point ? pointLabel(m.point) : null, m?.label, state.status?.started ? t("hero.since", { t: fmtTimeShort(state.status.started) }) : null]
        .filter(Boolean).join(" · "),
    };
  }
  const e = state.sessions.find((s) => s.id === state.selectedSession);
  if (!e) return { title: state.selectedSession, sub: "" };
  return {
    title: e.label || (e.point ? pointLabel(e.point) : e.id),
    sub: [e.label && e.point ? pointLabel(e.point) : null, fmtTime(e.started), e.duration_s !== null ? fmtDur(e.duration_s) : null, e.note]
      .filter(Boolean).join(" · "),
  };
}

export function renderReport(): void {
  const rep = state.report;
  const sessQ = state.selectedSession === LIVE ? "" : "&session=" + encodeURIComponent(state.selectedSession);
  const startedS = state.status?.started ? secsSince(state.status.started) : 0;
  const maxTicks = rep ? rep.ifaces.reduce((m, i) => Math.max(m, i.ticks), 0) : 0;
  const tooShort = state.selectedSession === LIVE && startedS < 60 && maxTicks < 60;
  const mdLink = byId("report-export-md", HTMLAnchorElement);
  const jsonLink = byId("report-export-json", HTMLAnchorElement);
  mdLink.href = "/api/report/export?format=md&lang=" + (getLang() === "uk" ? "uk" : "en") + sessQ;
  jsonLink.href = "/api/report/export?format=json" + sessQ;
  for (const link of [mdLink, jsonLink]) {
    if (tooShort) link.setAttribute("aria-disabled", "true");
    else link.removeAttribute("aria-disabled");
  }
  byId("report-export-note").hidden = !tooShort;

  const { title, sub } = sessionTitle();
  byId("h-report").textContent = title;
  byId("rep-sub").textContent = sub;

  const vEl = byId("rep-verdict");
  renderReportMarks(rep);
  if (!rep) {
    vEl.hidden = true;
    byId("report-canary").hidden = true;
    byId("report-kpis").replaceChildren(el("div", { class: "empty", text: t("report.analyzing") }));
    byId("hourly-wrap").hidden = true;
    byId("inc-count").textContent = "0";
    byId("incidents").replaceChildren(el("li", { class: "empty small", text: t("report.analyzing") }));
    byId("findings-disc").hidden = true;
    return;
  }
  vEl.hidden = false;
  vEl.textContent = verdictSentence(rep);
  vEl.className = "verdict-explain " + headlineLabel(rep.verdict, rep.verdict_code)[1];
  renderCanary(rep);
  renderKpis(rep);
  renderBlinds(rep);
  renderHourly(rep);
  renderIncidents(rep);
  renderFindings(rep);
}

/** The report request failed: say so and offer a retry, instead of "Analysing…" forever. */
function reportFailed(): void {
  byId("report-kpis").replaceChildren(errorState(t("err.report"), () => void loadReport()));
  byId("incidents").replaceChildren(el("li", { class: "empty small", text: t("err.report") }));
}

export async function loadReport(): Promise<void> {
  const r = await fetchReport(state.selectedSession);
  if (!r) {
    if (!state.report) reportFailed();
    return;
  }
  state.report = r;
  if (state.selectedSession === LIVE) {
    state.liveReport = r;
    bus.dispatchEvent(new Event("live-report"));
  }
  renderReport();
}

/** Report of the running session for the Now view (also when Sessions shows another one). */
export async function loadLiveReport(): Promise<void> {
  if (state.selectedSession === LIVE) return loadReport();
  const r = await fetchReport(LIVE);
  if (!r) return;
  state.liveReport = r;
  bus.dispatchEvent(new Event("live-report"));
}

export function renderPointsCompare(): void {
  const panel = byId("points-compare-panel");
  const tbody = byId("points-compare", HTMLTableElement).tBodies.item(0);
  if (!tbody) return;
  const rows = (state.plan?.items ?? []).filter((i) => i.sessions > 0 || i.planned);
  panel.hidden = rows.length === 0;
  if (!rows.length) {
    tbody.replaceChildren();
    return;
  }
  const trs = rows.map((it) => {
    const aTone = availTone(it.availability_pct);
    const dTone = dropsTone(it.drops_per_h);
    return el("tr", {
      class: "cmp-row",
      tabindex: 0,
      onclick: () => bus.dispatchEvent(new CustomEvent<string>("focus-point", { detail: it.point })),
      onkeydown: (ev: Event) => {
        if (ev instanceof KeyboardEvent && ev.key === "Enter") bus.dispatchEvent(new CustomEvent<string>("focus-point", { detail: it.point }));
      },
    },
    el("td", null,
      el("div", { class: "cmp-name", text: pointLabel(it.point) }),
      it.note ? el("div", { class: "small muted", text: it.note }) : null),
    el("td", null, statusChip(it.status)),
    el("td", { class: "num", text: progressText(it) }),
    el("td", { class: "num " + (aTone === "bad" ? "err" : aTone === "ok" ? "ok" : ""), text: it.availability_pct !== null ? it.availability_pct.toFixed(2) + "%" : "–" }),
    el("td", { class: "num " + (dTone === "bad" ? "err" : ""), text: it.drops_per_h !== null ? it.drops_per_h.toFixed(1) : "–" }),
    el("td", { class: "num col-wide", text: String(it.sessions) }));
  });
  tbody.replaceChildren(...trs);
}
