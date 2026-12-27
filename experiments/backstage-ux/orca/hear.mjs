#!/usr/bin/env node
// Drives the real Orca screen reader over a page in headed Chromium on a private
// Xvfb display, with X key presses, and records what Orca sends to its synthesizer.
//
//   import { start } from "./hear.mjs";
//   const sr = await start({ url, width: 1280, height: 900 });
//   await sr.press("h");            // returns the utterances this key caused
//   await sr.type("payment");
//   sr.heard();                     // [{t, step, cause, kind, text, cut}]
//   sr.text({ times, keys });       // the transcript as printed by the CLI
//   await sr.page.title();          // Playwright page, for checks only
//   await sr.stop();
//
// One run at a time (Orca refuses a second instance). HEAR_DEBUG=1 keeps Orca's own log.
// Known Orca 46.1 behaviour, not harness faults: Down skips empty text fields (reach them
// with e or Tab), and an empty role=status passed with Down is not announced when it fills.
//
//   node hear.mjs URL OUT.txt h h Tab type:payment Down Enter wait:1000
import { spawn, execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const require = createRequire(new URL("../../../npm/report-ui/package.json", import.meta.url));
const { chromium } = require("playwright");
// The private desktop runs as "nobody": Chromium keeps its sandbox, and D-Bus sees one user
// for Chromium and Orca. (Under root, the sandbox maps Chromium to another uid and D-Bus refuses it.)
const USER = process.getuid() === 0 ? { uid: 65534, gid: 65534 } : {};
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const KEYSYM = {
  enter: "Return", return: "Return", esc: "Escape", escape: "Escape", space: "space",
  tab: "Tab", up: "Up", down: "Down", left: "Left", right: "Right", home: "Home", end: "End",
  pageup: "Prior", pagedown: "Next", backspace: "BackSpace", delete: "Delete",
  orca: "Insert", insert: "Insert", ctrl: "ctrl", control: "ctrl", alt: "alt", shift: "shift",
};
const keysym = (k) => KEYSYM[k.toLowerCase()] ?? k;

async function until(what, test, ms = 20000, step = 100) {
  const end = Date.now() + ms;
  for (;;) {
    let value;
    try { value = await test(); } catch { value = undefined; }
    if (value) return value;
    if (Date.now() > end) throw new Error(`hear: timed out waiting for ${what}`);
    await sleep(step);
  }
}

export async function start({
  url, width = 1280, height = 900,
  readOnLoad = false, // true: Orca's default, reading the whole page aloud after load
  debug = false,      // true: keep Orca's debug log in the work directory
  quiet = 500, maxWait = 15000,
} = {}) {
  if (!url) throw new Error("hear: url is required");
  // Orca refuses to start beside another Orca of the same user.
  const others = () => { try { return execFileSync("pgrep", ["-x", "-u", String(USER.uid ?? process.getuid()), "orca"]).toString().trim(); } catch { return ""; } };
  await until("another Orca to finish (one run at a time)", () => !others(), 120000, 500);

  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hear-"));
  const runtime = path.join(dir, "run");
  const prefs = path.join(dir, "orca");
  fs.mkdirSync(runtime, { mode: 0o700 });
  fs.mkdirSync(prefs);
  const log = path.join(dir, "speech.jsonl");
  fs.writeFileSync(log, "");
  // Chromium reads extra certificate authorities (this container's proxy) from ~/.pki/nssdb.
  const home = path.join(dir, "home");
  const nss = path.join(home, ".pki/nssdb");
  fs.mkdirSync(nss, { recursive: true });
  for (const f of ["cert9.db", "key4.db", "pkcs11.txt"]) {
    try { fs.copyFileSync(path.join(os.homedir(), ".pki/nssdb", f), path.join(nss, f)); } catch { /* none here */ }
  }
  fs.writeFileSync(path.join(prefs, "orca-customizations.py"), `
import orca.settings as s
s.speechServerFactory = "hear_speech"
s.speechServerInfo = None
s.speechSystemOverride = "hear_speech"
s.enableBraille = False
s.enableSound = False
s.sayAllOnLoad = ${readOnLoad ? "True" : "False"}
`);

  if (USER.uid) execFileSync("chown", ["-R", `${USER.uid}:${USER.gid}`, dir]);

  // Only what the desktop needs: no tokens reach the page's browser.
  const base = { HOME: home, USER: "nobody", PATH: "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin" };
  for (const k of ["HTTPS_PROXY", "https_proxy", "NO_PROXY", "no_proxy", "TZ"]) if (process.env[k]) base[k] = process.env[k];

  const children = [];
  const run = (name, cmd, args, env, stdio) => {
    const out = fs.openSync(path.join(dir, `${name}.log`), "a");
    const child = spawn(cmd, args, { ...USER, cwd: dir, env, detached: true, stdio: stdio ?? ["ignore", out, out] });
    child.on("error", (e) => fs.appendFileSync(path.join(dir, `${name}.log`), String(e)));
    child.label = name;
    children.push(child);
    return child;
  };
  // If the caller dies without stop(), take the private desktop down with it.
  const reap = () => { for (const c of children) if (c.exitCode === null && c.signalCode === null) { try { process.kill(-c.pid, "SIGKILL"); } catch { /* gone */ } } };
  const onSignal = () => process.exit(130);
  process.on("exit", reap);
  for (const s of ["SIGINT", "SIGTERM"]) process.once(s, onSignal);
  let browser;
  const stop = async () => {
    for (const s of ["SIGINT", "SIGTERM"]) process.off(s, onSignal);
    await browser?.close().catch(() => {});
    for (const child of children.reverse()) {
      if (child.exitCode !== null || child.signalCode !== null) continue;
      const gone = new Promise((r) => child.once("exit", r));
      try { process.kill(-child.pid, "SIGTERM"); } catch { continue; }
      await Promise.race([gone, sleep(2000)]);
      try { process.kill(-child.pid, "SIGKILL"); } catch { /* the group is gone */ }
    }
    process.off("exit", reap);
    if (!debug) fs.rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  };

  try {
    // Xvfb picks a free display itself and writes it to fd 3.
    const xlog = fs.openSync(path.join(dir, "xvfb.log"), "a");
    const xvfb = run("xvfb", "Xvfb", ["-displayfd", "3", "-screen", "0", `${width}x${height}x24`,
      "-nolisten", "tcp", "-noreset"], base, ["ignore", xlog, xlog, "pipe"]);
    let display = "";
    xvfb.stdio[3].on("data", (d) => { display += d; });
    await until("Xvfb", () => display.includes("\n"));

    const env = { ...base, DISPLAY: `:${display.trim()}`, XDG_RUNTIME_DIR: runtime,
      LANG: "C.UTF-8", LC_ALL: "C.UTF-8", GSETTINGS_BACKEND: "memory", GTK_USE_PORTAL: "0" };
    const bus = `unix:path=${runtime}/bus`;
    run("dbus", "dbus-daemon", ["--session", "--nofork", "--nopidfile", `--address=${bus}`], env);
    env.DBUS_SESSION_BUS_ADDRESS = bus;
    await until("D-Bus", () => fs.existsSync(`${runtime}/bus`));
    run("atspi", "/usr/libexec/at-spi-bus-launcher", ["--launch-immediately"], env);
    const gdbus = (...a) => execFileSync("gdbus", ["call", "--session", "--dest", "org.a11y.Bus",
      "--object-path", "/org/a11y/bus", "--method", ...a], { ...USER, env, stdio: ["ignore", "pipe", "ignore"] }).toString();
    await until("the AT-SPI bus", () => gdbus("org.a11y.Bus.GetAddress"));
    for (const p of ["IsEnabled", "ScreenReaderEnabled"])
      gdbus("org.freedesktop.DBus.Properties.Set", "org.a11y.Status", p, "<true>");
    run("openbox", "openbox", ["--sm-disable"], env);

    const orca = run("orca", "/usr/bin/python3.12", ["/usr/bin/orca", "-u", prefs,
      ...(debug ? ["--debug-file", path.join(dir, "orca-debug.out")] : [])],
    { ...env, PYTHONPATH: here, PYTHONDONTWRITEBYTECODE: "1", HEAR_LOG: log,
      XDG_DATA_HOME: path.join(dir, "data"), XDG_CONFIG_HOME: path.join(dir, "config"), XDG_CACHE_HOME: path.join(dir, "cache") });

    // ---- what Orca said ----
    const heard = [];
    let read = 0, step = 0, cause = "(start)";
    const drain = () => {
      const lines = fs.readFileSync(log, "utf8").split("\n").slice(0, -1);
      for (const line of lines.slice(read)) {
        const e = JSON.parse(line);
        if (e.kind === "stop") {
          // Orca silenced itself after it began this step's speech.
          for (const h of heard) if (h.step === step) h.cut = true;
        } else heard.push({ t: e.t, step, cause, kind: e.kind, text: e.text, cut: false });
      }
      const fresh = lines.length - read;
      read = lines.length;
      return fresh;
    };
    const ticks = () => {
      const f = fs.readFileSync(`/proc/${orca.pid}/stat`, "utf8").split(") ")[1].split(" ");
      return Number(f[11]) + Number(f[12]);
    };
    // Settled: no speech and an idle Orca for `quiet` ms.
    const settle = async (atLeast = quiet) => {
      const begin = Date.now();
      let still = Date.now(), cpu = ticks();
      while (Date.now() - begin < maxWait) {
        await sleep(50);
        const now = ticks();
        if (drain() || now - cpu > 1) still = Date.now();
        cpu = now;
        if (Date.now() - still >= quiet && Date.now() - begin >= atLeast) return true;
      }
      return false;
    };
    await until("Orca", () => { if (orca.exitCode !== null) throw 0; drain(); return heard.length; });

    const profile = path.join(dir, "chrome");
    run("chrome", "/opt/pw-browsers/chromium", ["--force-renderer-accessibility", "--remote-debugging-port=0",
      `--user-data-dir=${profile}`, "--no-first-run", "--no-default-browser-check", "--disable-sync",
      "--password-store=basic", "--disable-background-networking", "--disable-component-update",
      "--disable-features=Translate,MediaRouter,OptimizationHints", "--window-position=0,0",
      `--window-size=${width},${height}`, "data:text/html,<title>Start</title>"], { ...env, ACCESSIBILITY_ENABLED: "1" });
    const port = await until("Chromium", () => fs.readFileSync(path.join(profile, "DevToolsActivePort"), "utf8").split("\n")[0], 30000);
    browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`);
    const page = browser.contexts()[0].pages()[0] ?? await browser.contexts()[0].newPage();
    const xdo = (...a) => execFileSync("xdotool", a, { ...USER, env, stdio: ["ignore", "pipe", "pipe"] }).toString().trim();
    const win = await until("the Chromium window", () => xdo("search", "--onlyvisible", "--class", "chrom").split("\n").pop());
    xdo("windowactivate", "--sync", win);
    await settle();

    const begin = (name) => { drain(); step += 1; cause = name; return step; };
    const result = async (n, ok) => {
      if (!ok) heard.push({ t: Date.now() / 1000, step: n, cause, kind: "note", text: `still busy after ${maxWait} ms`, cut: false });
      return heard.filter((h) => h.step === n);
    };
    const goto = async (target) => {
      const n = begin("(page load)");
      await page.goto(target, { waitUntil: "load" });
      return result(n, await settle(1500));
    };
    const press = async (key, { wait } = {}) => {
      const n = begin(key);
      const parts = key === "+" ? ["plus"] : key.split("+").map(keysym);
      const last = parts.pop();
      for (const m of parts) xdo("keydown", m);
      if (parts.length) await sleep(60);
      xdo("key", last);
      if (parts.length) await sleep(60);
      for (const m of parts.reverse()) xdo("keyup", m);
      return result(n, await settle(wait));
    };
    const type = async (text, { delay = 200, wait } = {}) => {
      const n = begin(`type "${text}"`);
      xdo("type", "--delay", String(delay), "--", text);
      return result(n, await settle(wait));
    };
    const wait = async (ms) => { const n = begin(`(wait ${ms} ms)`); return result(n, await settle(ms)); };
    // Orca's echo of the keys themselves is left out unless `keys` is true; heard() always has it.
    const text = ({ times = true, keys = false } = {}) => {
      const t0 = heard.find((h) => h.step > 0)?.t ?? 0;
      const rows = [];
      for (let n = 1; n <= step; n++) { // step 0 is Orca and the browser starting
        const said = heard.filter((h) => h.step === n && (keys || h.kind !== "key"));
        const name = causes[n] ?? "(start)";
        if (!said.length) rows.push(`${times ? "        " : ""}${name.padEnd(16)} (silence)`);
        for (const h of said) rows.push(`${times ? (h.t - t0).toFixed(2).padStart(7) + " " : ""}${name.padEnd(16)} ${
          h.kind === "say" ? "" : `[${h.kind}] `}${h.text.replace(/\s*\n\s*/g, " / ")}${h.cut ? "  [cut off]" : ""}`);
      }
      return rows.join("\n") + "\n";
    };
    const causes = ["(start)"];
    const named = (f) => async (...a) => { const r = f(...a); causes[step] = cause; return r; };

    const sr = { page, dir, goto: named(goto), press: named(press), type: named(type), wait: named(wait),
      heard: () => { drain(); return heard.slice(); }, text, stop,
      version: execFileSync("/usr/bin/python3.12", ["/usr/bin/orca", "--version"], { env }).toString().trim() };
    await sr.goto(url);
    return sr;
  } catch (e) {
    const tail = children.map((c) => { try { return `--- ${c.label}\n${fs.readFileSync(path.join(dir, `${c.label}.log`), "utf8").slice(-600)}`; } catch { return ""; } }).join("\n");
    await stop();
    e.message += `\n${tail}`;
    throw e;
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(fs.realpathSync(process.argv[1])).href) {
  const [url, out, ...keys] = process.argv.slice(2);
  if (!url || !out) { console.error("usage: node hear.mjs URL OUT.txt [KEY | type:TEXT | wait:MS]..."); process.exit(2); }
  const sr = await start({ url, readOnLoad: !!process.env.HEAR_READ_ON_LOAD, debug: !!process.env.HEAR_DEBUG });
  try {
    for (const k of keys) {
      if (k.startsWith("type:")) await sr.type(k.slice(5));
      else if (k.startsWith("wait:")) await sr.wait(Number(k.slice(5)));
      else await sr.press(k);
    }
  } finally {
    fs.writeFileSync(out, `# Orca ${sr.version} (real speech output), Chromium ${sr.page.context().browser().version()}, ${url}\n${sr.text()}`);
    if (process.env.HEAR_DEBUG) console.error(sr.dir);
    await sr.stop();
  }
}
