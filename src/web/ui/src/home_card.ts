// The card "Home mode" and the offer on the "Now" view (task 0572, docs/design/home-mode.md §3, §6). The
// badge and the menu open the card. Only the measuring computer shows what gives access: "Turn on", the new
// router, "for everyone". The service refuses them elsewhere; this page only leaves them out.

import type { HomeResponse } from "./api/HomeResponse.js";
import { type Text, line } from "./access_text.js";
import { askRevokeAll } from "./access_keys.js";
import type { HomeBody } from "./client.js";
import { byId, el, patch } from "./dom.js";
import { renderBadge, sendHome } from "./home.js";
import { answer, ask, dropQuestion, isAsked, renderQuestion } from "./home_ask.js";
import { everyoneText, homeWhy, isOld, pillOf, reasonOf, savedLine, wifiName } from "./home_text.js";
import { t } from "./i18n.js";
import { bus, state } from "./state.js";
import { type DialogHandle, ignoreDoubleClick, wireDialog } from "./ui.js";

let dialog: DialogHandle | null = null;
/** Called when other buttons take the place of the old ones. */
let settle = (): void => {};
/** "Cancel" of a question that the "Now" view opened closes the card too. */
let fromNow = false;
/** A change runs: no second one starts. */
let busy = false;
let done: Text | null = null;
let error: Text | null = null;
/** What `done` says is true for this state only: another browser can change it. */
let doneFor = "";
/** "No" of this page: how to come back to the offer. */
let declined: Text | null = null;
let declinedIn: HomeResponse["state"] | null = null;

const onHost = (h: HomeResponse | null): boolean => h?.via === "host";
const mode = (): string => (state.home?.state === "off") + "/" + state.home?.everyone;

/** What a confirmation on this browser would change. The service names a network that is home already, too:
 * only a Wi-Fi name that is not saved is a change then. */
function change(h: HomeResponse): "first" | "add" | "new_router" | null {
  const { offer, saved } = h.details ?? {};
  if (!onHost(h) || !offer) return null;
  if (offer.change === "same") return offer.ssids.some((s) => !saved?.ssids.includes(s)) ? "add" : null;
  return offer.change === "other_network" ? null : offer.change;
}

/** The question of the "Now" view. Never for a state that is not known, nor after "No". */
function offerNow(h: HomeResponse | null): "first" | "new_router" | null {
  if (!h?.details || h.details.bad_file || h.details.offer?.declined !== false) return null;
  const c = change(h);
  return (c === "first" && h.state === "off") || (c === "new_router" && h.state === "router_changed") ? c : null;
}

function stateText(h: HomeResponse): string {
  const host = onHost(h);
  switch (h.state) {
    case "off":
      // The text of the change says it already.
      if (done) return "";
      if (!host) return t("home.off_other");
      return t(h.details?.bad_file ? "home.bad_file" : "home.off");
    case "home":
      return h.details?.saved ? savedLine(h.details.saved) : t("home.home_view");
    case "away":
      return t(host ? "home.away" : "home.away_other");
    case "router_changed":
      return host ? t("home.router_text") + " " + t("home.router_fake") : t("home.router_other");
    case "unknown":
      return t("home.unknown");
  }
}

function noteText(h: HomeResponse): Text | null {
  if (h.state === "home" && h.via !== "view") return () => t("home.offer_text");
  if (h.state === "off" && change(h) === "first") return () => t("home.offer_text");
  if (h.state === "away" && onHost(h) && h.details?.offer?.change === "other_network") return () => t("home.moved");
  return null;
}

/** Why a network is not home, where that is the question. */
function reasons(h: HomeResponse): string[] {
  const nets = h.details?.networks ?? [];
  const of = (list: typeof nets): string[] => list.map(reasonOf).filter((r) => r !== null);
  if (h.state === "off" && onHost(h) && !h.details?.offer) return nets.length ? of(nets) : [t("home.no_networks")];
  if (h.state === "unknown") return of(nets.filter((n) => n.state === "unknown"));
  return h.state === "away" && onHost(h) ? of(nets.filter((n) => n.blocker === "no_password")) : [];
}

function show(id: string, on: boolean): void {
  byId(id).hidden = !on;
  byId(id, HTMLButtonElement).disabled = busy;
}

function renderButtons(h: HomeResponse): void {
  const c = change(h);
  const hostOff = onHost(h) && h.state === "off";
  show("home-on", c !== null);
  byId("home-on").textContent = c === "new_router" ? t("home.router_yes")
    : c === "add" ? t("home.add", { name: wifiName(h.details?.offer?.ssids.find((s) => !h.details?.saved?.ssids.includes(s)) ?? "") })
    : t(done && h.state === "off" ? "home.on_again" : "home.turn_on");
  show("home-not-new", offerNow(h) === "new_router");
  show("home-off", h.via !== "view" && h.state !== "off");
  // Two buttons that say only "Turn off" are not clear.
  byId("home-off").textContent = t(h.everyone ? "home.turn_off_mode" : "home.turn_off");
  show("home-devices", (h.via === "host" || h.via === "full") && !hostOff);
  show("home-revoke", hostOff && done !== null);
}

/** "Full access for everyone": who gets in now, its end, and on the host the choice. */
function renderEveryone(h: HomeResponse): void {
  byId("home-all").hidden = !h.everyone;
  line("home-all-text", () => everyoneText(h));
  line("home-all-me", h.via === "everyone" ? () => t("home.all_me") : null);
  show("home-all-off", h.via !== "view");
  byId("home-choice").hidden = !onHost(h) || h.state === "off" || !h.details?.saved;
  for (const [id, on] of [["home-only", !h.everyone], ["home-everyone", h.everyone]] as const) {
    const radio = byId(id, HTMLInputElement);
    radio.checked = on;
    radio.disabled = busy;
  }
}

