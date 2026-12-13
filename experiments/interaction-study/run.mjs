// A separate browser context per participant. Only explicit, in-page actions are accepted.
import { createHash } from "node:crypto";
import { createRequire } from "node:module";
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve, sep } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { launchChromium } from "../../npm/report-ui/scripts/chromium.mjs";

const require = createRequire(new URL("../../npm/report-ui/package.json", import.meta.url));
const axe = readFileSync(require.resolve("axe-core/axe.min.js"), "utf8");
const [base, candidate, dest, ...sessions] = process.argv.slice(2);
const hash = bytes => createHash("sha256").update(bytes).digest("hex");
const save = (file, value) => writeFileSync(file, JSON.stringify(value, null, 2) + "\n");
const origin = "http://127.0.0.1:18871";
const start = origin + "/start/openclausespec/";
const browser = await launchChromium();
const polish = `.clause-lab .choices{display:grid;grid-template-columns:repeat(2,minmax(0,1fr))}
.clause-lab label{min-height:44px}.clause-lab article{border:1px solid var(--sl-color-gray-5);padding:1rem}
.clause-lab .reason{border-inline-start:3px solid var(--sl-color-text-accent);padding:.25rem .85rem;margin:1rem 0}
@media(max-width:29rem){fieldset.clause-lab{padding:.65rem}.clause-lab label{font-size:.85rem;padding:.4rem}}
@media(prefers-reduced-motion:no-preference){.clause-lab label{transition:border-color .14s ease}}`;

async function open(arm, width, colorScheme) {
  const root = resolve(arm === "C" ? candidate : base);
  const context = await browser.newContext({ viewport: {width, height: width === 390 ? 844 : 800},
    colorScheme, reducedMotion: "reduce" });
  const page = await context.newPage();
  page.setDefaultTimeout(15000);
  // Keep each simulated clipboard local, including across reloads.
  await page.addInitScript(() => Object.defineProperty(navigator,"clipboard",{value:{
    writeText: async text => sessionStorage.setItem("trial-copy",text),
    readText: async () => sessionStorage.getItem("trial-copy") ?? "",
  }}));
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  await page.route("**/*", route => {
    const url = new URL(route.request().url());
    if (url.origin !== origin) return route.abort();
    const path = resolve(root, "." + url.pathname, url.pathname.endsWith("/") ? "index.html" : "");
    if (!path.startsWith(root + sep) || !existsSync(path)) return route.abort();
    if (arm === "B" && url.pathname === "/start/openclausespec/") {
      return route.fulfill({contentType:"text/html",body:readFileSync(path,"utf8")
        .replace("</head>", "<style>" + polish + "</style></head>")});
    }
    return route.fulfill({path});
  });
  await page.goto(start);
  await page.evaluate(() => document.fonts.ready);
  const lab = page.locator(".clause-lab");
  await lab.waitFor();
  return {context, page, lab, errors};
}

async function capture(arm) {
  const dir = join(dest, arm);
  mkdirSync(dir, {recursive:true});
  const metrics = [];
  for (const width of [1280,390]) for (const color of ["light","dark"]) {
    const {context,page,lab,errors} = await open(arm,width,color);
    await page.addScriptTag({content:axe});
    const id = width + "-" + color;
    // Capture a whole component without the sticky documentation header covering the crop.
    await page.addStyleTag({content:"header.header,starlight-toc, .mobile-preferences, .mobile-nav{visibility:hidden!important} html{scroll-behavior:auto!important}"});
    await lab.evaluate(el => el.scrollIntoView({block:"start"}));
    await page.evaluate(()=>new Promise(ok=>requestAnimationFrame(()=>requestAnimationFrame(ok))));
    const clip = await lab.evaluate(el=>{
      const {x,y,width,height} = el.getBoundingClientRect();
      return {x,y:y+scrollY,width,height};
    });
    const shot = await page.screenshot({fullPage:true,clip,path:join(dir,id+".png")});
    const checks = await page.evaluate(async () => {
      const result = await window.axe.run(".clause-lab");
      return {overflow:document.documentElement.scrollWidth-innerWidth,
        violations:result.violations.map(v=>[v.id,v.impact,v.nodes.length])};
    });
    metrics.push({id,sha256:hash(shot),errors,...checks});
    await context.close();
  }
  save(join(dir,"metrics.json"),metrics);
  console.log(arm, JSON.stringify(metrics));
  if (metrics.some(m=>m.errors.length || m.overflow>0 ||
    m.violations.some(([,severity])=>["serious","critical"].includes(severity)))) {
    throw Error("Fix browser probes before review");
  }
}

