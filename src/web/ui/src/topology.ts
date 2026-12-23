// Network path on the Now view: this device, the paths, router, provider and internet, each
// coloured by its state. Two pictures of the same tones: the simple strip of the first screen
// (role words, no numbers) and, in Details, the strip with names, RTT and signal.

import type { IfaceStatus } from "./api/IfaceStatus.js";
import type { ProbeResult } from "./api/ProbeResult.js";
import type { RouterSample } from "./api/RouterSample.js";
import type { Sample } from "./api/Sample.js";
import { byId, el, patch } from "./dom.js";
import type { StatusResponse } from "./api/StatusResponse.js";
import type { Verdict } from "./api/Verdict.js";
import { type Tone, band, fmtDur, gatewayText, ms, stateLabel } from "./format.js";
import { t } from "./i18n.js";
import { isStale, state } from "./state.js";

function routerRateText(r: RouterSample | null | undefined): string {
  if (!r) return "";
  if (typeof r.wan_rx_mbps === "number" || typeof r.wan_tx_mbps === "number") {
    return (r.wan_rx_mbps ?? 0).toFixed(1) + "↓ / " + (r.wan_tx_mbps ?? 0).toFixed(1) + "↑ Mbit/s";
  }
  if (typeof r.wan_rx_pps === "number" || typeof r.wan_tx_pps === "number") {
    return Math.round(r.wan_rx_pps ?? 0) + "↓ / " + Math.round(r.wan_tx_pps ?? 0) + "↑ pps";
  }
  if (r.link_down_mbps) return "WAN " + Math.round(r.link_down_mbps) + " Mbit/s";
  return "";
}

function linkTone(st: IfaceStatus["state"] | undefined, gw: ProbeResult | undefined): Tone {
  if (!st || st === "unknown") return "neutral";
  if (st === "link_down" || st === "no_ip" || st === "lan_down") return "bad";
  if (st === "degraded") return "warn";
  if (gw && !gw.ok) return "warn";
  return "ok";
}

interface Hop {
  ok: boolean;
  failed: boolean;
  rtt_ms: number | undefined;
}

interface HopStatus {
  cls: Tone;
  rtt: number | null;
}

/** The answers of a path say something about the hops. Not when it has no link, and not when nobody
 * read the link (`null`) and the internet did not answer: that tick is `unknown`, no outage. */
function hasLink(l: Sample): boolean {
  return l.link ? l.link.carrier : l.state !== "unknown";
}

/** Best state of one hop over all interfaces that have a link. */
function aggHopStatus(ifaces: readonly IfaceStatus[], pick: (l: Sample) => Hop | null): HopStatus {
  let anyOk = false, anyFail = false, bestRtt: number | null = null;
  for (const i of ifaces) {
    const l = i.last;
    if (!l || !hasLink(l)) continue;
    const h = pick(l);
    if (!h) continue;
    if (h.ok) {
      anyOk = true;
      if (typeof h.rtt_ms === "number" && (bestRtt === null || h.rtt_ms < bestRtt)) bestRtt = h.rtt_ms;
    } else if (h.failed) {
      anyFail = true;
    }
  }
  const cls: Tone = anyOk ? (anyFail ? "warn" : "ok") : anyFail ? "bad" : "neutral";
  return { cls, rtt: bestRtt };
}

function hopBox(tone: Tone, name: string, sub: string | null, extra?: HTMLElement): HTMLElement {
  return el("div", { class: "hop-box " + tone, role: "listitem" },
    el("span", { class: "hop-name" }, el("span", { class: "dot " + tone }), name),
    sub ? el("span", { class: "hop-sub", text: sub }) : null,
    extra ?? null);
}

function edge(tone: Tone): HTMLElement {
  return el("span", { class: "edge " + tone, "aria-hidden": "true" });
}

/** Headlines that name one hop: a partial failure elsewhere is not a second warning (task 0270). */
const NAMES_HOP: ReadonlySet<Verdict> = new Set<Verdict>([
  "wifi_problem", "wired_problem", "router_problem", "line_problem", "internet_problem", "upstream_problem",
  "router_or_beyond",
]);

const TONE_ORDER: readonly Tone[] = ["neutral", "ok", "info", "warn", "bad"];
const worse = (a: Tone, b: Tone): Tone => (TONE_ORDER.indexOf(b) > TONE_ORDER.indexOf(a) ? b : a);

interface PathTone {
  name: string;
  il: IfaceStatus | undefined;
  tone: Tone;
}

