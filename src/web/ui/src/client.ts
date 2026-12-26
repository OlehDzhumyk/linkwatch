// JSON API client. Response types are generated from the Rust handlers (src/api/, ts-rs).

import type { AdviceResponse } from "./api/AdviceResponse.js";
import type { CompareReport } from "./api/CompareReport.js";
import type { ControlResponse } from "./api/ControlResponse.js";
import type { CveLookupResponse } from "./api/CveLookupResponse.js";
import type { DeviceKey } from "./api/DeviceKey.js";
import type { Envelope } from "./api/Envelope.js";
import type { EventsResponse } from "./api/EventsResponse.js";
import type { EvidenceListBody } from "./api/EvidenceListBody.js";
import type { EvidenceViewBody } from "./api/EvidenceViewBody.js";
import type { HomeResponse } from "./api/HomeResponse.js";
import type { LevelResponse } from "./api/LevelResponse.js";
import type { MarkResponse } from "./api/MarkResponse.js";
import type { Limits } from "./api/Limits.js";
import type { MinutesResponse } from "./api/MinutesResponse.js";
import type { PlanResponse } from "./api/PlanResponse.js";
import type { RedactionLevel } from "./api/RedactionLevel.js";
import type { ReportResponse } from "./api/ReportResponse.js";
import type { Rejected } from "./api/Rejected.js";
import type { Revoked } from "./api/Revoked.js";
import type { RouterAudit } from "./api/RouterAudit.js";
import type { ScanResponse } from "./api/ScanResponse.js";
import type { SessionEventsResponse } from "./api/SessionEventsResponse.js";
import type { SessionsResponse } from "./api/SessionsResponse.js";
import type { SiteResponse } from "./api/SiteResponse.js";
import type { SpeedResponse } from "./api/SpeedResponse.js";
import type { Stats } from "./api/Stats.js";
import type { StatusResponse } from "./api/StatusResponse.js";
import type { SupportAudience } from "./api/SupportAudience.js";
import type { SupportLang } from "./api/SupportLang.js";
import type { SupportPack } from "./api/SupportPack.js";
import type { UndoSwitch } from "./api/UndoSwitch.js";
import type { WaitingDevice } from "./api/WaitingDevice.js";
import { LIVE } from "./state.js";

const TIMEOUT_MS = 15000;

export function isObject(v: unknown): v is { readonly [k: string]: unknown } {
  return typeof v === "object" && v !== null && !Array.isArray(v);
}

/** True after this page sent the browser to the sign-in page: many requests fail at the same time. */
let leaving = false;

/** Asked at each 401: true keeps the page open for now (`keyless.ts`: a browser without a key waits). */
let holdSignIn = (): boolean => false;
export function setSignInHold(hold: () => boolean): void {
  holdSignIn = hold;
}

/**
 * A 401 means that this browser has no valid token (for example after a token change): go to the
 * sign-in page. A 403 (Host check, cross origin) is not cured by a sign-in.
 */
function signInOn(status: number): void {
  if (status === 401 && !holdSignIn()) openSignIn();
}

/** Goes to the sign-in page, once. The query is never copied into `next`: it can hold `?token=`. */
export function openSignIn(): void {
  if (leaving || window.location.pathname === "/signin") return;
  leaving = true;
  const { pathname, hash } = window.location;
  window.location.replace("/signin?next=" + encodeURIComponent(pathname + hash));
}

/** What came back: `status` 0 is no answer (network error, timeout); `body` null is no JSON. */
interface Reply {
  ok: boolean;
  status: number;
  body: unknown;
}

async function request(url: string, timeoutMs: number, init: RequestInit = {}, on401: (status: number) => void = signInOn): Promise<Reply> {
  const ctl = new AbortController();
  const timer = setTimeout(() => ctl.abort(), timeoutMs);
  try {
    const r = await fetch(url, { ...init, signal: ctl.signal, cache: "no-store" });
    on401(r.status);
    let body: unknown = null;
    try { body = await r.json(); } catch { /* the body is not JSON */ }
    return { ok: r.ok, status: r.status, body };
  } catch {
    return { ok: false, status: 0, body: null };
  } finally {
    clearTimeout(timer);
  }
}

/**
 * GET a JSON body. Null on network errors, timeouts, non-2xx answers and bodies that are not
 * an object with the field `key`. The server is trusted for the rest of the shape: the types
 * come from the same Rust code that builds the responses.
 */
