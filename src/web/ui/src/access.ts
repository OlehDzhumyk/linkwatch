// The access page `#access` (task 0569, docs/design/home-mode.md §5): the devices that wait, the code
// that a person types, the one device that the service finds for it, and "Let in". The page never gets
// a code from the service. It is no guard: the service refuses each action that is hidden here.

import type { WaitingDevice } from "./api/WaitingDevice.js";
import { forgetKeys, initKeys, keysKnown, onHost, renderKeys, takeKeys } from "./access_keys.js";
import { type Text, browserName, kindName, line, waitingFacts, why } from "./access_text.js";
import { type PostResult, fetchKeys, fetchWaiting, postApprove, postMatch, postReject } from "./client.js";
import { byId, el, patch } from "./dom.js";
import { loadHome, rereadHome } from "./home.js";
import { revokedText } from "./home_text.js";
import { t } from "./i18n.js";
import { loadControl } from "./measure.js";
import { type Tab, bus, state } from "./state.js";

/** The time between two lists: a person who stands beside the new device sees it soon, and an open
 * page costs two small requests. */
const POLL_MS = 3000;
/** The service takes the first 4 characters of a code or all 8 (`Typed::parse`). */
const CODE_LENGTHS: readonly number[] = [4, 8];

/** The device that the service found for a typed code. "Let in" takes this and nothing else. */
interface Match {
  code: string;
  device: WaitingDevice;
}

let waiting: WaitingDevice[] | null = null;
let match: Match | null = null;
/** The device that the choice "Full access" was made for: a match for another one starts with "View only". */
let choiceFor: string | null = null;
let result: Text | null = null;
let error: Text | null = null;
let listError: Text | null = null;
/** The number of the last change of the code: an answer for an older code is dropped. */
let change = 0;
/** The last match request got no answer: ask again when the connection is back. */
let askAgain = false;
/** An approval or a rejection runs: no second one starts. */
let busy = false;
/** The number of the running poll loop, 0 when the page is left or hidden. */
let loop = 0;
let loops = 0;
let timer: ReturnType<typeof setTimeout> | undefined;

/** This browser is known to have no right to the lists. With "full access for everyone" a browser without a
 * key has every right but this one (home-mode.md §3). */
const isRefused = (): boolean => (state.control !== null && state.control.access !== "owner") || state.home?.via === "everyone";
/** This browser is known to have the right: before that the page asks for no list. */
const isOwner = (): boolean => state.control !== null && state.homeKnown && !isRefused();

/** The view that opens for `tab`: a guest and a browser without a key get "Now", not the access page.
 * Before the first answers about control and home mode the page opens without its lists. */
export const allowedTab = (tab: Tab): Tab => (tab === "access" && isRefused() ? "now" : tab);

const codeField = (): HTMLInputElement => byId("acc-code", HTMLInputElement);
/** The typed code without the characters that the service ignores. It reads the letters itself. */
const typedCode = (): string => codeField().value.replace(/[\s-]/g, "");

/** Drops the match and its code; `text` says why there is none. */
function forgetMatch(text: Text | null = null): void {
  match = null;
  error = text;
  askAgain = false;
}

/** Each change of the code ends the match at once, before any answer. */
function codeChanged(): void {
  const mine = ++change;
  const code = typedCode();
  forgetMatch();
  if (code) result = null;
  renderRequest();
  if (CODE_LENGTHS.includes(code.length)) void findMatch(code, mine);
}

async function findMatch(code: string, mine: number): Promise<void> {
  const r = await postMatch(code);
  if (mine !== change) return;
  if (r.ok) {
    match = { code, device: r.data };
    if (choiceFor !== null && choiceFor !== r.data.id) viewOnly();
    choiceFor = r.data.id;
  } else {
    error = why(r, { 400: "acc.no_match", 404: "acc.no_match" });
    askAgain = r.status === 0;
  }
  renderRequest();
}

function viewOnly(): void {
  byId("acc-view", HTMLInputElement).checked = true;
}

function clearCode(): void {
  change += 1;
  codeField().value = "";
  viewOnly();
  choiceFor = null;
  forgetMatch();
}

/** Runs one approval or rejection, then shows the lists of now. */
async function act<T>(send: () => Promise<PostResult<T>>, done: (r: PostResult<T>) => void): Promise<void> {
  if (busy) return;
  busy = true;
  result = error = null;
  renderRequest();
  const r = await send();
  busy = false;
  done(r);
  renderRequest();
  byId(r.ok ? "acc-result" : "acc-error").focus();
  refresh();
}

async function letIn(): Promise<void> {
  const m = match;
  if (!m || typedCode() !== m.code) return;
  const kind = onHost() && byId("acc-full", HTMLInputElement).checked ? "full" : "view";
  const mine = change;
  await act(() => postApprove({ code: m.code, kind, id: m.device.id }), (r) => {
    const name = browserName(m.device.label);
    if (r.ok) {
      if (mine === change) clearCode();
      result = () => t("acc.let_in_done", { name, kind: kindName(kind) });
      return;
    }
    error = why(r, { 403: kind === "full" ? "acc.only_host" : "acc.err_load_again", 404: "acc.gone", 409: "acc.err_approve_409" });
    if (r.status === 404 && match === m) match = null;
  });
}

async function reject(d: WaitingDevice): Promise<void> {
  await act(() => postReject(d.id), (r) => {
    if (r.ok) {
      const mine = match ? match.device.id === d.id : waiting?.length === 1 && waiting[0]?.id === d.id;
      if (mine) clearCode();
      else if (!match) viewOnly();
      const key = r.data.blocked ? "acc.rejected" : "acc.rejected_free";
      result = () => t(key, { name: browserName(d.label) });
    } else error = why(r, { 403: "acc.err_not_owner", 404: "acc.err_reject_404" });
  });
}

