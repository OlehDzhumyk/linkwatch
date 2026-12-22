// The smallest DOM that the UI modules need to render in Node (no npm dependency): elements,
// text nodes, attributes, classes and the ids of index.html. Layout, CSS and canvas are absent:
// a canvas has no size, so the modules skip drawing. Used only by `scripts/check-ui.mjs`.

import fs from "node:fs";

class FakeNode {
  constructor(nodeType, nodeName) {
    this.nodeType = nodeType;
    this.nodeName = nodeName;
    this.childNodes = [];
    this.parentNode = null;
  }
  get textContent() {
    return this.childNodes.map((c) => c.textContent).join("");
  }
  set textContent(v) {
    this.replaceChildren(new FakeText(String(v)));
  }
  appendChild(n) {
    n.parentNode?.removeChild(n);
    n.parentNode = this;
    this.childNodes.push(n);
    return n;
  }
  append(...ns) {
    for (const n of ns) this.appendChild(typeof n === "string" ? new FakeText(n) : n);
  }
  removeChild(n) {
    this.childNodes = this.childNodes.filter((c) => c !== n);
    n.parentNode = null;
    return n;
  }
  replaceChild(neu, old) {
    neu.parentNode?.removeChild(neu);
    const i = this.childNodes.indexOf(old);
    if (i >= 0) {
      this.childNodes[i] = neu;
      neu.parentNode = this;
      old.parentNode = null;
    }
    return old;
  }
  replaceChildren(...ns) {
    for (const c of this.childNodes) c.parentNode = null;
    this.childNodes = [];
    this.append(...ns);
  }
  /** Puts `ns` right after this node in its parent; a node without a parent keeps them nowhere. */
  after(...ns) {
    const parent = this.parentNode;
    if (!parent) return;
    let at = parent.childNodes.indexOf(this) + 1;
    for (const n of ns) {
      const node = typeof n === "string" ? new FakeText(n) : n;
      node.parentNode?.removeChild(node);
      node.parentNode = parent;
      parent.childNodes.splice(at++, 0, node);
    }
  }
  replaceWith(n) {
    this.parentNode?.replaceChild(n, this);
  }
  remove() {
    this.parentNode?.removeChild(this);
  }
}
FakeNode.ELEMENT_NODE = 1;
FakeNode.TEXT_NODE = 3;

class FakeText extends FakeNode {
  constructor(v) {
    super(3, "#text");
    this.nodeValue = v;
  }
  get textContent() {
    return this.nodeValue;
  }
  set textContent(v) {
    this.nodeValue = String(v);
  }
}

/** The ids of the page: index.html and the elements that a module makes with an id. */
let registry = null;

class FakeElement extends FakeNode {
  constructor(tag) {
    super(1, tag.toUpperCase());
    this.tagName = tag.toUpperCase();
    this.attrs = new Map();
    this.dataset = {};
    this.style = {};
    this.listeners = {};
  }
  get attributes() {
    return [...this.attrs].map(([name, value]) => ({ name, value }));
  }
  setAttribute(k, v) {
    this.attrs.set(k, String(v));
    if (k === "id") registry?.set(String(v), this); // an element that a module makes with an id
    if (k.startsWith("data-")) this.dataset[k.slice(5).replace(/-([a-z])/g, (_, c) => c.toUpperCase())] = String(v);
  }
  getAttribute(k) {
    return this.attrs.has(k) ? this.attrs.get(k) : null;
  }
  hasAttribute(k) {
    return this.attrs.has(k);
  }
  removeAttribute(k) {
    this.attrs.delete(k);
  }
  get id() {
    return this.getAttribute("id") ?? "";
  }
  get className() {
    return this.getAttribute("class") ?? "";
  }
  set className(v) {
    this.setAttribute("class", v);
  }
  get classList() {
    const self = this;
    const list = () => self.className.split(/\s+/).filter(Boolean);
    const set = (l) => { self.className = l.join(" "); };
    return {
      contains: (c) => list().includes(c),
      add: (...cs) => set([...new Set([...list(), ...cs])]),
      remove: (...cs) => set(list().filter((x) => !cs.includes(x))),
      toggle: (c, on) => {
        const want = on ?? !list().includes(c);
        set(want ? [...new Set([...list(), c])] : list().filter((x) => x !== c));
        return want;
      },
    };
  }
  boolAttr(k) {
    return this.attrs.has(k);
  }
  setBool(k, v) {
    if (v) this.attrs.set(k, "");
    else this.attrs.delete(k);
  }
  get hidden() { return this.boolAttr("hidden"); }
  set hidden(v) { this.setBool("hidden", v); }
  get disabled() { return this.boolAttr("disabled"); }
  set disabled(v) { this.setBool("disabled", v); }
  get title() { return this.getAttribute("title") ?? ""; }
  set title(v) { this.setAttribute("title", v); }
  get href() { return this.getAttribute("href") ?? ""; }
  set href(v) { this.setAttribute("href", v); }
  get value() { return this.getAttribute("value") ?? ""; }
  set value(v) { this.setAttribute("value", v); }
  get checked() { return this.boolAttr("checked"); }
  set checked(v) {
    // One radio button of a group is on.
    if (v && this.getAttribute("type") === "radio") {
      for (const e of registry.values()) if (e.getAttribute("name") === this.getAttribute("name")) e.setBool("checked", false);
    }
    this.setBool("checked", v);
  }
  get open() { return this.boolAttr("open"); }
  set open(v) { this.setBool("open", v); }
  addEventListener(type, fn) {
    (this.listeners[type] ??= []).push(fn);
  }
  removeEventListener() {}
  matches() {
    return false;
  }
  /** The page has no tree: each element with an id is on it. */
  get isConnected() { return this.id !== ""; }
  focus() { document.activeElement = this; }
  scrollIntoView() {}
  showModal() { this.open = true; }
  close() { this.open = false; }
  getContext() {
    return null;
  }
  get clientWidth() {
    return 0;
  }
  get clientHeight() {
    return 0;
  }
  /** All descendants (depth first). */
  all() {
    return this.childNodes.flatMap((c) => (c instanceof FakeElement ? [c, ...c.all()] : []));
  }
  /** Only `tag`, `.class` and `tag.class` selectors (enough for the modules under test). */
  querySelectorAll(sel) {
    const [tag, ...cls] = sel.split(".");
    return this.all().filter((e) => (!tag || e.tagName === tag.toUpperCase()) && cls.every((c) => e.classList.contains(c)));
  }
  querySelector(sel) {
    return this.querySelectorAll(sel)[0] ?? null;
  }
}