async function getJSON<T extends object>(url: string, key: keyof T & string): Promise<T | null> {
  const { ok, body } = await request(url, TIMEOUT_MS);
  return ok && isObject(body) && key in body ? (body as T) : null;
}

const enc = encodeURIComponent;

export const fetchStatus = (): Promise<StatusResponse | null> => getJSON<StatusResponse>("/api/status", "ifaces");
export const fetchLimits = (): Promise<Limits | null> => getJSON<Limits>("/api/limits", "avail_good_pct");

export function fetchMinutes(session: string, hours: number): Promise<MinutesResponse | null> {
  const span = hours < 1 ? "minutes=" + Math.round(hours * 60) : "hours=" + hours;
  const q = session === LIVE
    ? "/api/minutes?" + span
    : "/api/minutes?session=" + enc(session) + "&" + span;
  return getJSON<MinutesResponse>(q, "ifaces");
}

export function fetchReport(session: string): Promise<ReportResponse | null> {
  const url = session === LIVE ? "/api/report" : "/api/report?session=" + enc(session);
  return getJSON<ReportResponse>(url, "ifaces");
}

/** URL of `/api/compare` for 2..=8 session ids (`format` json or md). */
export function compareUrl(ids: readonly string[], format: "json" | "md", toleranceS = 2): string {
  return "/api/compare?sessions=" + ids.map(enc).join(",") + "&format=" + format + "&tolerance_s=" + enc(String(toleranceS));
}

export const fetchCompare = (ids: readonly string[], toleranceS = 2): Promise<CompareReport | null> =>
  getJSON<CompareReport>(compareUrl(ids, "json", toleranceS), "sessions");

export function fetchEvents(session: string): Promise<EventsResponse | SessionEventsResponse | null> {
  return session === LIVE
    ? getJSON<EventsResponse>("/api/events?limit=500", "events")
    : getJSON<SessionEventsResponse>("/api/sessions/" + enc(session) + "/events?limit=500", "events");
}

/** The evidence bundles of a session (task 0427 part b). */
export const fetchEvidence = (session: string): Promise<EvidenceListBody | null> =>
  getJSON<EvidenceListBody>("/api/sessions/" + enc(session) + "/evidence", "entries");
export const fetchEvidenceOne = (session: string, key: string): Promise<EvidenceViewBody | null> =>
  getJSON<EvidenceViewBody>("/api/sessions/" + enc(session) + "/evidence/" + enc(key), "entry");

export const fetchStats = (period: string): Promise<Stats | null> => getJSON<Stats>("/api/stats?period=" + enc(period), "paths");

export const fetchSpeed = (): Promise<SpeedResponse | null> => getJSON<SpeedResponse>("/api/speed", "speed");
export const fetchScan = (): Promise<ScanResponse | null> => getJSON<ScanResponse>("/api/scan", "scan");
export const fetchSite = (): Promise<SiteResponse | null> => getJSON<SiteResponse>("/api/site", "buildings");
export const fetchSessions = (): Promise<SessionsResponse | null> => getJSON<SessionsResponse>("/api/sessions", "sessions");

export const fetchControl = (): Promise<ControlResponse | null> => getJSON<ControlResponse>("/api/control", "enabled");
export const fetchPlan = (): Promise<PlanResponse | null> => getJSON<PlanResponse>("/api/plan", "items");
export const fetchRouterAudit = (): Promise<RouterAudit | null> => getJSON<RouterAudit>("/api/router/audit", "adapter_used");
export const fetchAdvice = (): Promise<AdviceResponse | null> => getJSON<AdviceResponse>("/api/advice", "items");

/** Body of POST /api/control/session (`control::SessionRequest` in Rust). */
export interface SessionRequestBody {
  point?: string;
  label?: string;
  note?: string;
}

export type RouterAdapter = "auto" | "upnp" | "snmp" | "tr064" | "openwrt" | "mikrotik" | "http";

/** Body of POST /api/router/probe (`router_audit::RouterProbeRequest` in Rust). */
export interface RouterProbeBody {
  adapter?: RouterAdapter;
  host?: string;
  username?: string;
  password?: string;
  community?: string;
}

/** Body of POST /api/router/cve (`cve::CveLookupRequest` in Rust). */
export interface CveLookupBody {
  vendor?: string;
  model: string;
  firmware?: string;
}