async function visit(name,arm) {
  const dir = join(dest,name);
  mkdirSync(dir);
  for (const f of ["tasks.txt","rubric.md","reference.png"]) {
    copyFileSync(new URL("./prompts/"+f,import.meta.url),join(dir,f));
  }
  for (const f of ["1280-light.png","1280-dark.png","390-light.png","390-dark.png","metrics.json"]) {
    copyFileSync(join(dest,arm,f),join(dir,f));
  }
  const {page,lab,context,errors} = await open(arm,1280,"light");
  const controls = lab.locator("input:visible, summary:visible, button:visible");
  const history = [];
  const begin = Date.now();
  for (let i=0;i<=16;i++) {
    const request = join(dir,i+".in");
    let action = "start";
    if (i) {
      while (!existsSync(request) && !existsSync(join(dir,"done"))) {
        if (Date.now()-begin > 1200000) throw Error("Run exceeded 20 minutes");
        await sleep(150);
      }
      if (!existsSync(request)) break;
      action = readFileSync(request,"utf8").trim();
      if (action === "back") await page.goBack();
      else if (action === "forward") await page.goForward();
      else if (action === "reload") await page.reload();
      else if (/^[1-9][0-9]?$/.test(action) && Number(action) <= await controls.count()) {
        const control = controls.nth(Number(action)-1);
        const copying = await control.getAttribute("data-copy") !== null;
        await control.click();
        if (copying) {
          await control.locator("..").locator("[role=status]").filter({hasText:/copied|manually/}).waitFor();
        }
      } else throw Error("Unknown browser action " + action);
    }
    if (await lab.count() === 0) {
      // Back can legitimately leave an example with no earlier in-page state.
      // Preserve the departure and offer a route forward instead of timing out.
      const state = {action, elapsedMs:Date.now()-begin, hash:new URL(page.url()).hash,
        result:"Outside the example. Use forward to return.", clipboard:"", errors, controls:["forward"]};
      history.push(state);
      save(join(dir,"trace.json"),{name,history});
      save(join(dir,i+".json"),state);
      continue;
    }
    const names = await controls.evaluateAll(nodes=>nodes.map(n=>n.labels?.[0]?.innerText ??
      n.getAttribute("aria-label") ?? n.innerText));
    const state = {action,elapsedMs:Date.now()-begin,hash:new URL(page.url()).hash,
      result:await lab.innerText(),clipboard:await page.evaluate(()=>navigator.clipboard.readText()),errors,
      controls:names.map((n,j)=>`${j+1} ${n}`)};
    history.push(state);
    save(join(dir,"trace.json"),{name,history});
    save(join(dir,i+".json"),state);
  }
  await context.close();
}

try {
  if (!sessions.length) for (const arm of ["A","B","C"]) await capture(arm);
  else {
    const runs = await Promise.allSettled(sessions.map(pair=>{
    if (!/^[A-Za-z]+:[ABC]$/.test(pair)) throw Error("Expected participant:arm");
    const [name,arm] = pair.split(":");
    return visit(name,arm);
    }));
    for (const run of runs) if (run.status === "rejected") { console.error(run.reason); process.exitCode = 1; }
  }
} finally {
  await browser.close();
}