function rejectButton(d: WaitingDevice): HTMLButtonElement {
  return el("button", { type: "button", class: "ctrl", "data-key": d.id, disabled: busy, text: t("acc.reject"),
    "aria-label": t("acc.reject") + ": " + browserName(d.label) + ", " + d.ip, onclick: () => void reject(d) });
}

/** With one row, or none, "Reject" stands beside "Let in" (`acc-reject`); each of several rows has its own. */
function waitingRow(d: WaitingDevice, _: number, all: readonly WaitingDevice[]): HTMLElement {
  return el("li", { "data-key": d.id },
    el("span", { class: "acc-who" }, el("strong", { text: browserName(d.label) }), el("span", { class: "muted", text: waitingFacts(d) })),
    all.length > 1 ? rejectButton(d) : null);
}

function title(n: number): string {
  if (n === 0) return t("acc.req_none");
  if (n === 1) return t("acc.req_one");
  return n < 5 ? t("acc.req_few", { n }) : t("acc.req_many", { n });
}

function renderRequest(): void {
  const list = waiting ?? [];
  line("acc-req-title", () => (waiting ? title(list.length) : t("acc.loading")));
  line("acc-req-hint", waiting && !list.length ? () => t("acc.none_hint") : null);
  patch(byId("acc-waiting"), ...list.map(waitingRow));
  // The list can be older than the match: "Reject" beside "Let in" means the device that is matched.
  const beside = list.length > 1 ? undefined : match?.device ?? list[0];
  patch(byId("acc-reject"), beside ? rejectButton(beside) : null);
  // A typed code stays on the page when the last device leaves: the text says what happened.
  byId("acc-form").hidden = !list.length && !typedCode();
  const m = match;
  line("acc-match", m && (() => t("acc.match", { name: browserName(m.device.label), ip: m.device.ip })));
  line("acc-error", error ?? listError);
  line("acc-result", result);
  const host = onHost();
  byId("acc-kind").hidden = !host;
  byId("acc-only-host").hidden = host || !keysKnown();
  const go = byId("acc-let-in", HTMLButtonElement);
  go.disabled = busy || !m;
  go.textContent = t(host ? "acc.let_in" : "acc.let_in_view");
}

export function renderAccess(): void {
  const home = state.home;
  line("acc-everyone", home?.everyone ? () => revokedText(home) : null);
  renderRequest();
  renderKeys();
}

function takeWaiting(r: PostResult<WaitingDevice[]>, before: Match | null): void {
  listError = r.ok ? null : why(r, { 403: "acc.err_not_owner" });
  if (!r.ok) {
    if (r.status !== 403) return;
    waiting = null;
    forgetMatch();
    return;
  }
  waiting = r.data;
  // Only a list that was asked for after the match can say that its device left.
  if (match && match === before && !waiting.some((d) => d.id === before.device.id)) forgetMatch(error ?? (() => t("acc.gone")));
  if (askAgain) codeChanged();
}

async function poll(mine: number): Promise<void> {
  if (!state.control) await loadControl();
  if (!state.homeKnown && !isRefused()) await loadHome();
  if (mine !== loop || isRefused()) return;
  if (isOwner()) {
    const before = match;
    const [devices, keys] = await Promise.all([fetchWaiting(), fetchKeys()]);
    if (mine !== loop) return;
    // First the keys: they say whether this is the host.
    takeKeys(keys);
    takeWaiting(devices, before);
    // The key of this browser ended: it is still in without one (403), or the page reads what it may do now.
    if (!keys.ok && (keys.status === 403 || keys.status === 401)) void loadHome();
  } else listError = () => t("acc.err_net");
  renderAccess();
  timer = setTimeout(() => void poll(mine), POLL_MS);
}

/** Starts a new loop: an answer of the old one is dropped. */
function refresh(): void {
  if (!loop) return;
  clearTimeout(timer);
  loop = ++loops;
  void poll(loop);
}

/** The page asks only while it is open and visible. After it is left, it keeps nothing. */
export function syncAccess(): void {
  const open = state.tab === "access" && !isRefused();
  if (!open) {
    waiting = null;
    result = listError = null;
    clearCode();
    forgetKeys();
    renderAccess();
  }
  const want = open && !document.hidden;
  if (want === loop > 0) return;
  if (want) {
    loop = ++loops;
    void poll(loop);
  } else {
    clearTimeout(timer);
    loop = 0;
  }
}

/** The answers about control and home mode: who this browser is. */
function rightsChanged(): void {
  byId("menu-access-link").hidden = !isOwner();
  if (allowedTab(state.tab) !== state.tab) bus.dispatchEvent(new CustomEvent("switch-tab", { detail: "now" }));
  else syncAccess();
}

export function initAccess(): void {
  initKeys(() => {
    rereadHome();
    refresh();
  });
  codeField().addEventListener("input", codeChanged);
  byId("acc-form").addEventListener("submit", (ev) => {
    ev.preventDefault();
    void letIn();
  });
  document.addEventListener("visibilitychange", syncAccess);
  bus.addEventListener("control-change", rightsChanged);
  bus.addEventListener("home-change", () => {
    // Each poll of home mode comes here: only a change of the rights starts the page again.
    if (byId("menu-access-link").hidden === isOwner() || allowedTab(state.tab) !== state.tab) rightsChanged();
    if (state.tab === "access") renderAccess();
  });
}
