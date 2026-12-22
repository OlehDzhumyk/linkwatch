// Small shared UI primitives used across multiple views.

import { byId, el } from "./dom.js";
import { t } from "./i18n.js";
import { type TipKey, tip } from "./tips.js";

/** One key/value row of a <dl class="kv">, with an optional ⓘ tip and a tone class on the value. */
export function kv(dl: HTMLDListElement, k: string, v: string | Node, cls?: string, tkey?: TipKey): void {
  dl.append(
    tkey ? el("dt", { class: "tip-dt" }, k, tip(tkey)) : el("dt", { text: k }),
    el("dd", { class: cls }, v),
  );
}

/** Uniform empty state: always explains what is missing and why/what next. */
export function emptyState(title: string, hint?: string, action?: HTMLElement): HTMLElement {
  return el("div", { class: "empty-state" },
    el("strong", { text: title }),
    hint ? el("span", { text: hint }) : null,
    action ?? null);
}

/** Inline error banner with a translated Retry button. */
export function errorState(message: string, onRetry: () => void): HTMLElement {
  return el("div", { class: "msg bad small err-row" },
    el("span", { text: message }),
    el("button", { type: "button", class: "ctrl", text: t("err.retry"), onclick: onRetry }));
}

/** Remembers a <details id="..."> open state across reloads. */
export function initDisclosurePersistence(id: string): void {
  const det = byId(id);
  if (!(det instanceof HTMLDetailsElement)) return;
  const key = "lw-disc:" + id;
  try {
    const saved = localStorage.getItem(key);
    if (saved === "1") det.open = true;
    else if (saved === "0") det.open = false;
  } catch { /* storage may be unavailable */ }
  det.addEventListener("toggle", () => {
    try { localStorage.setItem(key, det.open ? "1" : "0"); } catch { /* ignore */ }
  });
}

export interface DialogHandle {
  open(focusEl?: HTMLElement): void;
  /** Closes it. The focus goes to `next`, else back to the trigger; the answer is the trigger. */
  close(next?: HTMLElement): HTMLElement | null;
}

/** The longest time between the two clicks of a double click in the usual desktops. */
const DOUBLE_CLICK_MS = 500;

/** The second click of a double click must not press what took the place of the first button, nor the page
 * around the dialog. Returns the function that marks such a change. A key press has `detail` 0 and always
 * counts. The time is that of the click, not that of its handler: a busy page handles it late. Call it before
 * `wireDialog`, so that it comes before the click on the backdrop. */
export function ignoreDoubleClick(dlg: HTMLDialogElement): () => void {
  let changed = -Infinity;
  dlg.addEventListener("click", (ev) => {
    if (!ev.detail || ev.timeStamp - changed >= DOUBLE_CLICK_MS) return;
    ev.preventDefault();
    ev.stopImmediatePropagation();
  }, true);
  return () => { changed = performance.now(); };
}

/** Wires a native modal <dialog>: backdrop click closes it and focus returns to the trigger. */
export function wireDialog(dlg: HTMLDialogElement, onClose?: () => void): DialogHandle {
  let opener: HTMLElement | null = null;
  dlg.addEventListener("click", (ev) => {
    if (ev.target === dlg) dlg.close();
  });
  dlg.addEventListener("close", () => {
    onClose?.();
    if (opener && opener.isConnected) opener.focus();
    opener = null;
  });
  return {
    open(focusEl?: HTMLElement): void {
      if (!dlg.open) {
        opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
        dlg.showModal();
      }
      focusEl?.focus();
    },
    close(next?: HTMLElement): HTMLElement | null {
      const trigger = opener;
      if (next) opener = next;
      if (dlg.open) dlg.close();
      return trigger;
    },
  };
}
