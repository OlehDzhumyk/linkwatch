// Status polling and live updates (server-sent events).
import { renderBadge } from "./home.js";
import { renderCards, renderHeader, recordSamplePoint } from "./cards.js";
import { fetchLimits, fetchStatus, parseEnvelope } from "./client.js";
import { byId } from "./dom.js";
import { loadEvents, loadSpeed, renderEvents } from "./events.js";
import { LIVE, bus, isStale, state } from "./state.js";
import { t } from "./i18n.js";
import { isListed, renderHero, renderNowIncidents } from "./now.js";
import { renderSessionList } from "./sessions.js";
import { loadLiveReport, renderReport } from "./report.js";
import { hasLimits, setLimits } from "./status.js";
import { renderSystem, renderSystemEvents } from "./system.js";
import { loadMinutes, renderTimelines } from "./timeline.js";
import { renderTopology } from "./topology.js";
import { readUndo } from "./undo.js";
import { loadScan, renderWifiLink } from "./wifi.js";
/** Events kept in memory for the live list (as the server keeps). */
const EVENTS_KEPT = 2000;
const RETRY_MIN_MS = 1000;
const RETRY_MAX_MS = 30000;
export function syncRangeButtons() {
    for (const x of byId("range").querySelectorAll("button")) {
        x.classList.toggle("on", Number(x.dataset["h"]) === state.hours);
    }
}
/** The limits are fixed while the server runs: each status poll asks until they are here. */
async function loadLimits() {
    if (hasLimits())
        return;
    const l = await fetchLimits();
    if (!l)
        return;
    setLimits(l);
    bus.dispatchEvent(new Event("limits-loaded"));
}
export async function loadStatus() {
    const first = !state.status;
    const before = state.status?.session?.session;
    const [r] = await Promise.all([fetchStatus(), loadLimits()]);
    if (!r) {
        updateStaleState();
        return;
    }
    state.status = r;
    state.lastUpdateMs = Date.now();
    updateStaleState();
    if (!first && r.session?.session !== before)
        bus.dispatchEvent(new Event("session-change"));
    if (!state.rangeUserSet && state.selectedSession === LIVE && r.started) {
        const ageMs = Date.now() - new Date(r.started).getTime();
        if (isFinite(ageMs) && ageMs < 2 * 3600e3 && state.hours !== 1) {
            state.hours = 1;
            syncRangeButtons();
            if (!first)
                void loadMinutes();
        }
    }
    renderHeader();
    renderCards();
    renderHero();
    renderWifiLink();
    renderSystem();
    renderReport();
}
let es = null;
let retry = RETRY_MIN_MS;
let retryTimer;
let cardTimer = null;
/** Re-renders header, cards and Wi-Fi link summary at most once a second. */
function scheduleCards() {
    if (cardTimer)
        return;
    cardTimer = setTimeout(() => { cardTimer = null; renderHeader(); renderCards(); renderHero(); renderWifiLink(); }, 1000);
}
/** Buttons that ask the running monitor to act; without fresh data nothing answers them. */
const CONTROL_BUTTONS = ["switch-pt-btn", "meas-open"];
let shownStale = false;
export function updateStaleState() {
    const stale = isStale();
    byId("now-stale").hidden = !stale;
    for (const id of CONTROL_BUTTONS)
        byId(id, HTMLButtonElement).disabled = stale;
    if (stale !== shownStale) {
        shownStale = stale;
        // The headline, the live session row and the open runs follow at once, not at the next
        // poll (task 0269).
        renderBadge();
        if (state.status) {
            renderHeader();
            renderHero();
            renderSessionList();
            renderNowIncidents();
        }
    }
    const conn = byId("conn");
    const wrap = byId("conn-wrap");
    const txt = byId("conn-txt");
    if (stale) {
        conn.className = "conn stale";
        wrap.title = t("conn.stale");
        txt.textContent = t("conn.stale");
    }
    else {
        conn.className = "conn " + (state.live ? "live" : "down");
        const key = state.live ? "conn.live" : "conn.reconnecting";
        wrap.title = t(key);
        txt.textContent = t(key);
    }
}
function setConn(ok) {
    state.live = ok;
    updateStaleState();
}
/** Live entry of an interface; created when the feed names one the status does not have yet. */
function ifaceOf(name) {
    const s = state.status;
    if (!s)
        return null;
    let i = s.ifaces[name];
    if (!i) {
        i = {
            name, role: null, state: null, state_since: null, last: null, wifi: null, channel_load: null,
            minutes_count: 0, ticks: 0, gw_fail: 0, net_fail: 0, down_s: 0, open_run: null,
        };
        s.ifaces[name] = i;
    }
    return i;
}
/** While a path has an open run that the Now view lists, the status is asked again at most this
 * often (ms): the monitor changes the origin of a run (our speed test ends, a host stall ends)
 * without a state change event, and the Now view must show the new origin (task 0379). A run that
 * is not listed (`isListed`) can last all session; a state or verdict change event reloads the
 * status when it can change. */
