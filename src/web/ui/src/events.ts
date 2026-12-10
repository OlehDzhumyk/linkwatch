// Event list and speed test table.

import type { AlertEntry } from "./api/AlertEntry.js";
import type { AlertWords } from "./api/AlertWords.js";
import type { DailyCanary } from "./api/DailyCanary.js";
import type { Envelope } from "./api/Envelope.js";
import { fetchEvents, fetchSpeed } from "./client.js";
import { byId, el } from "./dom.js";
import type { DhcpLeaseEvent } from "./api/DhcpLeaseEvent.js";
import type { EventKind } from "./api/EventKind.js";
import type { RetentionEvent } from "./api/RetentionEvent.js";
import type { RtnlChange } from "./api/RtnlChange.js";
import type { RtnlEvent } from "./api/RtnlEvent.js";
import { type EventCategory, type EventSeverity, type EventText, describe, fmtTime } from "./format.js";
import { type MsgKey, getLang, t, tDyn, tPlural } from "./i18n.js";
import { LIVE, bus, state } from "./state.js";

/** Most event lines shown. */
const MAX_SHOWN = 300;

// ---------- events ----------

function eventMatchesFilter(sev: EventSeverity, cat: EventCategory): boolean {
  const f = state.evFilter;
  if (f === "all") return true;
  if (f === "important") return sev !== "detail" || state.showAll;
  if (cat === f) return sev !== "detail" || state.showAll;
  return false;
}

/** Kernel messages that say a path lost something: the warn tone; the rest are details. */
const RTNL_WARN: readonly RtnlChange[] = ["link_down", "link_removed", "self_addr_removed", "default_route_removed", "gateway_failed", "gap"];

/** A kernel network message (task 0421): the change in words, the address family; never the MAC
 * hash. A change code of a newer server shows as its code. */
function rtnlText(ev: RtnlEvent): EventText {
  const words = ev.change === "gap" && ev.lost !== undefined
    ? t("ev.rtnl_lost", { n: ev.lost })
    : tDyn("ev.rtnl." + ev.change, ev.change);
  const what = words + (ev.family ? ", " + (ev.family === "ipv6" ? "IPv6" : "IPv4") : "");
  const text = ev.iface ? t("ev.rtnl_iface", { iface: ev.iface, what }) : t("ev.rtnl", { what });
  const listener = ev.change === "gap" || ev.change === "not_seen";
  return [text, RTNL_WARN.includes(ev.change) ? "warn" : "detail", listener ? "observer" : "outages"];
}

/** The DHCP lease of an interface (task 0425): seen, changed (which parts), or not seen (why).
 * Never an address of the lease. */
function leaseText(ev: DhcpLeaseEvent): EventText {
  if (ev.not_seen) {
    return [t("ev.lease_not_seen", { iface: ev.iface, why: tDyn("ev.lease_why." + ev.not_seen, ev.not_seen) }), "info", "observer"];
  }
  const changed = ev.changed ?? [];
  if (!changed.length) return [t("ev.lease_seen", { iface: ev.iface }), "detail", "detail"];
  const parts = changed.map((f) => tDyn("ev.lease_field." + f, f)).join(", ");
  return [t("ev.lease_changed", { iface: ev.iface, parts }), changed.includes("server") ? "warn" : "info", "outages"];
}

/** A retention pass (review f2): deleted days and deleted evidence bundles, each counted apart by
 * the `bundle` mark of the row (`budget` and `free_space` delete both, r2 f1; a `bundle_*` row is
 * always a bundle, also in an event of a dev build before the mark, r3 f2); a pass that deleted
 * nothing says the clock state, never "0 days". The `ahead` words only in `stable` and `suspect`,
 * where age deletion runs slowly; in `hold` and `unsynced` it waits (r2 f2). A clock code of a
 * newer server shows as its code. */
function retentionText(ev: RetentionEvent): string {
  const deleted = ev.deleted ?? [];
  if (!deleted.length) {
    const slow = ev.clock === "stable" || ev.clock === "suspect";
    if (slow && ev.ahead_days !== undefined) return t("ev.retention_ahead", { days: ev.ahead_days });
    return t("ev.retention_clock", { what: tDyn("ev.retention_clock." + ev.clock, ev.clock) });
  }
  const bundles = deleted.filter((d) => d.bundle || d.rule === "bundle_age" || d.rule === "bundle_share").length;
  const days = deleted.length - bundles;
  const parts: string[] = [];
  if (days) parts.push(tPlural("ev.retention_days_one", "ev.retention_days_other", days));
  if (bundles) parts.push(t("ev.retention_bundles", { n: bundles }));
  return parts.join("; ");
}

/** `iface: ` before a line, when the event names an interface. */
const onIface = (iface: string | undefined, text: string): string => (iface ? iface + ": " + text : text);

/** The words of the kinds of the newer listeners and of `deep` (task 0487): never the kind code.
 * Null for a kind of `describe`. A code inside a kind of a newer server shows as its code. */
function listenerText(ev: EventKind | { kind: "path_trace" | "pmtu" }): EventText | null {
  switch (ev.kind) {
    case "uevent": {
      const listener = ev.action === "gap" || ev.action === "not_seen";
      return [onIface(ev.iface, t("ev.uevent", { what: tDyn("ev.uevent." + ev.action, ev.action) })), "detail", listener ? "observer" : "detail"];
    }
    case "network_change":
      return [t("ev.network_change", { iface: ev.iface }), "warn", "outages"];
    case "retention":
      return [retentionText(ev), "detail", "observer"];
    case "log_fact": {
      const listener = ev.template === "gap" || ev.template === "not_seen";
      return [onIface(ev.iface, t("ev.log_fact", { what: tDyn("ev.log." + ev.template, ev.template) })), listener ? "detail" : "info", "observer"];
    }
    case "readiness":
      return [t("ev.readiness", { level: tDyn("ev.readiness." + ev.level, ev.level) }), ev.level === "no_go" ? "warn" : "info", "observer"];
    case "evidence_level":
      return [t("ev.evidence_level", { level: ev.level }), "info", "observer"];
    // No API type (ts skip in lw-model): the server sends them, their payload is not read here.
    case "path_trace":
      return [t("ev.path_trace"), "detail", "detail"];
    case "pmtu":
      return [t("ev.pmtu"), "detail", "detail"];
    default:
      return null;
  }
}

