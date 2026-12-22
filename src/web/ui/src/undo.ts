// A new measurement at home without a question (task 0573, docs/design/home-mode.md §8 item 7): the service
// waits 5 s, and each owner page shows the time and "Cancel". The service counts and decides; this page only
// shows its answer. The state table is in tasks/0573-undo-in-place-of-the-dialog-at-home.md.

import type { UndoResponse } from "./api/UndoResponse.js";
import type { UndoState } from "./api/UndoState.js";
import type { UndoSwitch } from "./api/UndoSwitch.js";
import { fetchControl, postCancel } from "./client.js";
import { byId } from "./dom.js";
import { type MsgKey, t } from "./i18n.js";
import { pointLabel } from "./points.js";
import { bus, state } from "./state.js";

/** While a switch waits or starts, the service is asked this often (ms). */
const ACTIVE_MS = 1_000;
/** Without the live stream (which says each change) an idle page asks this often: a wait of 5 s must not pass unseen. */
const IDLE_MS = 2_000;
/** Good news closes itself after this time (ms); a new measurement that did not start stays until "Close". */
const GOOD_NEWS_MS = 10_000;
/** The second press must not press what the first one brought: "Cancel" after "Start", "Close" after "Cancel" (the
 * longest double click, ms). */
const DOUBLE_PRESS_MS = 500;
/** A switch that waited and is gone means a restart only when the last answer is younger than this (ms): after a start
 * the limit between two switches (10 s) keeps its place. A page that had no network for longer cannot know the cause. */
const GONE_MS = 10_000;

/** `gone`: it waited, and then the service did not know it: a restart dropped it. */
type Shown = Omit<UndoSwitch, "state"> & { state: UndoState | "gone" };

const ENDS: Readonly<Record<Exclude<Shown["state"], "waits" | "starts">, MsgKey>> = {
  started: "undo.started",
  cancelled: "undo.cancelled",
  no_access: "undo.no_access",
  not_home: "undo.not_home",
  failed: "undo.failed",
  unknown: "undo.unknown",
  gone: "undo.gone",
};

let shown: Shown | null = null;
/** The start of the switch that waits, on the clock of this page (`performance.now`): the service sends the time that is left. */
let startsAt = 0;
/** The time of the last change to an end. */
let endedAt = -Infinity;
/** The time when the page put the focus on "Cancel". */
let focusedAt = -Infinity;
/** The switch whose end the person closed. */
let closed: number | null = null;
/** A cancel of this switch came too late. */
let late: number | null = null;
/** Why the last cancel had no effect. */
let problem = "";
let cancelling = false;
/** Where the focus goes when the bar closes. */
let back: HTMLElement | null = null;
/** The time of the last answer in use. `Date.now`: it goes on while the computer sleeps. */
let answeredAt = -Infinity;
/** The numbers of the last request and of the last answer in use: an answer that is older is dropped. */
let asked = 0;
let used = 0;
let pollTimer: ReturnType<typeof setTimeout> | undefined;
let textTimer: ReturnType<typeof setTimeout> | undefined;
let hideTimer: ReturnType<typeof setTimeout> | undefined;

const isActive = (s: Shown | null): boolean => s?.state === "waits" || s?.state === "starts";
const leftMs = (): number => startsAt - performance.now();
/** "Cancel" can still work, as far as this page knows. */
const canCancel = (s: Shown): boolean => s.state === "waits" && leftMs() > 0;

function textOf(s: Shown): string {
  const point = pointLabel(s.point);
  if (canCancel(s)) return t("undo.wait", { point, n: Math.ceil(leftMs() / 1000) });
  if (s.state === "waits" || s.state === "starts") return t(late === s.id ? "undo.late" : "undo.starts", { point });
  if (s.state === "started" && late === s.id) return t("undo.late", { point });
  return t(ENDS[s.state], { point, e: s.error ?? "" });
}

/** Draws the bar. It has one button, so that the focus stays on it when "Cancel" becomes "Close". */
export function renderUndo(): void {
  clearTimeout(textTimer);
  const s = shown;
  byId("undo-bar").hidden = !s;
  if (!s) return;
  const active = isActive(s);
  byId("undo-bar").className = "undo-bar" + (active || s.state === "started" || s.state === "cancelled" ? "" : " bad");
  byId("undo-text").textContent = [textOf(s), problem].filter(Boolean).join(" ");
  const btn = byId("undo-btn", HTMLButtonElement);
  btn.textContent = t(active ? "map.btn_cancel" : "home.close");
  // Not `disabled`: a disabled button loses the focus.
  btn.setAttribute("aria-disabled", active && (cancelling || !canCancel(s)) ? "true" : "false");
  // The text changes when the shown second ends.
  if (canCancel(s)) textTimer = setTimeout(renderUndo, leftMs() % 1000 || 1000);
}