interface Tones {
  host: Tone;
  paths: PathTone[];
  router: Tone;
  isp: HopStatus;
  net: HopStatus;
  dns: HopStatus;
}

/** The tone of one path; the path that the headline names also shows a fault beyond the router. */
function pathTone(il: IfaceStatus | undefined, verdict: Verdict | null): Tone {
  const st = il?.state ?? il?.last?.state;
  const tone = linkTone(st, il?.last?.gw);
  const named = (verdict === "wifi_problem" && il?.role === "wifi") || (verdict === "wired_problem" && il?.role === "ethernet");
  return named && st ? worse(tone, stateLabel(st)[1]) : tone;
}

function tonesOf(s: StatusResponse): Tones {
  const names = Object.keys(s.ifaces);
  const ifObjs = names.flatMap((n) => s.ifaces[n] ?? []);
  const paths = names.map((name) => ({ name, il: s.ifaces[name], tone: pathTone(s.ifaces[name], s.verdict) }));
  const isp = aggHopStatus(ifObjs, (l) => (l.isp ? { ok: l.isp.ok, failed: !l.isp.ok, rtt_ms: l.isp.rtt_ms } : null));
  const net = aggHopStatus(ifObjs, (l) => (l.net.of ? { ok: l.net.ok > 0, failed: l.net.ok === 0, rtt_ms: l.net.rtt_ms } : null));
  const dns = aggHopStatus(ifObjs, (l) => (l.dns ? { ok: l.dns.ok, failed: !l.dns.ok, rtt_ms: l.dns.rtt_ms } : null));
  const psOn = Object.values(s.host?.wifi_power_save ?? {}).some(Boolean);
  const host: Tone = s.host?.throttled ? "bad" : psOn ? "warn" : "ok";
  const wan = s.router?.wan_status;
  const rtrBad = s.verdict === "router_problem" || Boolean(wan && wan.toLowerCase() !== "connected");
  const worst = paths.reduce<Tone>((w, p) => worse(w, p.tone), "ok");
  // When no path proves that the router answered, the router is a suspect, never "ok" (ADR 0027).
  const suspect = s.verdict === "router_or_beyond" || (worst === "bad" && names.length === 1);
  const router: Tone = rtrBad ? "bad" : suspect ? "warn" : "ok";
  return { host, paths, router, isp, net, dns };
}

/** Stale or unknown data blames nothing. In the stall view only this device is marked: the layer
 * is not confirmed (task 0364). */
function confirmed(s: StatusResponse, x: Tones): Tones {
  const blind = isStale() || !s.verdict || s.verdict === "unknown";
  if (!s.host_stalled && !blind) return x;
  const grey = (h: HopStatus): HopStatus => ({ cls: "neutral", rtt: h.rtt });
  return {
    host: s.host_stalled && !isStale() ? "bad" : "neutral",
    paths: x.paths.map((p) => ({ ...p, tone: "neutral" })),
    router: "neutral", isp: grey(x.isp), net: grey(x.net), dns: grey(x.dns),
  };
}

/** The shared hops that a headline names; a partial failure there stays a warning. */
const NAMED_SHARED: Partial<Record<Verdict, readonly ("isp" | "net")[]>> = {
  line_problem: ["isp"], internet_problem: ["net"], upstream_problem: ["isp", "net"],
  router_or_beyond: ["isp", "net"],
};

function chip(tone: Tone, text: string): HTMLElement {
  return el("span", { class: "chip-hop " + tone, role: "listitem", text });
}

/** The strip of the first screen: role words and tones only. */
function renderStrip(s: StatusResponse, x: Tones): void {
  const box = byId("strip");
  if (!x.paths.length) {
    box.replaceChildren(el("span", { class: "empty small", text: t("now.waiting_samples") }));
    return;
  }
  const named = s.verdict !== null && NAMES_HOP.has(s.verdict);
  // Under a headline that names another hop, a hop that one path still reaches is not warned.
  const own = (s.verdict && NAMED_SHARED[s.verdict]) || [];
  const shared = (hop: "isp" | "net"): Tone => (named && !own.includes(hop) && x[hop].cls === "warn" ? "ok" : x[hop].cls);
  const net = shared("net");
  const netTone: Tone = !named && net === "ok" && x.dns.cls === "bad" ? "warn" : net;
  const role = (p: PathTone): string =>
    p.il?.role === "wifi" ? t("strip.wifi") : p.il?.role === "ethernet" ? t("strip.cable") : t("strip.other");
  const arrow = (): HTMLElement => el("span", { class: "arrow", "aria-hidden": "true", text: "→" });
  patch(box,
    chip(x.host, t("now.this_device")), arrow(),
    el("span", { class: "strip-paths" }, ...x.paths.map((p) => chip(p.tone, role(p)))), arrow(),
    chip(x.router, t("now.router")), arrow(),
    chip(shared("isp"), t("now.provider")), arrow(),
    chip(netTone, t("now.internet")),
  );
}

