// The devices with access (task 0569, docs/design/home-mode.md §3, §5): the list, "Revoke", and on
// the host "Revoke all" and "End old sign-ins". The service decides what a browser may end; this card
// only leaves out the buttons that it would refuse.

import type { DeviceKey } from "./api/DeviceKey.js";
import type { Revoked } from "./api/Revoked.js";
import { type Text, browserName, kindName, lastUse, line, why } from "./access_text.js";
import { type PostResult, postRevoke } from "./client.js";
import { byId, el, patch } from "./dom.js";
import { t } from "./i18n.js";
import { type DialogHandle, ignoreDoubleClick, wireDialog } from "./ui.js";

let keys: DeviceKey[] | null = null;
let listError: Text | null = null;
let result: Text | null = null;
let error: Text | null = null;
/** A revoke runs: no second one starts. */
let busy = false;
let question: DialogHandle | null = null;
let settle = (): void => {};
/** Reads the lists again after a change (`access.ts`). */
let refresh = (): void => {};

/** This browser is on the measuring computer. A `host` key counts only there, so the own key says it. */
export const onHost = (): boolean => keys?.some((k) => k.own && k.kind === "host") ?? false;

/** The first answer about the keys came: before it the page does not know where it is open. */
export const keysKnown = (): boolean => keys !== null;

export function takeKeys(r: PostResult<DeviceKey[]>): void {
  listError = r.ok ? null : why(r, { 403: "acc.err_not_owner" });
  if (r.ok) keys = r.data;
  else if (r.status === 403) keys = null;
}

export function forgetKeys(): void {
  keys = null;
  listError = result = error = null;
  question?.close();
}

/** The rule of the service (home-mode.md §3). The key of the host browser has no button, as in the
 * mockup: this browser gives every other one its access. */
const canRevoke = (k: DeviceKey): boolean => (onHost() ? !k.own : k.own || k.kind === "view");

function keyName(k: DeviceKey): string {
  if (!k.own) return browserName(k.label);
  return t(k.kind === "host" ? "acc.this_computer" : "acc.this_device");
}

function facts(k: DeviceKey): string {
  return [
    k.own ? browserName(k.label) : null,
    k.name,
    k.kind === "host" && !k.own ? t("acc.on_computer") : null,
    k.own ? t("acc.now_here") : lastUse(k.last_used),
  ].filter(Boolean).join(", ");
}

/** Names the devices that lose their access together with `k`, for a person who thinks about its button. */
function takesAlong(k: DeviceKey): string | null {
  const names = (keys ?? []).filter((o) => o.approved_by === k.name).map((o) => browserName(o.label) + " (" + o.name + ")");
  return names.length && canRevoke(k) ? t("acc.takes_along", { names: names.join(", ") }) : null;
}

function row(k: DeviceKey): HTMLElement {
  const along = takesAlong(k);
  const label = t(k.own ? "acc.sign_out" : "acc.revoke");
  const button = canRevoke(k)
    ? el("button", { type: "button", class: "ctrl acc-out", disabled: busy, text: label,
        "aria-label": label + ": " + [keyName(k), k.name, along].filter(Boolean).join(", "), onclick: () => void revokeOne(k) })
    : null;
  return el("li", { "data-key": k.name },
    el("span", { class: "acc-who" }, el("strong", { text: keyName(k) }), el("span", { class: "muted", text: facts(k) }),
      along ? el("span", { class: "muted", text: along }) : null),
    el("span", { class: "pill neutral", text: kindName(k.kind) }),
    button);
}

export function renderKeys(): void {
  const list = keys ?? [];
  patch(byId("acc-keys"), ...[...list].sort((a, b) => Number(b.own) - Number(a.own)).map(row));
  const host = onHost();
  const others = list.some((k) => !k.own);
  line("acc-keys-note", !keys ? null
    : !list.some((k) => k.own) ? () => t("acc.no_own_key")
    : !others ? () => t("acc.no_other")
    : !host && list.some((k) => !canRevoke(k)) ? () => t("acc.revoke_host_only")
    : null);
  line("acc-keys-error", error ?? listError);
  line("acc-keys-result", result);
  byId("acc-host").hidden = !host;
  for (const id of ["acc-all", "acc-old", "acc-all-yes"]) byId(id, HTMLButtonElement).disabled = busy;
}

/** Sends one revoke and says how it ended. The focus goes to the result: the button can be gone. */
async function revoke(body: Parameters<typeof postRevoke>[0], done: (n: number, everyoneStays: boolean) => Text): Promise<void> {
  if (busy) return;
  busy = true;
  result = error = null;
  renderKeys();
  const r: PostResult<Revoked> = await postRevoke(body);
  busy = false;
  if (r.ok) result = done(r.data.revoked, r.data.everyone_stays);
  else error = why(r, { 403: "acc.err_revoke_403", 404: "acc.err_revoke_404" });
  renderKeys();
  byId(r.ok ? "acc-keys-result" : "acc-keys-error").focus();
  refresh();
}

function revokeOne(k: DeviceKey): Promise<void> {
  const name = browserName(k.label) + ", " + k.name;
  return revoke({ name: k.name }, (n) => () =>
    n > 1 ? t("acc.revoked_with", { name, n: n - 1 }) : t("acc.revoked", { name }));
}

/** Asks the question of "Revoke all"; the card of home mode has this button too. */
export function askRevokeAll(): void {
  settle();
  question?.open(byId("acc-all-no"));
}

export function initKeys(reload: () => void): void {
  refresh = reload;
  settle = ignoreDoubleClick(byId("acc-all-dialog", HTMLDialogElement));
  question = wireDialog(byId("acc-all-dialog", HTMLDialogElement));
  byId("acc-all").addEventListener("click", askRevokeAll);
  byId("acc-all-no").addEventListener("click", () => question?.close());
  byId("acc-all-yes").addEventListener("click", () => {
    question?.close();
    void revoke({ all: true }, (n, everyoneStays) => () => t(everyoneStays ? "acc.revoked_all_everyone_stays" : "acc.revoked_all", { n }));
  });
  byId("acc-old").addEventListener("click", () => void revoke({ old_sign_ins: true }, () => () => t("acc.old_ended")));
}
