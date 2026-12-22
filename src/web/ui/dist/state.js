// Shared UI state. One mutable object; modules read it and re-render their part.
/** No status and no live record for this long: the shown data is stale, not live (task 0269). */
export const STALE_AFTER_MS = 60_000;
/** Value of the session selector for the running session. */
export const LIVE = "__live__";
export const THEMES = ["auto", "dark", "light"];
/** The views. "access" has no button in the tab bar: the menu opens it (task 0569). */
export const TABS = ["now", "sessions", "map", "diag", "access"];
export const EVENT_FILTERS = ["important", "outages", "wifi", "observer", "security", "all"];
export const SCAN_FILTERS = ["all", "ours", "interfering", "2.4", "5"];
/** Whether `v` is one of `list` (for values read from data-* attributes and storage). */
export function oneOf(list, v) {
    return v !== null && v !== undefined && list.includes(v);
}
export const COLOR_MODES = ["status", "availability", "drops"];
export const ADJ_FLOORS = ["off", "below", "above"];
/**
 * Page-wide notifications between modules that must not import each other.
 * "session-change": the running session is another one (switch or restart).
 * "switch-tab": CustomEvent<Tab> asks main.ts to open another view.
 * "events-change": state.events was replaced from /api/events.
 * "focus-time": CustomEvent<string> highlights an incident timestamp on the timeline.
 * "focus-point": CustomEvent<string> jumps to a point on the floor plan.
 * "session-selected": user switched between Live and a historical session.
 * "brush-change": timeline brush zoom range changed (filter incidents list).
 * "control-change": state.control was read from /api/control.
 * "home-change": state.home was read from /api/home.
 * "access-back": access without a key is back after a stop (`keyless.ts`).
 * "status-wanted": the start check card asks main.ts for a new status.
 */
export const bus = new EventTarget();
/** The reader is a guest: the status says so (`StatusResponse.guest`, task 0550). A status read before
 * the field existed, or none yet, is not a guest; the server hides the values either way. */
export function isGuest() {
    return state.status?.guest === true;
}
/** The newest data is older than `STALE_AFTER_MS` (the server or the link to it stopped). */
export function isStale(nowMs = Date.now()) {
    return state.lastUpdateMs > 0 && nowMs - state.lastUpdateMs > STALE_AFTER_MS;
}
/** Time of the newest data (ISO), or null before the first. */
export function lastDataAt() {
    return state.lastUpdateMs > 0 ? new Date(state.lastUpdateMs).toISOString() : null;
}
export const state = {
    status: null,
    selectedSession: LIVE,
    hours: 24,
    rangeUserSet: false,
    minutes: {},
    liveMinutes: {},
    lanSeries: [],
    liveRing: new Map(),
    lastUpdateMs: 0,
    events: [],
    alerts: [],
    evFilter: "important",
    showAll: false,
    speed: [],
    scan: {},
    scanFilter: "all",
    site: null,
    sessions: [],
    sessionsLoaded: false,
    building: null,
    unit: null,
    selected: null,
    live: false,
    theme: "auto",
    control: null,
    home: null,
    homeKnown: false,
    homeAtMs: 0,
    plan: null,
    colorMode: "status",
    adjFloor: "off",
    tab: "now",
    openCardDetails: new Set(),
    report: null,
    liveReport: null,
    compareSel: [],
    compareTol: 2,
    compare: null,
    highlightTs: null,
    brushRange: null,
    tlInspected: false,
    audit: null,
    advice: null,
    cve: null,
};