/** A request that failed: `status` 0 is no answer, or one that lost its body (it can have worked); `error` is the English text of the server; `code` names its cause, when the server gives one. */
export interface Failed {
  ok: false;
  status: number;
  error: string;
  code?: string;
}
export type PostResult<T> = { ok: true; data: T } | Failed;

/** No answer, a fault of the service, or "too many requests": it says nothing about the rights or the state. */
export const saysNothing = ({ status }: Failed): boolean => status === 0 || status === 429 || status >= 500;

function failed({ ok, status, body }: Reply): Failed {
  if (status === 0 || ok) return { ok: false, status: 0, error: "no answer from the monitor (network error or timeout)" };
  const text = (key: string): string | undefined => (isObject(body) && typeof body[key] === "string" ? body[key] : undefined);
  const code = text("code");
  return { ok: false, status, error: text("error") ?? "HTTP " + status, ...(code !== undefined && { code }) };
}

async function postJSON<T extends object>(
  url: string,
  body: unknown,
  timeoutMs: number,
  key: keyof T & string,
): Promise<PostResult<T>> {
  const r = await request(url, timeoutMs, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
    credentials: "same-origin",
  });
  return r.ok && isObject(r.body) && key in r.body ? { ok: true, data: r.body as T } : failed(r);
}

/** GET a JSON array, with the status when it fails. As that of `fetchHome`, its 401 does not open the sign-in page. */
async function getList<T>(url: string): Promise<PostResult<T[]>> {
  const r = await request(url, TIMEOUT_MS, {}, () => {});
  return r.ok && Array.isArray(r.body) ? { ok: true, data: r.body as T[] } : failed(r);
}

/** Result of a session switch: the new session id, or the reason it failed. */
export type SwitchResult = { ok: true; session: string } | { ok: false; error: string };

/** Asks the monitor to close the running session and start a new one. */
export async function postSession(body: SessionRequestBody): Promise<SwitchResult> {
  const r = await postJSON<{ session: string }>("/api/control/session", body, 90000, "session");
  return r.ok ? { ok: true, session: r.data.session } : r;
}

/** At home: the service starts the new session after 5 s, and each owner can cancel it (task 0573). 409: not at
 * home, or another switch waits. */
export const postUndo = (body: SessionRequestBody): Promise<PostResult<UndoSwitch>> =>
  postJSON<UndoSwitch>("/api/control/session", { ...body, undo: true }, TIMEOUT_MS, "id");
/** Cancels the switch `id`. 409: it does not wait any more. */
export const postCancel = (id: number): Promise<PostResult<UndoSwitch>> => postJSON<UndoSwitch>("/api/control/cancel", { id }, TIMEOUT_MS, "id");

/** The devices that wait for an approval, without their codes (task 0569; the owner only). */
export const fetchWaiting = (): Promise<PostResult<WaitingDevice[]>> => getList<WaitingDevice>("/api/pair");
/** The keys of the browsers; `own` marks the key of this one. */
export const fetchKeys = (): Promise<PostResult<DeviceKey[]>> => getList<DeviceKey>("/api/credentials");
/** The one device that waits with this code (4 or 8 characters). It changes nothing. */
export const postMatch = (code: string): Promise<PostResult<WaitingDevice>> =>
  postJSON<WaitingDevice>("/api/pair/match", { code }, TIMEOUT_MS, "id");

/** Body of POST /api/pair/approve. `id`: the device that the page showed; no other one gets in. */
export interface ApproveBody {
  code: string;
  kind: "full" | "view";
  id: string;
}
export const postApprove = (body: ApproveBody): Promise<PostResult<{ name: string }>> =>
  postJSON<{ name: string }>("/api/pair/approve", body, TIMEOUT_MS, "name");
export const postReject = (id: string): Promise<PostResult<Rejected>> =>
  postJSON<Rejected>("/api/pair/reject", { id }, TIMEOUT_MS, "rejected");
/** Ends one key, every key but those of the host, or the sign-ins from before the update. */
export const postRevoke = (body: { name: string } | { all: true } | { old_sign_ins: true }): Promise<PostResult<Revoked>> =>
  postJSON<Revoked>("/api/credentials/revoke", body, TIMEOUT_MS, "revoked");