const OPEN_RUN_POLL_MS = 5000;
let openRunPolledMs = 0;
function pollOpenRun() {
    const s = state.status;
    if (!s || !Object.values(s.ifaces).some((i) => i.open_run && isListed(i.open_run.origin)) || Date.now() - openRunPolledMs < OPEN_RUN_POLL_MS)
        return;
    openRunPolledMs = Date.now();
    void loadStatus();
}
function onEnvelope(env) {
    state.lastUpdateMs = Date.now();
    updateStaleState();
    switch (env.type) {
        case "sample": {
            recordSamplePoint(env);
            const i = ifaceOf(env.iface);
            if (!i)
                break;
            i.last = env;
            i.role = env.role;
            scheduleCards();
            pollOpenRun();
            break;
        }
        case "wifi": {
            const i = ifaceOf(env.iface);
            if (i) {
                i.wifi = env;
                scheduleCards();
            }
            break;
        }
        case "channel_load": {
            const i = ifaceOf(env.iface);
            if (i) {
                i.channel_load = env;
                scheduleCards();
            }
            break;
        }
        case "scan":
            void loadScan();
            break;
        case "speed":
            void loadSpeed();
            break;
        case "host":
            if (state.status) {
                state.status.host = env;
                renderSystem();
                renderTopology();
            }
            break;
        case "router":
            if (state.status) {
                state.status.router = env;
                renderTopology();
                renderSystem();
            }
            break;
        case "lan":
            if (state.status) {
                state.status.lan = env;
                renderTopology();
                renderSystem();
            }
            if (state.selectedSession === LIVE) {
                const cutoff = Date.now() - state.hours * 3600e3;
                state.lanSeries.push({
                    t: env.ts,
                    arp_alive: env.arp_alive,
                    ping_alive: env.ping_alive,
                    unique_seen: env.unique_seen,
                });
                state.lanSeries = state.lanSeries.filter((p) => new Date(p.t).getTime() >= cutoff);
                renderTimelines();
            }
            break;
        case "event":
            if (state.selectedSession === LIVE) {
                state.events.unshift(env);
                if (state.events.length > EVENTS_KEPT)
                    state.events.length = EVENTS_KEPT;
                renderEvents();
                renderSystemEvents();
            }
            if (env.kind === "state_change" || env.kind === "verdict_change" || env.kind === "start" || env.kind === "dropped_records") {
                void loadStatus();
                if (env.kind === "state_change" || env.kind === "verdict_change")
                    void loadLiveReport();
            }
            break;
        default:
            break;
    }
}
export function connect() {
    clearTimeout(retryTimer);
    if (es)
        es.close();
    const src = new EventSource("/api/live");
    es = src;
    // A change of the switch while the stream was off is not repeated: the page asks.
    src.onopen = () => { retry = RETRY_MIN_MS; setConn(true); void readUndo(); };
    src.onmessage = (m) => {
        if (typeof m.data !== "string")
            return;
        const env = parseEnvelope(m.data);
        if (!env)
            return;
        try {
            onEnvelope(env);
        }
        catch {
            // One odd record must not stop the live feed; the next poll repairs the view.
        }
    };
    // Only owners get it: a switch with an undo waits, starts or ended (task 0573).
    src.addEventListener("control", () => void readUndo());
    src.addEventListener("lagged", () => {
        void loadStatus();
        void readUndo();
        if (state.selectedSession === LIVE)
            void loadEvents();
    });
    src.onerror = () => {
        setConn(false);
        if (src.readyState === EventSource.CLOSED) {
            src.close();
            if (es === src)
                es = null;
            retryTimer = setTimeout(connect, retry);
            retry = Math.min(retry * 2, RETRY_MAX_MS);
        }
    };
}
/** Access is back after a stop: the feed starts at once, not after the last wait. */
export function reconnect() {
    retry = RETRY_MIN_MS;
    connect();
    void loadStatus();
}