function renderCard(h: HomeResponse): void {
  const pill = pillOf(h.state);
  byId("home-pill").className = "pill " + pill.tone;
  line("home-pill", () => pill.text);
  line("home-done", done);
  line("home-error", error);
  line("home-old", isOld() ? () => t("home.old") : null);
  line("home-text", () => stateText(h));
  line("home-note", noteText(h));
  patch(byId("home-reasons"), ...reasons(h).map((text) => el("li", { text })));
  renderButtons(h);
  renderEveryone(h);
}

function renderNowBox(h: HomeResponse | null): void {
  const offer = offerNow(h);
  if (offer || h?.state !== declinedIn) declined = null;
  byId("home-now").hidden = !offer;
  line("home-now-note", declined);
  if (!offer) return;
  const first = offer === "first";
  line("home-now-title", () => t(first ? "home.offer" : "home.badge_router"));
  line("home-now-text", () => (first ? t("home.offer_text") : t("home.router_text") + " " + t("home.router_fake")));
  line("home-now-error", error);
  byId("home-now-yes").textContent = t(first ? "home.offer_yes" : "home.router_yes");
  byId("home-now-no").textContent = t(first ? "home.offer_no" : "home.router_no");
  for (const id of ["home-now-yes", "home-now-no"]) byId(id, HTMLButtonElement).disabled = busy;
}

export function renderHome(): void {
  const h = state.home;
  if (done && doneFor !== mode()) done = null;
  renderBadge();
  byId("menu-home-link").hidden = !h?.details;
  renderNowBox(h);
  if (!h) {
    dialog?.close();
    return;
  }
  renderCard(h);
  const question = isAsked();
  byId("home-card").hidden = question;
  byId("home-ask").hidden = !question;
  byId("home-dialog").setAttribute("aria-labelledby", question ? "home-ask-title" : "home-title");
  renderQuestion(busy);
}

function openCard(): void {
  dropQuestion();
  done = error = null;
  renderHome();
  settle();
  dialog?.open(byId("home-title"));
}

function openQuestion(kind: "home" | "everyone", now = false): void {
  if (busy) return;
  done = error = null;
  fromNow = now;
  const open = ask(kind);
  renderHome();
  settle();
  if (open) dialog?.open(byId("home-ask-title"));
}

function cancel(): void {
  if (busy) return;
  dropQuestion();
  if (fromNow) dialog?.close();
  renderHome();
  settle();
  if (!fromNow) byId("home-title").focus();
}

/** Sends one change and says how it ended. The focus goes to that text: the button can be gone. */
async function act(body: HomeBody, text: Text): Promise<boolean> {
  if (busy) return false;
  busy = true;
  done = error = null;
  renderHome();
  const r = await sendHome(body);
  busy = false;
  dropQuestion();
  if (r.ok) [done, doneFor] = [text, mode()];
  else error = homeWhy(r, "on" in body ? body.on : "decline" in body || body.everyone);
  renderHome();
  settle();
  if (byId("home-dialog", HTMLDialogElement).open) byId(r.ok ? "home-done" : "home-error").focus();
  return r.ok;
}

function confirm(): void {
  const body = answer();
  if (!body) return;
  const key = !("on" in body) ? (state.home?.state === "home" ? "home.done_all" : "home.done_all_later") : state.home?.everyone ? "home.done_on_ends_all" : "home.done_on";
  void act(body, () => t(key));
}

async function decline(): Promise<void> {
  const router = offerNow(state.home) === "new_router";
  const text: Text = () => t(router ? "home.declined_router" : "home.declined");
  if (!(await act({ decline: true }, text)) || byId("home-dialog", HTMLDialogElement).open) return;
  done = null;
  declined = text;
  declinedIn = state.home?.state ?? null;
  renderHome();
  byId("home-now-note").focus();
}

const turnOff = (): void => void act({ on: false }, () => t("home.done_off"));
const everyoneOff = (): void => void act({ everyone: false }, () => t("home.done_all_off"));

/** Closes the card and opens the access page. */
function toDevices(): void {
  dialog?.close();
  bus.dispatchEvent(new CustomEvent("switch-tab", { detail: "access" }));
}

/** The browser gives the focus back to what opened the card. A button that is gone cannot take it. */
function closed(): void {
  dropQuestion();
  done = error = null;
  renderHome();
  setTimeout(() => {
    if (document.activeElement === document.body) byId(byId("home-badge").hidden ? "menu-btn" : "home-badge").focus();
  }, 0);
}

export function initHome(): void {
  settle = ignoreDoubleClick(byId("home-dialog", HTMLDialogElement));
  dialog = wireDialog(byId("home-dialog", HTMLDialogElement), closed);
  const press: readonly (readonly [string, () => void])[] = [
    ["home-badge", openCard],
    // The menu closes: the focus comes back to its button.
    ["menu-home-link", () => { byId("menu-btn").focus(); openCard(); }],
    ["home-close", () => dialog?.close()],
    ["home-on", () => openQuestion("home")],
    ["home-not-new", () => void decline()],
    ["home-off", turnOff],
    ["home-devices", toDevices],
    ["home-revoke", () => { toDevices(); askRevokeAll(); }],
    ["home-all-off", everyoneOff],
    ["home-ask-no", cancel],
    ["home-ask-yes", confirm],
    ["home-now-yes", () => openQuestion("home", true)],
    ["home-now-no", () => void decline()],
  ];
  for (const [id, f] of press) byId(id).addEventListener("click", f);
  byId("home-everyone").addEventListener("change", () => openQuestion("everyone"));
  byId("home-only").addEventListener("change", () => { if (state.home?.everyone) everyoneOff(); });
  bus.addEventListener("home-change", renderHome);
}
