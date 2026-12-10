// Evidence panel of the Sessions tab (task 0427 part b, ADR 0018 D6): the bundle list of the
// selected session and one bundle. The server derives every state and code; this file only
// translates and lays them out.

import type { EvidenceEntryBody } from "./api/EvidenceEntryBody.js";
import type { EvidenceListBody } from "./api/EvidenceListBody.js";
import type { EvidenceViewBody } from "./api/EvidenceViewBody.js";
import { fetchEvidence, fetchEvidenceOne } from "./client.js";
import { byId, el } from "./dom.js";
import { fmtDur, fmtTime, stateLabel, verdictLabel } from "./format.js";
import { type MsgKey, t, tDyn } from "./i18n.js";
import { LIVE, bus, state } from "./state.js";
import { errorState } from "./ui.js";

let list: EvidenceListBody | null = null;
let open: EvidenceViewBody | null = null;
let shownFor: string | null = null;

/** The session id of the selection: the running session for "Live". */
function sessionId(): string | null {
  if (state.selectedSession !== LIVE) return state.selectedSession;
  return state.sessions.find((s) => s.current)?.id ?? null;
}

/** A code of the server in the current language (`evid.<group>.<code>`), else the code itself. */
const code = (group: string, c: string): string => tDyn("evid." + group + "." + c, c);

function status(e: EvidenceEntryBody): string {
  return code("st", e.status) + (e.reason ? " (" + code("r", e.reason) + ")" : "");
}

function row(e: EvidenceEntryBody): HTMLElement {
  const sel = open?.entry.key === e.key;
  const len = fmtDur((Date.parse(e.to) - Date.parse(e.from)) / 1000);
  return el("li", { class: "sess-item" + (sel ? " sel" : "") },
    el("button", { type: "button", class: "sess-btn", "aria-current": sel ? "true" : null, onclick: () => void show(e.key) },
      el("span", { class: "t", text: code("kind", e.kind) + " · " + fmtTime(e.onset) }),
      el("span", { class: "s", text: [status(e), t("evid.window_len", { d: len }), code("rn", e.report_note)].join(" · ") }),
      el("span", { class: "r" }, el("span", { class: "pill small " + (e.read ? "neutral" : "info"), text: t(e.read ? "evid.read" : "evid.unread") }))));
}

function section(title: string, items: string[]): HTMLElement | null {
  if (!items.length) return null;
  return el("div", { class: "cmp-sec" }, el("h3", { class: "sub", text: title }), el("ul", null, ...items.map((i) => el("li", { text: i }))));
}

const str = (v: unknown): string => (typeof v === "string" ? v : "–");
const rows = (b: { readonly [k: string]: unknown }, k: string): readonly { readonly [k: string]: unknown }[] => {
  const v = b[k];
  return Array.isArray(v) ? (v as { readonly [k: string]: unknown }[]) : [];
};

function bundleParts(v: EvidenceViewBody): (HTMLElement | null)[] {
  const b = v.bundle;
  if (v.bundle_state !== "read" || b === null || typeof b !== "object" || Array.isArray(b)) {
    const key: MsgKey = v.bundle_state === "newer_format" ? "evid.bundle_newer" : v.bundle_state === "malformed" ? "evid.bundle_malformed" : "evid.bundle_missing";
    return [el("p", { class: "small muted", text: t(key) })];
  }
  const live = b["live"];
  const verdict = live && typeof live === "object" && !Array.isArray(live) ? live["verdict"] : null;
  const counts = ["samples", "events", "wifi", "scan", "counters", "host"].map((k) => code("sec", k) + " " + rows(b, k).length);
  return [
    typeof verdict === "string" ? el("p", { class: "small", text: t("evid.live", { v: verdictLabel(verdict)[0] }) }) : null,
    section(t("evid.log_facts", { n: rows(b, "log_facts").length }), rows(b, "log_facts").map((f) => fmtTime(str(f["ts"])) + " · " + str(f["template"]))),
    section(t("evid.not_seen"), rows(b, "not_seen").map((n) => code("sec", str(n["source"])) + ": " + code("ns", str(n["why"])) + " (" + fmtTime(str(n["from"])) + " – " + fmtTime(str(n["to"])) + ")")),
    el("p", { class: "small muted", text: t("evid.lines") + ": " + counts.join(", ") }),
  ];
}

function detail(v: EvidenceViewBody): HTMLElement {
  const e = v.entry;
  const paths = v.layers.map((l) => l.iface + ": " + (l.state ? stateLabel(l.state)[0] : t("evid.no_bad")));
  const report = e.report ? verdictLabel(e.report.verdict)[0] + " · " + e.report.attribution + " · " + e.report.confidence : code("rn", e.report_note);
  const parts: (HTMLElement | null)[] = [
    el("h3", { class: "sub", text: code("kind", e.kind) + " · " + e.key }),
    el("p", { class: "small", text: t("evid.window", { from: fmtTime(e.from), to: fmtTime(e.to) }) }),
    el("p", { class: "small", text: t("evid.report", { r: report }) }),
    paths.length ? el("p", { class: "small", text: t("evid.paths") + ": " + paths.join(", ") }) : null,
    ...bundleParts(v),
  ];
  return el("div", { class: "evid-detail" }, ...parts.filter((x): x is HTMLElement => x !== null));
}

function render(): void {
  const body = byId("evidence-body");
  if (!list) return;
  if (list.newer_format !== null) {
    body.replaceChildren(el("p", { class: "small muted", text: t("evid.newer") }));
    return;
  }
  if (!list.entries.length) {
    body.replaceChildren(el("p", { class: "small muted", text: t("evid.none") }));
    return;
  }
  const items = [...list.entries].reverse().map(row);
  body.replaceChildren(el("ul", { class: "sess-list" }, ...items), open ? detail(open) : el("p", { class: "small muted", text: t("evid.pick") }));
}

async function show(key: string): Promise<void> {
  const id = sessionId();
  if (!id) return;
  const v = await fetchEvidenceOne(id, key);
  if (!v || sessionId() !== id) return;
  open = v;
  if (list) list = { ...list, entries: list.entries.map((e) => (e.key === key ? v.entry : e)) };
  render();
}

/** Loads the list of the selected session. */
export async function loadEvidence(): Promise<void> {
  const id = sessionId();
  const body = byId("evidence-body");
  if (id !== shownFor) open = null;
  shownFor = id;
  if (!id) {
    list = null;
    body.replaceChildren(el("p", { class: "small muted", text: t("evid.none") }));
    return;
  }
  const r = await fetchEvidence(id);
  if (sessionId() !== id) return;
  if (!r) {
    body.replaceChildren(errorState(t("evid.failed"), () => void loadEvidence()));
    return;
  }
  list = r;
  render();
}

/** Loads the list again after each load of the session list (the first page load, the 300 s
 * refresh, a change of the running session): "Live" needs the id of the running session. */
export function initEvidence(): void {
  bus.addEventListener("sessions-loaded", () => void loadEvidence());
}

/** Re-draws the panel (after a language change). */
export function refreshEvidence(): void {
  render();
}
