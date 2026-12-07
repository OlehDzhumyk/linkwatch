#!/usr/bin/env node
// Demo harness for the web UI: no daemon, no probing, no Rust build (docs/ui-demo.md).
// Serves src/web/ui/dist as static files and answers /api/* from synthetic JSON in
// scripts/ui-demo/data/<scenario>/<view>.json; /api/limits comes from the Rust sources.
// Zero dependencies.

import { createServer } from "node:http";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const UI = join(ROOT, "src/web/ui");
const DATA = join(ROOT, "scripts/ui-demo/data");
const ISO = /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(\.\d+)?Z$/;
const KEEPALIVE_MS = 15000;

function usage() {
  const names = existsSync(DATA) ? readdirSync(DATA).sort().join(", ") : "(no data)";
  console.error(`usage: node scripts/ui-demo.mjs [--scenario <name>] [--port <n>] [--lang en|uk] [--theme auto|light|dark]\nscenarios: ${names}`);
  process.exit(2);
}

function parseArgs(argv) {
  const o = { scenario: "healthy", port: 8099, lang: "", theme: "" };
  for (let i = 0; i < argv.length; i += 2) {
    const k = argv[i], v = argv[i + 1];
    if (!["--scenario", "--port", "--lang", "--theme"].includes(k) || v === undefined) usage();
    o[k.slice(2)] = k === "--port" ? Number(v) : v;
  }
  if (!Number.isInteger(o.port) || o.port < 0 || o.port > 65535) usage();
  return o;
}

const opts = parseArgs(process.argv.slice(2));
const dir = join(DATA, opts.scenario);
if (!/^[a-z0-9-]+$/.test(opts.scenario) || !existsSync(dir)) usage();

const load = (view) => JSON.parse(readFileSync(join(dir, view + ".json"), "utf8"));
const status0 = load("status");
// All stored times are relative to the `now` of the status file; move them to the real now.
const SHIFT_MS = Math.floor(Date.now() / 60000) * 60000 - Date.parse(status0.now);

function shift(v) {
  if (typeof v === "string") return ISO.test(v) ? new Date(Date.parse(v) + SHIFT_MS).toISOString().replace(/\.000Z$/, "Z") : v;
  if (Array.isArray(v)) return v.map(shift);
  if (v && typeof v === "object") return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, shift(x)]));
  return v;
}
const view = (name) => shift(load(name));

// The body of `GET /api/limits`, read from the Rust sources so that the demo keeps no copy of a
// limit: the field names from `LIMITS` in lw-web, the numbers from lw-model.
function rustLimits() {
  const read = (p) => readFileSync(join(ROOT, p), "utf8");
  const consts = new Map([...read("crates/lw-model/src/limits.rs").matchAll(/^pub const (\w+): \w+ = (-?[0-9.]+);/gm)].map((m) => [m[1], Number(m[2])]));
  const block = /const LIMITS: Limits = Limits \{([^}]*)\};/.exec(read("crates/lw-web/src/api/limits.rs"));
  const fields = [...(block?.[1] ?? "").matchAll(/(\w+): ([^,\n]+),/g)];
  if (fields.length === 0 || fields.some((f) => !consts.has(f[2]))) throw new Error("ui-demo: cannot read LIMITS from the Rust sources");
  return Object.fromEntries(fields.map((f) => [f[1], consts.get(f[2])]));
}
const LIMITS = rustLimits();

