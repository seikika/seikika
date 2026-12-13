// Measure an offline handbook against the same published source used by agents.
import { readFileSync } from "node:fs";
import { launchChromium } from "./chromium.mjs";

function requirement(value) {
  if (typeof value !== "object") return String(value);
  return "min" in value ? `at least ${value.min}` : `at most ${value.max}`;
}
const read = path => readFileSync(path, "utf8");
const html = read(process.env.SEIKIKA_SUBJECT);
const pages = JSON.parse(read(process.argv[2]));
if (!Array.isArray(pages) || !pages.length || new Set(pages.map(p => p.slug)).size !== pages.length) {
  throw new Error("Expected a non-empty, unique handbook reference");
}
const browser = await launchChromium();
const predicate = { reachable: true, parity: true, responsive: true, printable: true };
try {
  for (const width of [390, 1280]) {
    const page = await browser.newPage({ viewport: { width, height: 850 } });
    await page.route("**/*", route => route.abort());
    await page.setContent(html);
    predicate.parity &&= await page.locator("article").count() === pages.length;
    page.setDefaultTimeout(3000);
    for (const { slug, guide, clause, contract } of pages) {
      const link = page.locator(`nav a[href="#${slug}"]`);
      await link.focus();
      await page.keyboard.press("Enter");
      const article = page.locator(`article#${slug}`);
      await article.waitFor();
      predicate.reachable &&= await article.isVisible() && await page.locator("article:visible").count() === 1;
      const content = await article.innerText();
      for (const text of [guide.title, guide.owner, guide.scope, guide.reopen, clause.id, clause.must, clause.why, clause.fix,
        contract.id, contract.procedure, contract.unknown, contract.insufficient, ...Object.values(contract.fields),
        ...Object.entries(clause.require).map(([key, value]) => `${key} · ${requirement(value)}`),
        ...guide.examples.flatMap(x => [x.reason, x.situation])]) {
        if (!content.replace(/\s+/g, " ").includes(text.replace(/\s+/g, " "))) {
          console.error("Missing reader text", slug, text);
          predicate.parity = false;
        }
      }
      const cases = article.locator(".case");
      predicate.parity &&= await cases.count() === guide.examples.length;
      for (const [index, example] of guide.examples.entries()) {
        const card = cases.nth(index);
        predicate.parity &&= await card.locator("b").innerText() === example.expect.toUpperCase()
          && await card.locator("strong").innerText() === example.situation
          && await card.locator("p").innerText() === example.reason
          && await card.locator("pre").textContent() === JSON.stringify(example.facts, null, 2);
      }
      const summary = article.locator(".case summary").first();
      await summary.focus();
      await page.keyboard.press("Enter");
      await article.locator(".case pre").first().waitFor();
      predicate.reachable &&= await article.locator(".case pre").first().isVisible();
      predicate.responsive &&= await page.evaluate(() => document.body.scrollWidth <= innerWidth);
      await page.keyboard.press("Enter");
    }
    await page.emulateMedia({ media: "print" });
    predicate.printable &&= await page.locator("article:visible").count() === pages.length;
    await page.close();
  }
  console.log(JSON.stringify({ predicateType: "https://seikika.com/evidence/handbook-reader/v1", predicate }));
} finally {
  await browser.close();
}