const TAGS = {
  a: "HTMLAnchorElement", button: "HTMLButtonElement", canvas: "HTMLCanvasElement", details: "HTMLDetailsElement",
  dialog: "HTMLDialogElement", input: "HTMLInputElement", select: "HTMLSelectElement", table: "HTMLTableElement",
  textarea: "HTMLTextAreaElement", progress: "HTMLProgressElement", form: "HTMLFormElement",
};
const classes = { HTMLElement: class HTMLElement extends FakeElement {} };
for (const name of new Set(Object.values(TAGS))) classes[name] = class extends classes.HTMLElement {};

/** A select shows its chosen option; with none chosen, the first option that is not disabled. A
 * value that no option has selects nothing (value ""), as in a browser. */
classes.HTMLSelectElement = class HTMLSelectElement extends classes.HTMLElement {
  get optionValues() {
    return this.childNodes.filter((c) => c.tagName === "OPTION").map((o) => [o.getAttribute("value") ?? "", o.hasAttribute("disabled")]);
  }
  get options() {
    return this.childNodes.filter((c) => c.tagName === "OPTION");
  }
  get value() {
    if (this.chosen !== undefined) return this.chosen;
    return this.optionValues.find(([, off]) => !off)?.[0] ?? "";
  }
  set value(v) {
    this.chosen = this.optionValues.some(([o]) => o === String(v)) ? String(v) : "";
  }
};

function make(tag) {
  const C = classes[TAGS[tag.toLowerCase()] ?? "HTMLElement"];
  return new C(tag);
}

/** Installs the fake DOM as globals, with one element for each `id` in `indexHtml`. */
export function installFakeDom(indexHtml) {
  const html = fs.readFileSync(indexHtml, "utf8").replace(/<!--[\s\S]*?-->/g, "");
  const ids = new Map();
  registry = ids;
  const re = /<([a-z0-9]+)\b([^>]*)>/gi;
  let m;
  while ((m = re.exec(html)) !== null) {
    const id = /\bid="([^"]+)"/.exec(m[2]);
    if (!id) continue;
    const e = make(m[1]);
    for (const a of m[2].matchAll(/([a-z-]+)(?:="([^"]*)")?/gi)) e.setAttribute(a[1], a[2] ?? "");
    if (e instanceof classes.HTMLSelectElement) {
      const body = html.slice(re.lastIndex, html.indexOf("</select>", re.lastIndex));
      for (const o of body.matchAll(/<option\b([^>]*)>/gi)) {
        const opt = make("option");
        for (const a of o[1].matchAll(/([a-z-]+)(?:="([^"]*)")?/gi)) opt.setAttribute(a[1], a[2] ?? "");
        e.appendChild(opt);
      }
    }
    ids.set(id[1], e);
  }
  const root = make("html");
  const document = {
    documentElement: root,
    activeElement: null,
    hidden: false,
    listeners: {},
    addEventListener: FakeElement.prototype.addEventListener,
    getElementById: (id) => ids.get(id) ?? null,
    createElement: make,
    createElementNS: (_ns, tag) => make(tag),
    createTextNode: (v) => new FakeText(v),
  };
  Object.assign(globalThis, classes, {
    document,
    Node: FakeNode,
    Element: FakeElement,
    SVGElement: FakeElement,
    window: globalThis,
    getComputedStyle: () => ({ getPropertyValue: () => "" }),
    matchMedia: () => ({ matches: false, addEventListener() {} }),
    localStorage: { getItem: () => null, setItem() {}, removeItem() {} },
  });
  return { byId: (id) => ids.get(id) };
}