const unknown = new Set();
const json = (res, code, body) => {
  res.writeHead(code, { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store" });
  res.end(JSON.stringify(body));
};
const text = (res, type, body) => {
  res.writeHead(200, { "Content-Type": type + "; charset=utf-8", "Cache-Control": "no-store" });
  res.end(body);
};

function minutes(q) {
  const m = view("minutes");
  const n = q.has("minutes") ? Number(q.get("minutes")) : Number(q.get("hours") || 1) * 60;
  const keep = Number.isFinite(n) && n > 0 ? Math.ceil(n) : 60;
  const ifaces = Object.fromEntries(Object.entries(m.ifaces).map(([k, b]) => [k, b.slice(-keep)]));
  const from = Date.now() - keep * 60000;
  const lan = m.lan.filter((p) => Date.parse(p.t) >= from);
  return { ...m, hours: keep / 60, ifaces, lan };
}

function report(q) {
  const r = view("report");
  const s = q.get("session");
  return s ? { ...r, session: s } : r;
}

function compare(q) {
  const c = view("compare");
  const ids = (q.get("sessions") || "").split(",").filter(Boolean);
  const rows = c.sessions.filter((r) => ids.includes(r.id));
  return { ...c, sessions: rows.length > 0 ? rows : c.sessions };
}

function support(q) {
  const p = view("support");
  const audience = q.get("audience") || p.audience;
  const pack = { ...p, audience, lang: q.get("lang") || p.lang, redaction: q.get("redact") || p.redaction };
  const fmt = q.get("format") || "json";
  if (fmt === "text") return { type: "text/plain", body: pack.short_text };
  if (fmt === "md" || fmt === "html") {
    const md = `# ${pack.title}\n\n${pack.verdict_headline}\n\n${pack.findings.map((f) => "- " + f).join("\n")}\n`;
    return { type: fmt === "md" ? "text/markdown" : "text/html", body: fmt === "md" ? md : `<h1>${pack.title}</h1><p>${pack.verdict_headline}</p>` };
  }
  return { pack };
}

function sse(req, res) {
  res.writeHead(200, { "Content-Type": "text/event-stream", "Cache-Control": "no-store", Connection: "keep-alive" });
  res.write(": demo stream, no records\n\n");
  const timer = setInterval(() => res.write(": keepalive\n\n"), KEEPALIVE_MS);
  req.on("close", () => clearInterval(timer));
}

function readBody(req) {
  return new Promise((ok) => {
    let b = "";
    req.on("data", (c) => { b += c; });
    req.on("end", () => ok(b));
  });
}

async function api(req, res, path, q) {
  const get = req.method === "GET";
  const events = () => view("events");
  if (get && path === "/api/status") return json(res, 200, view("status"));
  if (get && path === "/api/limits") return json(res, 200, LIMITS);
  if (get && path === "/api/minutes") return json(res, 200, minutes(q));
  if (get && path === "/api/report") return json(res, 200, report(q));
  if (get && path === "/api/report/export") {
    const r = report(q);
    return q.get("format") === "md" ? text(res, "text/markdown", `# ${r.session}\n\n${r.verdict_summary}\n`) : json(res, 200, r);
  }
  if (get && path === "/api/compare") return json(res, 200, compare(q));
  if (get && path === "/api/events") return json(res, 200, { events: events().events.slice(0, Number(q.get("limit")) || 500) });
  const se = path.match(/^\/api\/sessions\/([^/]+)\/events$/);
  if (get && se) return json(res, 200, { ...events(), events: events().events.slice(0, Number(q.get("limit")) || 500) });
  if (get && path === "/api/speed") return json(res, 200, view("speed"));
  if (get && path === "/api/scan") return json(res, 200, view("scan"));
  if (get && path === "/api/site") return json(res, 200, view("site"));
  if (get && path === "/api/sessions") return json(res, 200, view("sessions"));
  if (get && path === "/api/control") return json(res, 200, view("control"));
  if (get && path === "/api/plan") return json(res, 200, view("plan"));
  if (get && path === "/api/advice") return json(res, 200, view("advice"));
  if (get && path === "/api/router/audit") return json(res, 200, view("router-audit"));
  if (get && path === "/api/support-report") {
    const s = support(q);
    return s.pack ? json(res, 200, s.pack) : text(res, s.type, s.body);
  }
  if (get && path === "/api/live") return sse(req, res);
  if (req.method === "POST" && path === "/api/control/session") {
    await readBody(req);
    return json(res, 200, { session: view("status").session.session });
  }
  if (req.method === "POST" && path === "/api/router/probe") {
    await readBody(req);
    return json(res, 200, view("router-audit"));
  }
  if (req.method === "POST" && path === "/api/router/cve") {
    await readBody(req);
    return json(res, 200, view("cve"));
  }
  return null;
}

function indexHtml() {
  let h = readFileSync(join(UI, "index.html"), "utf8");
  const set = [];
  if (opts.lang) set.push(`localStorage.setItem("lw-lang",${JSON.stringify(opts.lang)})`);
  if (opts.theme) set.push(`localStorage.setItem("lw-theme",${JSON.stringify(opts.theme)})`);
  if (set.length > 0) h = h.replace("<script type=\"module\"", `<script>try{${set.join(";")}}catch(e){}</script>\n<script type="module"`);
  return h;
}

function staticFile(res, path) {
  if (path === "/" || path === "/index.html") return text(res, "text/html", indexHtml()), true;
  if (path === "/style.css") return text(res, "text/css", readFileSync(join(UI, "style.css"), "utf8")), true;
  if (path === "/favicon.ico") return res.writeHead(204).end(), true;
  const m = path.match(/^\/js\/([A-Za-z0-9_.-]+\.js)$/);
  if (m && existsSync(join(UI, "dist", m[1]))) return text(res, "text/javascript", readFileSync(join(UI, "dist", m[1]), "utf8")), true;
  return false;
}

const server = createServer(async (req, res) => {
  const u = new URL(req.url, "http://127.0.0.1");
  try {
    if (u.pathname.startsWith("/api/")) {
      if (await api(req, res, u.pathname, u.searchParams) !== null) return;
    } else if (req.method === "GET" && staticFile(res, u.pathname)) {
      return;
    }
  } catch (e) {
    console.error(`ui-demo: error on ${req.method} ${u.pathname}: ${e.message}`);
    return json(res, 500, { error: "demo harness error" });
  }
  const key = `${req.method} ${u.pathname}`;
  if (!unknown.has(key)) {
    unknown.add(key);
    console.error(`ui-demo: unknown route: ${key}`);
  }
  json(res, 404, { error: "unknown route in the demo harness" });
});

server.listen(opts.port, "127.0.0.1", () => {
  console.log(`ui-demo: scenario ${opts.scenario}: http://127.0.0.1:${server.address().port}/`);
});
