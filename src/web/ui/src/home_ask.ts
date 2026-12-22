// The two questions of home mode (task 0572, docs/design/home-mode.md §6 "Set up"): "make this network
// your home?" and "full access for everyone?". A question keeps the network that the person sees and its
// `seen`. When the network of now is another one, "Yes" is off: the person must not confirm unseen things.

import type { HomeDetails } from "./api/HomeDetails.js";
import type { HomeOffer } from "./api/HomeOffer.js";
import type { SavedHome } from "./api/SavedHome.js";
import { line } from "./access_text.js";
import type { HomeBody } from "./client.js";
import { byId, el, patch } from "./dom.js";
import { reasonOf, wifiName, wifiNames } from "./home_text.js";
import { t } from "./i18n.js";
import { state } from "./state.js";

type Question =
  | { readonly kind: "home"; readonly offer: HomeOffer; readonly details: HomeDetails }
  | { readonly kind: "everyone"; readonly saved: SavedHome };

let asked: Question | null = null;

export const isAsked = (): boolean => asked !== null;
export const dropQuestion = (): void => { asked = null; };

/** False: there is nothing to confirm any more. */
export function ask(kind: Question["kind"]): boolean {
  const d = state.home?.details;
  if (state.home?.via !== "host" || !d) return false;
  if (kind === "home") asked = d.offer && { kind, offer: d.offer, details: d };
  else asked = d.saved && { kind, saved: d.saved };
  return asked !== null;
}

/** The body of "Yes"; null while the network of now is not the one of the question. */
export function answer(): HomeBody | null {
  const now = state.home?.via === "host" ? state.home.details : undefined;
  if (!asked || !now) return null;
  if (asked.kind === "home") return now.offer?.seen === asked.offer.seen ? { on: true, seen: asked.offer.seen } : null;
  return now.saved?.seen === asked.saved.seen ? { everyone: true, seen: asked.saved.seen } : null;
}

type Row = readonly [string, string];

/** The network that "Yes" saves, and what of it is connected now. */
function offerRows({ offer, details }: { offer: HomeOffer; details: HomeDetails }): Row[] {
  const mine = details.networks.filter((n) => n.router_mac === offer.router_mac && !n.blocker);
  const ip = mine.find((n) => n.router_ip)?.router_ip;
  const now = new Set(mine.map((n) => n.ssid));
  return [
    ...offer.ssids.map((name): Row => ["Wi-Fi", now.has(name) ? t("home.with_password", { name: wifiName(name) }) : wifiName(name)]),
    ...(mine.some((n) => n.role === "ethernet") ? [[t("home.cable"), t("home.same_router")] as const] : []),
    ...(offer.change === "new_router" && details.saved?.router_mac ? [[t("home.router_before"), details.saved.router_mac] as const] : []),
    [t("home.router"), [ip, offer.router_mac].filter(Boolean).join(", ")],
  ];
}

const savedRows = (s: SavedHome): Row[] =>
  [...(s.ssids.length ? [["Wi-Fi", wifiNames(s.ssids)] as const] : []), [t("home.router"), s.router_mac ?? ""]];

export function renderQuestion(busy: boolean): void {
  const q = asked;
  if (!q) return;
  const newRouter = q.kind === "home" && q.offer.change === "new_router";
  line("home-ask-title", () => t(q.kind === "everyone" ? "home.all_q" : newRouter ? "home.router_q" : "home.confirm_q"));
  line("home-ask-text", () => t(q.kind === "everyone" ? "home.all_hint" : newRouter ? "home.router_text" : "home.confirm_text"));
  line("home-ask-more", q.kind === "everyone" ? () => t("home.all_warn") : newRouter ? () => t("home.router_fake") : null);
  const rows = q.kind === "home" ? offerRows(q) : savedRows(q.saved);
  patch(byId("home-ask-net"), ...rows.flatMap(([k, v]) => [el("dt", { text: k }), el("dd", { text: v })]));
  const out = q.kind === "home" ? q.details.networks.map(reasonOf).filter((r) => r !== null) : [];
  byId("home-ask-out").hidden = !out.length;
  patch(byId("home-ask-reasons"), ...out.map((text) => el("li", { text })));
  line("home-ask-ends", q.kind === "home" && state.home?.everyone ? () => t("home.ends_all") : null);
  const can = answer() !== null;
  line("home-ask-changed", can || busy ? null : () => t("home.changed"));
  const yes = byId("home-ask-yes", HTMLButtonElement);
  yes.disabled = busy || !can;
  yes.textContent = t(q.kind === "everyone" ? "home.all_yes" : newRouter ? "home.router_yes" : "home.confirm_yes");
  byId("home-ask-no", HTMLButtonElement).disabled = busy;
}
