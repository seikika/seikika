import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { serve } from "../.agents/skills/design-audit/scripts/capture.cjs";

test("each server serves its own directory and nothing outside it", async (t) => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "serve-"));
  t.after(() => fs.rmSync(tmp, { recursive: true }));
  fs.writeFileSync(path.join(tmp, "secret.txt"), "outside");
  for (const round of ["one", "two"]) {
    fs.mkdirSync(path.join(tmp, round));
    fs.writeFileSync(path.join(tmp, round, "index.html"), `<main>${round}</main>`);
  }
  fs.symlinkSync("../secret.txt", path.join(tmp, "two", "link.txt"));
  fs.writeFileSync(path.join(tmp, "two", "app.js"), "export {};");
  fs.mkdirSync(path.join(tmp, "two-old"));
  fs.writeFileSync(path.join(tmp, "two-old", "index.html"), "outside");
  // The first round's server is still running, as a leftover one was in #648.
  const one = await serve(path.join(tmp, "one"));
  t.after(one.close);
  const two = await serve(path.join(tmp, "two"));
  t.after(two.close);

  assert.equal(await (await fetch(one.url + "/")).text(), "<main>one</main>");
  const page = await fetch(two.url + "/index.html");
  assert.equal(await page.text(), "<main>two</main>");
  assert.match(page.headers.get("content-type"), /^text\/html/);
  assert.equal((await fetch(two.url + "/app.js")).headers.get("content-type"), "text/javascript");
  for (const missing of ["/gone.html", "/..%2Ftwo-old/index.html", "/..%2Fsecret.txt", "/link.txt", "/%E0"]) {
    assert.equal((await fetch(two.url + missing)).status, 404, missing);
  }
});