/** The simple strip and, in Details, this device → one tag per interface → router → provider →
 * internet with the numbers. */
export function renderTopology(): void {
  const s = state.status;
  if (!s) return;
  const x = confirmed(s, tonesOf(s));
  renderStrip(s, x);
  renderDetailStrip(s, x);
}

/** One tag of an interface in Details: name, router RTT or fault, DNS fault, band and signal. */
function linkTag({ name, il, tone }: PathTone): HTMLElement {
  const last: Partial<Sample> = il?.last ?? {};
  const st = il?.state ?? last.state;
  let txt = name;
  if (st === "link_down") txt += " · " + t("pstate.link_down");
  else if (st === "no_ip") txt += " · " + t("pstate.no_ip");
  else if (last.gw && !last.gw.ok) txt += " · " + t("now.router_timeout");
  else if (last.gw?.ok) txt += " · " + ms(last.gw.rtt_ms);
  if (last.dns && !last.dns.ok) txt += " · " + t("now.dns_fail_short");
  const w = il?.wifi;
  if (w?.connected) {
    const sig = w.signal_avg_dbm ?? w.signal_dbm;
    txt += " · " + [w.freq_mhz ? band(w.freq_mhz) : "", sig !== undefined ? sig + " dBm" : ""].filter(Boolean).join(" ");
  }
  return el("span", { class: "link-tag " + tone }, el("span", { class: "dot " + tone }), txt);
}

function renderDetailStrip(s: StatusResponse, x: Tones): void {
  const box = byId("topo");
  const names = Object.keys(s.ifaces);
  const rtr = s.router;
  const lan = s.lan;
  const meta: string[] = [];
  if (rtr) {
    for (const part of [rtr.model, rtr.wan_status, rtr.uptime_s !== undefined ? t("now.uptime", { d: fmtDur(rtr.uptime_s) }) : null, routerRateText(rtr)]) {
      if (part) meta.push(part);
    }
  }
  if (lan) meta.push(t("now.lan_devices", { n: lan.arp_alive, seen: lan.unique_seen }));
  byId("topo-router-meta").textContent = meta.join(" · ");
  if (!names.length) {
    box.replaceChildren(el("div", { class: "empty", text: t("now.waiting_samples") }));
    return;
  }
  const ifObjs = names.flatMap((n) => s.ifaces[n] ?? []);

  const h = s.host;
  const hostSub = h
    ? [h.cpu_pct !== undefined ? "CPU " + Math.round(h.cpu_pct) + "%" : null, h.temp_c !== undefined ? Math.round(h.temp_c) + "°C" : null]
        .filter(Boolean).join(" · ")
    : null;
  const { isp, net, dns } = x;
  const worst = x.paths.reduce<Tone>((w, p) => worse(w, p.tone), "neutral");
  const gwIp = gatewayText(ifObjs.find((il) => il.last?.link?.gateway)?.last?.link?.gateway);
  const netTone: Tone = net.cls === "ok" && dns.cls === "bad" ? "warn" : net.cls;
  const netSub = [net.rtt !== null ? ms(net.rtt) : null, dns.cls === "bad" ? t("now.dns_fail_short") : null].filter(Boolean).join(" · ");

  patch(box,
    el("div", { class: "hop" }, hopBox(x.host, s.session?.host || t("now.this_device"), hostSub || null), edge(worst)),
    el("div", { class: "hop" }, el("div", { class: "hop-links", role: "listitem" }, ...x.paths.map(linkTag)), edge(worst)),
    el("div", { class: "hop" }, hopBox(x.router, t("now.router"), gwIp), edge(isp.cls)),
    el("div", { class: "hop" }, hopBox(isp.cls, t("now.provider"), s.isp_hop ? (isp.rtt !== null ? ms(isp.rtt) : s.isp_hop) : t("now.discovering")), edge(netTone)),
    el("div", { class: "hop" }, hopBox(netTone, t("now.internet"), netSub || null)),
  );
}