/** For a screen reader: each state once, and not each second. */
function say(): void {
  byId("undo-say").textContent = shown ? [textOf(shown), problem].filter(Boolean).join(" ") : "";
}

/** The bar closes: the focus goes back. A page that did not ask, or that shows another view now, has no place
 * for it: then to the menu button, which is always there. */
function leaveButton(): void {
  const btn = byId("undo-btn");
  if (document.activeElement === btn) back?.focus();
  if (document.activeElement === btn) byId("menu-btn").focus();
  back = null;
}

function show(next: Shown | null): void {
  const was = shown;
  const same = was !== null && next !== null && was.id === next.id;
  if (next?.state === "waits") {
    const at = performance.now() + (next.left_ms ?? 0);
    // A slow answer must not put the time back.
    startsAt = same && was.state === "waits" ? Math.min(startsAt, at) : at;
  }
  shown = next;
  if (same && was.state === next.state) return renderUndo();
  problem = "";
  clearTimeout(hideTimer);
  if (!next) {
    leaveButton();
  } else if (!isActive(next)) {
    endedAt = performance.now();
    if (next.state === "started" || next.state === "cancelled") hideTimer = setTimeout(() => show(null), GOOD_NEWS_MS);
    // The page shows the new session at once, also in the views behind the bar.
    if (isActive(was) && ["started", "failed", "unknown"].includes(next.state)) bus.dispatchEvent(new Event("session-change"));
  }
  renderUndo();
  say();
}

/** The answer of the service about the switch. Undefined: this browser is no owner (now). */
function take(undo: UndoResponse | undefined): void {
  const next = undo?.switch;
  // A clock that was set in between gives any number: then the page does not speak of a restart.
  const age = Math.abs(Date.now() - answeredAt);
  answeredAt = Date.now();
  if (next) {
    // Good news is only for a page that saw the switch wait. What did not start is for each owner page.
    const good = next.state === "started" || next.state === "cancelled";
    if (next.id !== closed && (!good || shown?.id === next.id)) return show(next);
    if (shown && shown.id !== next.id) show(null);
    return;
  }
  if (undo && age < GONE_MS && shown?.state === "waits") return show({ ...shown, state: "gone" });
  if (shown && shown.state !== "gone") show(null);
}

/** Asks the service for the switch of now, and if this browser gets the undo (`state.control.undo`). */
export async function readUndo(): Promise<void> {
  if (document.hidden || !state.control?.undo) return;
  const mine = ++asked;
  const r = await fetchControl();
  if (!r || !state.control || mine < used) return;
  used = mine;
  const { undo: _old, ...rest } = state.control;
  state.control = r.undo ? { ...rest, undo: r.undo } : rest;
  take(r.undo);
  poll();
}

/** The answer to a request of this page: older readings that are still on their way are dropped. */
function takeOwn(s: UndoSwitch): void {
  used = ++asked;
  answeredAt = Date.now();
  show(s);
  poll();
}

/** Whether a switch waits or starts now, as far as this page knows. With `point`: a switch to that point. */
export const switchWaits = (point?: string | null): boolean => isActive(shown) && (point === undefined || shown?.point === point);

/** Shows the switch that this browser asked for. `opener`: where the focus was before it went to "Cancel". */
export function watchSwitch(s: UndoSwitch | null, opener: HTMLElement | null): void {
  if (s) takeOwn(s);
  back = opener;
  focusedAt = performance.now();
}

function poll(): void {
  clearTimeout(pollTimer);
  if (document.hidden) return;
  pollTimer = setTimeout(() => {
    if (isActive(shown) || !state.live) void readUndo().then(poll);
    else poll();
  }, isActive(shown) ? ACTIVE_MS : IDLE_MS);
}

async function cancel(id: number): Promise<void> {
  cancelling = true;
  problem = "";
  renderUndo();
  const r = await postCancel(id);
  cancelling = false;
  if (r.ok) return takeOwn(r.data);
  if (r.status === 409) {
    late = id;
    await readUndo();
  } else if (shown?.id === id && isActive(shown)) {
    // No answer: it can have worked. The next reading says so; until then a new press tries again.
    problem = t("undo.cancel_failed", { e: r.error });
  }
  renderUndo();
  say();
}

function press(): void {
  const s = shown;
  if (!s) return;
  if (isActive(s)) {
    if (!cancelling && canCancel(s) && performance.now() - focusedAt >= DOUBLE_PRESS_MS) void cancel(s.id);
  } else if (performance.now() - endedAt >= DOUBLE_PRESS_MS) {
    closed = s.id;
    show(null);
  }
}

export function initUndo(): void {
  byId("undo-btn").addEventListener("click", press);
  document.addEventListener("visibilitychange", () => {
    void readUndo();
    poll();
  });
  // Another module read the control state: it can be older than what the bar shows, so the bar asks itself.
  bus.addEventListener("control-change", () => {
    if (state.control?.undo) void readUndo();
    else take(undefined);
  });
  poll();
}