/** Text, severity and category of an event; the kinds of the listeners here, the others in
 * `describe`. */
function eventText(env: Envelope): EventText {
  if (env.type !== "event") return describe(env);
  if (env.kind === "rtnl") return rtnlText(env);
  if (env.kind === "dhcp_lease") return leaseText(env);
  return listenerText(env) ?? describe(env);
}

export function makeEventItem(env: Envelope): { item: HTMLLIElement; sev: EventSeverity; cat: EventCategory } {
  const [text, sev, cat] = eventText(env);
  const item = el("li", { class: sev === "detail" ? "" : sev },
    el("time", { datetime: env.ts, text: fmtTime(env.ts) }),
    el("span", { class: "txt", text }));
  return { item, sev, cat };
}

/** The words of an outage alert in the UI language: the server sends the words the run decided in each
 * language (task 0420), so the UI never makes its own alert text. */
export function alertWords(a: AlertEntry): AlertWords {
  return getLang() === "uk" ? a.uk : a.en;
}

/**
 * The words of a live canary health mark (task 0461) with the keys of one surface. The server
 * decides the mark; a reason code of a newer server shows as its code.
 */
export function canaryWords(c: DailyCanary, healthy: MsgKey, notHealthy: MsgKey): string {
  if (c.healthy) return t(healthy);
  const code = c.reason ?? "";
  return t(notHealthy, { reason: tDyn("report.canary.reason." + code, code) });
}

const ALERT_SEVERITY = { network: "bad", host_stalled: "warn", recovery: "ok" } as const;

/** An outage alert as a line of the event list: its title and canary mark, the body on hover. The
 * tone comes from the alert kind only (Rust decides the urgency). A not healthy mark adds only its
 * reason: the Rust title already says "canary not healthy". */
function makeAlertItem(a: AlertEntry): { item: HTMLLIElement; sev: EventSeverity; cat: EventCategory } {
  const w = alertWords(a);
  const canary = a.canary ?? null; // an older monitor sends none
  const sev: EventSeverity = ALERT_SEVERITY[a.kind] ?? "warn"; // a kind from a newer monitor
  const mark = canary ? " · " + canaryWords(canary, "ev.alert_canary_healthy", "ev.alert_canary_reason") : "";
  const item = el("li", { class: sev, title: w.body },
    el("time", { datetime: a.at, text: fmtTime(a.at) }),
    el("span", { class: "txt", text: w.title + mark }));
  return { item, sev, cat: "outages" };
}

export function fillEventList(box: HTMLElement, countEl: HTMLElement, items: HTMLLIElement[], emptyMsg: string): void {
  countEl.textContent = String(items.length);
  if (!items.length) items.push(el("li", { class: "empty" }, el("span", { text: emptyMsg })));
  box.replaceChildren(...items);
}

export function renderEvents(): void {
  const items: HTMLLIElement[] = [];
  const rows = [
    ...state.events.map((env) => ({ ms: Date.parse(env.ts), make: () => makeEventItem(env) })),
    ...state.alerts.map((a) => ({ ms: Date.parse(a.at), make: () => makeAlertItem(a) })),
  ].sort((a, b) => b.ms - a.ms);
  for (const row of rows) {
    const { item, sev, cat } = row.make();
    if (!eventMatchesFilter(sev, cat)) continue;
    items.push(item);
    if (items.length >= MAX_SHOWN) break;
  }
  fillEventList(byId("events"), byId("ev-count"), items, t("events.empty"));
}

export async function loadEvents(): Promise<void> {
  const r = await fetchEvents(state.selectedSession);
  if (r) {
    state.events = r.events;
    // Only the running session has alerts; an older monitor sends none.
    state.alerts = state.selectedSession === LIVE && "alerts" in r ? (r.alerts ?? []) : [];
    renderEvents();
    bus.dispatchEvent(new Event("events-change"));
  }
}

// ---------- speed ----------

function hostOf(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return url || "";
  }
}

export function renderSpeed(): void {
  const rows = state.speed.slice(0, 8).map(({ t: ts, result: r }) => {
    const mb = (r.bytes / 1048576).toFixed(1);
    const secs = r.secs.toFixed(1);
    const srv = hostOf(r.url);
    return el("tr", { title: t("speed.row_tip", { mb, s: secs }) },
      el("td", { text: fmtTime(ts) }),
      el("td", { class: "mono", text: r.iface }),
      el("td", { class: "num", text: r.mbps !== undefined ? r.mbps.toFixed(0) : "–" }),
      el("td", { class: "col-wide", text: srv }),
      el("td", { class: r.err ? "err" : "ok", text: r.err ? r.err : t("speed.ok") }));
  });
  if (!rows.length) rows.push(el("tr", null, el("td", { colspan: 5, class: "empty", text: t("speed.empty") })));
  const body = byId("speed", HTMLTableElement).tBodies.item(0);
  if (body) body.replaceChildren(...rows);
}

export async function loadSpeed(): Promise<void> {
  const r = await fetchSpeed();
  if (r) {
    state.speed = r.speed;
    renderSpeed();
  }
}
