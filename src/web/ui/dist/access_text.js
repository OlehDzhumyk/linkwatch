// Texts of the access page (task 0569) that both of its cards use. Every value from a device or the
// service goes into the page as text (dom.ts).
import { byId } from "./dom.js";
import { fmtDur } from "./format.js";
import { getLang, t } from "./i18n.js";
/** Shows a message line, or hides it without one. */
export function line(id, text) {
    const p = byId(id);
    const now = text?.() ?? "";
    // The same text again would make a screen reader read it at each poll.
    if (p.textContent !== now)
        p.textContent = now;
    p.hidden = !now;
}
export const browserName = (label) => label || t("acc.unknown_browser");
export const kindName = (k) => t(k === "view" ? "acc.view" : "acc.full");
/** "192.0.2.34, Wi-Fi home, waits 20 s". */
export function waitingFacts(d) {
    const path = d.path && (d.path.network ? t("acc.on_wifi", { name: d.path.network }) : d.path.iface);
    return [d.ip, path, t("acc.waits", { d: fmtDur(d.age_s) })].filter(Boolean).join(", ");
}
/** The day of the last use (`YYYY-MM-DD`), or that there was none. */
export function lastUse(day) {
    if (!day)
        return t("acc.not_used");
    const d = new Date(day + "T00:00:00");
    return t("acc.last_used", { day: isNaN(d.getTime()) ? day : d.toLocaleDateString(getLang(), { month: "short", day: "numeric" }) });
}
/** The texts of the causes that the service names. */
const PROBLEMS = { not_home: "acc.err_not_home", old_sign_in: "acc.err_load_again" };
const isProblem = (code) => code !== undefined && Object.hasOwn(PROBLEMS, code);
/** Why a request failed. A cause that the service names comes first. `own`: the texts of this action for its answers. */
export function why(f, own = {}) {
    const key = isProblem(f.code) ? PROBLEMS[f.code] : own[f.status];
    if (key)
        return () => t(key);
    switch (f.status) {
        case 0:
            return () => t("acc.err_net");
        case 401:
            return () => t("acc.err_signed_out");
        case 429:
            return () => t("acc.err_wait");
        default:
            return () => t("acc.err_other", { err: f.error });
    }
}
