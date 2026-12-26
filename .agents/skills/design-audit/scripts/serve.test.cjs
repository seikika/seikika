const assert = require("node:assert/strict");
const fs = require("fs");
const os = require("os");
const path = require("path");
const test = require("node:test");
const { serve } = require("./serve.cjs");

test("each server serves its own directory and nothing outside it", async (t) => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "serve-"));
  t.after(() => fs.rmSync(tmp, { recursive: true }));
  fs.writeFileSync(path.join(tmp, "secret.txt"), "outside");
  for (const round of ["one", "two"]) {
    fs.mkdirSync(path.join(tmp, round));
    fs.writeFileSync(path.join(tmp, round, "index.html"), `<main>${round}</main>`);
  }
  fs.symlinkSync("../secret.txt", path.join(tmp, "two", "link.txt"));
  // The first round's server is still running, as a leftover one was in #648.
  const one = await serve(path.join(tmp, "one"));
  const two = await serve(path.join(tmp, "two"));
  t.after(() => [one, two].forEach((s) => s.close()));

  assert.equal(await (await fetch(one.url + "/")).text(), "<main>one</main>");
  const page = await fetch(two.url + "/index.html");
  assert.equal(await page.text(), "<main>two</main>");
  assert.match(page.headers.get("content-type"), /^text\/html/);
  for (const missing of ["/gone.html", "/..%2Fsecret.txt", "/link.txt", "/%E0"]) {
    assert.equal((await fetch(two.url + missing)).status, 404, missing);
  }
});
