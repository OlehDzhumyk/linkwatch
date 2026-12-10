// JSON API client. Response types are generated from the Rust handlers (src/api/, ts-rs).
import { LIVE } from "./state.js";
const TIMEOUT_MS = 15000;
export function isObject(v) {
    return typeof v === "object" && v !== null && !Array.isArray(v);
}
/** True after this page sent the browser to the sign-in page: many requests fail at the same time. */
let leaving = false;
/**
 * A 401 means that this browser has no valid token (for example after a token change): go to the
 * sign-in page. A 403 (Host check, cross origin) is not cured by a sign-in. The query is never
 * copied into `next`: it can hold `?token=`.
 */
function signInOn(status) {
    if (status !== 401 || leaving || window.location.pathname === "/signin")
        return;
    leaving = true;
    const { pathname, hash } = window.location;
    window.location.replace("/signin?next=" + encodeURIComponent(pathname + hash));
}
/**
 * GET a JSON body. Null on network errors, timeouts, non-2xx answers and bodies that are not
 * an object with the field `key`. The server is trusted for the rest of the shape: the types
 * come from the same Rust code that builds the responses.
 */
async function getJSON(url, key) {
    const ctl = new AbortController();
    const timer = setTimeout(() => ctl.abort(), TIMEOUT_MS);
    try {
        const r = await fetch(url, { signal: ctl.signal, cache: "no-store" });
        signInOn(r.status);
        if (!r.ok)
            return null;
        const body = await r.json();
        return isObject(body) && key in body ? body : null;
    }
    catch {
        return null;
    }
    finally {
        clearTimeout(timer);
    }
}
const enc = encodeURIComponent;
export const fetchStatus = () => getJSON("/api/status", "ifaces");
export const fetchLimits = () => getJSON("/api/limits", "avail_good_pct");
export function fetchMinutes(session, hours) {
    const span = hours < 1 ? "minutes=" + Math.round(hours * 60) : "hours=" + hours;
    const q = session === LIVE
        ? "/api/minutes?" + span
        : "/api/minutes?session=" + enc(session) + "&" + span;
    return getJSON(q, "ifaces");
}
export function fetchReport(session) {
    const url = session === LIVE ? "/api/report" : "/api/report?session=" + enc(session);
    return getJSON(url, "ifaces");
}
/** URL of `/api/compare` for 2..=8 session ids (`format` json or md). */
export function compareUrl(ids, format, toleranceS = 2) {
    return "/api/compare?sessions=" + ids.map(enc).join(",") + "&format=" + format + "&tolerance_s=" + enc(String(toleranceS));
}
export const fetchCompare = (ids, toleranceS = 2) => getJSON(compareUrl(ids, "json", toleranceS), "sessions");
export function fetchEvents(session) {
    return session === LIVE
        ? getJSON("/api/events?limit=500", "events")
        : getJSON("/api/sessions/" + enc(session) + "/events?limit=500", "events");
}
/** The evidence bundles of a session (task 0427 part b). */
export const fetchEvidence = (session) => getJSON("/api/sessions/" + enc(session) + "/evidence", "entries");
export const fetchEvidenceOne = (session, key) => getJSON("/api/sessions/" + enc(session) + "/evidence/" + enc(key), "entry");
export const fetchStats = (period) => getJSON("/api/stats?period=" + enc(period), "paths");
export const fetchSpeed = () => getJSON("/api/speed", "speed");
export const fetchScan = () => getJSON("/api/scan", "scan");
export const fetchSite = () => getJSON("/api/site", "buildings");
export const fetchSessions = () => getJSON("/api/sessions", "sessions");
export const fetchControl = () => getJSON("/api/control", "enabled");
export const fetchPlan = () => getJSON("/api/plan", "items");
export const fetchRouterAudit = () => getJSON("/api/router/audit", "adapter_used");
export const fetchAdvice = () => getJSON("/api/advice", "items");
async function postJSON(url, body, timeoutMs, key) {
    const ctl = new AbortController();
    const timer = setTimeout(() => ctl.abort(), timeoutMs);
    try {
        const r = await fetch(url, {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify(body),
            signal: ctl.signal,
            cache: "no-store",
            credentials: "same-origin",
        });
        signInOn(r.status);
        let v = null;
        try {
            v = await r.json();
        }
        catch { /* the body is not JSON */ }
        if (r.ok && isObject(v) && key in v)
            return { ok: true, data: v };
        const err = isObject(v) && typeof v["error"] === "string" ? v["error"] : "HTTP " + r.status;
        return { ok: false, error: err };
    }
    catch {
        return { ok: false, error: "no answer from the monitor (network error or timeout)" };
    }
    finally {
        clearTimeout(timer);
    }
}
/** Asks the monitor to close the running session and start a new one. */
export async function postSession(body) {
    const r = await postJSON("/api/control/session", body, 90000, "session");
    return r.ok ? { ok: true, session: r.data.session } : r;
}
/** `GET /api/level`: the evidence level in force and the commands (task 0431). */
export const fetchLevel = () => getJSON("/api/level", "command_diagnose");
/** Sets `deep` for some hours, or ends it (owner only). */
export const postLevel = (body) => postJSON("/api/level", body, TIMEOUT_MS, "command_diagnose");
/** The mark "bad now" (task 0428). The server checks the role, the note and `ago_s`. */
export const postMark = (body) => postJSON("/api/mark", body, 10_000, "mark");
export const postRouterProbe = (body) => postJSON("/api/router/probe", body, 25000, "adapter_used");
export const postRouterCve = (body) => postJSON("/api/router/cve", body, 25000, "items");
/**
 * Asks for a new run of the start check (task 0419). The seconds to wait after a 429, else null:
 * the next status shows what the monitor did (a new run, one that still goes on, or no access).
 */
export async function postStartCheck() {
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
    }
    catch {
        return null;
    }
    finally {
        clearTimeout(timer);
    }
}
/** URL of `/api/support-report` for JSON, plain ticket text, Markdown or printable HTML. */
export function supportReportUrl(ids, opts, format) {
    const parts = [
        "audience=" + enc(opts.audience),
        "lang=" + enc(opts.lang),
        "redact=" + enc(opts.redact),
        "format=" + enc(format),
    ];
    if (ids.length > 0)
        parts.push("sessions=" + ids.map(enc).join(","));
    if (opts.toleranceS !== undefined)
        parts.push("tolerance_s=" + enc(String(opts.toleranceS)));
    return "/api/support-report?" + parts.join("&");
}
export const fetchSupportReport = (ids, opts) => getJSON(supportReportUrl(ids, opts, "json"), "short_text");
/** An SSE `data` payload as an envelope, or null when it is not one. */
export function parseEnvelope(data) {
    let v;
    try {
        v = JSON.parse(data);
    }
    catch {
        return null;
    }
    return isObject(v) && typeof v["type"] === "string" ? v : null;
}
