// A MAC/BSSID shown as its last three octets (enough to tell radios apart, safer on a shared
// screen); a click shows the full value.
import { el } from "./dom.js";
import { t } from "./i18n.js";
/** Addresses the user chose to show in full (survives the live re-render). */
const revealed = new Set();
export function maskedMac(mac) {
    const parts = mac.split(":");
    const short = parts.length === 6 ? "…:" + parts.slice(3).join(":") : mac;
    const b = el("button", {
        type: "button",
        class: "mac-btn mono small",
        "data-key": "mac:" + mac,
        "aria-pressed": revealed.has(mac) ? "true" : "false",
        text: revealed.has(mac) ? mac : short,
        "aria-label": t("wifi.reveal"),
    });
    b.addEventListener("click", () => {
        if (revealed.has(mac))
            revealed.delete(mac);
        else
            revealed.add(mac);
        b.textContent = revealed.has(mac) ? mac : short;
        b.setAttribute("aria-pressed", revealed.has(mac) ? "true" : "false");
    });
    return b;
}
