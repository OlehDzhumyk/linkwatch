// Texts of home mode (task 0572, docs/design/home-mode.md §8 item 8). The name of a Wi-Fi comes from
// whoever runs the access point: it goes into the page as text, without characters that hide or turn it.

import type { HomeBlocker } from "./api/HomeBlocker.js";
import type { HomeNetwork } from "./api/HomeNetwork.js";
import type { HomeResponse } from "./api/HomeResponse.js";
import type { HomeState } from "./api/HomeState.js";
import type { SavedHome } from "./api/SavedHome.js";
import { type Text, why } from "./access_text.js";
import type { Failed } from "./client.js";
import { fmtDur } from "./format.js";
import { type MsgKey, getLang, t } from "./i18n.js";
import { state } from "./state.js";

export interface Mark {
  readonly tone: "ok" | "info" | "warn" | "neutral";
  readonly text: string;
  /** What also counts now; only wide pages show it. A screen reader always reads it. */
  readonly also?: string;
  /** In place of `text` on a narrow page, with the words of `also`. */
  readonly short?: string;
}

const STATE: Readonly<Record<HomeState, readonly [Mark["tone"], MsgKey]>> = {
  off: ["neutral", "home.pill_off"],
  home: ["ok", "home.badge_home"],
  away: ["warn", "home.badge_away"],
  router_changed: ["warn", "home.badge_router"],
  unknown: ["neutral", "home.pill_unknown"],
};

/** The mark of the top bar; null: none. While everyone has full access, each page says so in each state. Only
 * the state of the host says that nobody gets in now, and only while it is not old. Another device has the
 * state of its own request: through a VPN it is not at home, but the home network is open to all. */
export function badgeOf(home: HomeResponse | null): Mark | null {
  if (!home) return null;
  const [tone, key] = STATE[home.state];
  if (home.everyone && home.state === "home") return { tone: "info", text: t("home.badge_all") };
  if (home.everyone) {
    const also = t(home.state === "unknown" ? "home.badge_unknown" : key);
    return { tone: "warn", text: t("home.badge_all"), also, ...(home.via === "host" && !isOld() && { short: also }) };
  }
  return home.state === "off" || home.state === "unknown" ? null : { tone, text: t(key) };
}

/** Three polls of 5 s without a good answer, and the time of the last one. */
export const HOME_OLD_MS = 16_000;

/** The state of home mode is old: another browser or the command can have changed it since. */
export const isOld = (): boolean => state.home !== null && Date.now() - state.homeAtMs > HOME_OLD_MS;

/** Who gets in without a sign-in while the choice "everyone" is on. The state of the host is the best one of its
 * networks, so when it is not `home` nobody does. For another device it is only that of its own request. */
export function everyoneText(h: HomeResponse): string {
  if (h.state === "home" || h.via !== "host") return t("home.all_text");
  return t(h.state === "unknown" ? "home.all_unknown" : "home.all_not_now");
}

/** The same on the access page: a revoked device is not out while the choice is on. */
export function revokedText(h: HomeResponse): string {
  if (h.state === "home") return t("home.access_page");
  return t(h.via !== "host" ? "home.access_page_other" : h.state === "unknown" ? "home.access_page_unknown" : "home.access_page_not_now");
}

/** The mark of the card: at home it says "On", as the badge says "Home" already. */
export function pillOf(state: HomeState): Mark {
  const [tone, key] = STATE[state];
  return { tone, text: t(state === "home" ? "home.pill_on" : key) };
}

/** A name in quotes. Control and format characters can hide a part of it or turn its direction. */
export const wifiName = (name: string): string => t("home.quoted", { name: name.replace(/[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]/gu, "?") });
export const wifiNames = (names: readonly string[]): string => names.map(wifiName).join(", ");

/** "Wi-Fi “TestNet” and cable, since December 20." A cable to the saved router is always at home. */
export function savedLine(saved: SavedHome): string {
  const net = saved.ssids.length ? t("home.wifi_and_cable", { names: wifiNames(saved.ssids) }) : t("home.cable");
  return saved.confirmed ? t("home.since", { net, day: dayText(saved.confirmed) }) : net + ".";
}

function dayText(day: string): string {
  const d = new Date(day + "T00:00:00");
  if (isNaN(d.getTime())) return day;
  const year = d.getFullYear() === new Date().getFullYear() ? {} : { year: "numeric" as const };
  return d.toLocaleDateString(getLang(), { month: "long", day: "numeric", ...year });
}

const BLOCKERS: Readonly<Record<HomeBlocker, MsgKey>> = {
  old_facts: "home.no_facts",
  not_connected: "home.no_link",
  permanent_router: "home.no_permanent",
  router_unknown: "home.no_router",
  other_kind: "home.no_kind",
  name_unknown: "home.no_name",
  no_password: "home.no_password",
  security_unknown: "home.no_security",
  other_router: "home.no_other_router",
};

export const pathName = (n: HomeNetwork): string =>
  n.role === "wifi" ? (n.ssid ? "Wi-Fi " + wifiName(n.ssid) : "Wi-Fi") : n.role === "ethernet" ? t("home.cable") : n.iface;

/** `fmtDur` cuts the seconds of a time of minutes: "at the latest" must not come too early. */
const roundUp = (s: number): number => (s < 60 ? s : Math.ceil(s / 60) * 60);

/** Why this path cannot be home; null when it can. */
export function reasonOf(n: HomeNetwork): string | null {
  if (!n.blocker) return null;
  const scan = n.blocker !== "security_unknown" ? ""
    : " " + (n.next_scan_s === null ? t("home.no_scan") : t("home.next_scan", { d: fmtDur(roundUp(n.next_scan_s)) }));
  return pathName(n) + ": " + t(BLOCKERS[n.blocker]) + scan;
}

/** Why a change failed. `change`: it is one that only the measuring computer makes. */
export function homeWhy(f: Failed, change: boolean): Text {
  return why(f, { 0: "home.err_net", 403: change ? "home.err_host" : "acc.err_not_owner", 409: "home.err_changed" });
}
