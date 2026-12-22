// A browser without a key ("full access for everyone", task 0572, docs/design/home-mode.md §6). Its access
// stops when the choice ends, and also for some seconds when the Wi-Fi of the measuring computer has a
// fault. So the first 401 does not open the sign-in page: the page asks again for `WAIT_MS`.
import { fetchHome, openSignIn, saysNothing, setSignInHold } from "./client.js";
import { byId } from "./dom.js";
import { loadControl } from "./measure.js";
import { bus, state } from "./state.js";
/** A fault of some seconds and the next two reads of the network (one each 5 s) fit into it. */
const WAIT_MS = 30_000;
/** Access is back soon after the read that sees the home network again. */
const ASK_MS = 2_000;
/** This browser is in without a key. */
let keyless = false;
/** The time of the first 401 of a stop; null while there is access. */
let since = null;
/** False also when the choice "everyone" is known to be off: then waiting does not help. */
export function setKeyless(on) {
    keyless = on;
}
/** A 401 came. True: the page stays and asks again. */
function hold() {
    if (!keyless)
        return false;
    if (since === null) {
        since = Date.now();
        byId("keyless-wait").hidden = false;
        setTimeout(() => void ask(), ASK_MS);
    }
    return true;
}
function endWait() {
    since = null;
    byId("keyless-wait").hidden = true;
}
async function ask() {
    if (since === null)
        return;
    const r = await fetchHome();
    // No answer says nothing about the access: the sign-in page would not load either.
    if (!r.ok && saysNothing(r))
        return askLater();
    if (!r.ok && r.status === 401)
        return Date.now() - since < WAIT_MS ? askLater() : giveUp();
    // Also a 403: this service has no home mode now, so the access is not a question of it.
    endWait();
    bus.dispatchEvent(new Event("access-back"));
}
function askLater() {
    setTimeout(() => void ask(), ASK_MS);
}
/** With `[web] view = "open"` the page stays: everyone may read it without a sign-in. */
async function giveUp() {
    await loadControl();
    keyless = false;
    endWait();
    if (state.control?.access === "open")
        bus.dispatchEvent(new Event("access-back"));
    else
        openSignIn();
}
export function initKeyless() {
    setSignInHold(hold);
    byId("keyless-sign-in").addEventListener("click", openSignIn);
}