/** `GET /api/home` (task 0572): the state of home mode for this browser, and how it got in. Its 401 does not
 * open the sign-in page: with `view = "open"` a browser without a key may still read all else. */
export async function fetchHome(): Promise<PostResult<HomeResponse>> {
  const r = await request("/api/home", TIMEOUT_MS, {}, () => {});
  return r.ok && isObject(r.body) && "via" in r.body ? { ok: true, data: r.body as HomeResponse } : failed(r);
}
/** Body of POST /api/home. `seen`: the hash of what the person saw; another network gets 409. */
export type HomeBody = { on: true; seen: string } | { on: false } | { decline: true } | { everyone: true; seen: string } | { everyone: false };
export const postHome = (body: HomeBody): Promise<PostResult<HomeResponse>> => postJSON<HomeResponse>("/api/home", body, TIMEOUT_MS, "via");

/** `GET /api/level`: the evidence level in force and the commands (task 0431). */
export const fetchLevel = (): Promise<LevelResponse | null> => getJSON<LevelResponse>("/api/level", "command_diagnose");

/** Sets `deep` for some hours, or ends it (owner only). */
export const postLevel = (body: { hours: number } | { off: true }): Promise<PostResult<LevelResponse>> =>
  postJSON<LevelResponse>("/api/level", body, TIMEOUT_MS, "command_diagnose");

/** Body of POST /api/mark (task 0428): both fields optional. */
export interface MarkBody {
  note?: string;
  ago_s?: number;
}

/** The mark "bad now" (task 0428). The server checks the role, the note and `ago_s`. */
export const postMark = (body: MarkBody): Promise<PostResult<MarkResponse>> => postJSON<MarkResponse>("/api/mark", body, 10_000, "mark");

export const postRouterProbe = (body: RouterProbeBody): Promise<PostResult<RouterAudit>> =>
  postJSON<RouterAudit>("/api/router/probe", body, 25000, "adapter_used");

export const postRouterCve = (body: CveLookupBody): Promise<PostResult<CveLookupResponse>> =>
  postJSON<CveLookupResponse>("/api/router/cve", body, 25000, "items");

/**
 * Asks for a new run of the start check (task 0419). The seconds to wait after a 429, else null:
 * the next status shows what the monitor did (a new run, one that still goes on, or no access).
 */
export async function postStartCheck(): Promise<number | null> {
  const ctl = new AbortController();
  const timer = setTimeout(() => ctl.abort(), TIMEOUT_MS);
  try {
    const r = await fetch("/api/start-check", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: "{}",
      signal: ctl.signal,
      cache: "no-store",
      credentials: "same-origin",
    });
    signInOn(r.status);
    const wait = r.status === 429 ? Number(r.headers.get("Retry-After")) : 0;
    return wait > 0 ? wait : null;
  } catch {
    return null;
  } finally {
    clearTimeout(timer);
  }
}

export interface SupportReportOpts {
  audience: SupportAudience;
  lang: SupportLang;
  /** null: no choice, the server takes the level of the audience. */
  redact: RedactionLevel | null;
  toleranceS?: number;
}

/** URL of `/api/support-report` for JSON, plain ticket text, Markdown or printable HTML. */
export function supportReportUrl(
  ids: readonly string[],
  opts: SupportReportOpts,
  format: "json" | "text" | "md" | "html",
): string {
  const parts = [
    "audience=" + enc(opts.audience),
    "lang=" + enc(opts.lang),
    "format=" + enc(format),
  ];
  if (opts.redact !== null) parts.push("redact=" + enc(opts.redact));
  if (ids.length > 0) parts.push("sessions=" + ids.map(enc).join(","));
  if (opts.toleranceS !== undefined) parts.push("tolerance_s=" + enc(String(opts.toleranceS)));
  return "/api/support-report?" + parts.join("&");
}

export const fetchSupportReport = (ids: readonly string[], opts: SupportReportOpts): Promise<SupportPack | null> =>
  getJSON<SupportPack>(supportReportUrl(ids, opts, "json"), "short_text");

/** An SSE `data` payload as an envelope, or null when it is not one. */
export function parseEnvelope(data: string): Envelope | null {
  let v: unknown;
  try {
    v = JSON.parse(data);
  } catch {
    return null;
  }
  return isObject(v) && typeof v["type"] === "string" ? (v as Envelope) : null;
}
