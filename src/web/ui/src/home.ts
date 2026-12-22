// Home mode of this browser (task 0572, docs/design/home-mode.md §3, §6): asks the service for the state,
// sends the changes, and shows the badge of the top bar. The card is `home_card.ts`. The service decides
// what a browser may do. A network name, an address or a MAC goes only into the page as text.

import type { HomeResponse } from "./api/HomeResponse.js";
import { type HomeBody, type PostResult, fetchControl, fetchHome, postHome, saysNothing } from "./client.js";
import { byId } from "./dom.js";
import { HOME_OLD_MS, badgeOf, isOld } from "./home_text.js";
import { t } from "./i18n.js";
import { setKeyless } from "./keyless.js";
import { loadControl } from "./measure.js";
import { bus, isStale, state } from "./state.js";

/** The service reads the network every 5 s: a shorter time shows nothing new. */
const POLL_MS = 5_000;

/** The number of the last request: an answer to an older one is dropped. */
let last = 0;
let running: Promise<void> | null = null;
/** The number of the poll loop: one runs, and none while the page is hidden. */
let loop = 0;
let timer: ReturnType<typeof setTimeout> | undefined;
let oldTimer: ReturnType<typeof setTimeout> | undefined;

/** A reader without a sign-in (`[web] view = "open"`): `/api/home` answers 401, so the page does not ask.
 * It looks if this browser has access now: "full access for everyone" can start while the page is open. */
async function openReader(): Promise<boolean> {
  if (!state.control) await loadControl();
  if (state.control?.access !== "open") return false;
  const now = await fetchControl();
  if (!now || now.access === "open") return true;
  await loadControl();
  return false;
}

/** The last answer about control is older than this one. Without a key and with the choice off, this browser
 * has no access any more: it is a reader without a sign-in, or it goes to the sign-in page. */
const rightsChanged = (home: HomeResponse): boolean =>
  (home.via === "everyone" && !home.everyone) || (state.control !== null && (home.via === "view") !== (state.control.access === "view"));

function take(home: HomeResponse | null): void {
  state.home = home;
  state.homeKnown = true;
  state.homeAtMs = Date.now();
  // The page shows that the state is old at that time, also when no answer comes.
  clearTimeout(oldTimer);
  if (home) oldTimer = setTimeout(() => bus.dispatchEvent(new Event("home-change")), HOME_OLD_MS + 1);
  setKeyless(home !== null && home.via === "everyone" && home.everyone);
  bus.dispatchEvent(new Event("home-change"));
  // The rights of this browser changed: the control buttons and the menu follow.
  if (home && rightsChanged(home)) void loadControl();
}

async function read(mine: number): Promise<void> {
  const reader = await openReader();
  if (mine !== last) return;
  if (reader) return take(null);
  const r = await fetchHome();
  if (mine !== last) return;
  if (r.ok) take(r.data);
  else if (r.status === 401) await signedOut(mine);
  // No answer or a fault: the last state stays, and the page says when it is old.
  else if (!saysNothing(r)) take(null);
}

/** This browser has no key any more. The answer about control says if it may still read (`view = "open"`);
 * a 401 there opens the sign-in page or starts the wait of `keyless.ts`. */
async function signedOut(mine: number): Promise<void> {
  await loadControl();
  if (mine === last && state.control?.access === "open") take(null);
}

/** Reads the state; a second call while one runs gets the same answer. */
export function loadHome(): Promise<void> {
  if (running) return running;
  const mine = ++last;
  const r = read(mine).finally(() => { if (running === r) running = null; });
  running = r;
  return r;
}

/** Sends one change. The service refuses it with 409 when the network is not the one that the person saw.
 * After a failure the page reads the state of now and never sends the change again. */
export async function sendHome(body: HomeBody): Promise<PostResult<HomeResponse>> {
  dropAnswers();
  const r = await postHome(body);
  dropAnswers();
  if (r.ok) take(r.data);
  else await loadHome();
  return r;
}

/** An answer that is on its way can be older than a change. */
function dropAnswers(): void {
  last += 1;
  running = null;
}

/** After a change of the keys this browser can have other rights: they are not known until the next answer. */
export function rereadHome(): void {
  state.homeKnown = false;
  dropAnswers();
  void loadHome();
}

export function renderBadge(): void {
  const b = badgeOf(state.home);
  const badge = byId("home-badge");
  badge.hidden = !b;
  if (!b) return;
  // Old data keeps its words but loses its colour, as the verdict does.
  const old = isOld();
  byId("home-badge-pill").className = "pill " + (old || isStale() ? "neutral" : b.tone);
  byId("home-badge-text").textContent = b.text;
  byId("home-badge-short").textContent = b.short ?? "";
  byId("home-badge-also").textContent = b.also ?? "";
  badge.setAttribute("aria-label", [b.text, b.also, t("home.title"), old && t("home.old_mark")].filter(Boolean).join(". "));
}

async function poll(mine: number): Promise<void> {
  await loadHome();
  if (mine === loop) timer = setTimeout(() => void poll(mine), POLL_MS);
}

function sync(): void {
  clearTimeout(timer);
  loop += 1;
  if (!document.hidden) void poll(loop);
}

export function startHome(): void {
  document.addEventListener("visibilitychange", sync);
  bus.addEventListener("access-back", sync);
  sync();
}
