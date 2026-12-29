// signin.cjs PRODUCT NAMES   what someone in the catalog (ada) and a stranger (mallory) see of the component list, as JSON
const { open, visit } = require("./browser.cjs");

const [product, names] = process.argv.slice(2);
// Each product's own addresses for its list of components. Backstage has it at the root or at /catalog.
const ALL = "?filters%5Bkind%5D=component&filters%5Buser%5D=all&limit=50";
const LISTS = { backstage: [`/${ALL}`, `/catalog${ALL}`], seikika: ["/#catalog/Component"] };

async function main() {
  const browser = await open();
  const shows = (text) => JSON.parse(names).some((name) => (text ?? "").toLowerCase().includes(name));
  const result = {};
  for (const who of ["ada", "mallory"]) {
    result[who] = { before: false, after: false, tried: false, pages: [] };
    for (const path of LISTS[product]) {
      const seen = await visit(browser, `${who}@acme.example`, path);
      result[who].tried ||= Boolean(seen.tried);
      result[who].before ||= shows(seen.before);
      result[who].after ||= shows(seen.after) || shows(seen.afterSignIn);
      result[who].pages.push({ path, stopped: seen.error, text: (seen.after ?? seen.before ?? "").slice(0, 200) });
    }
  }
  console.log(JSON.stringify(result));
  await browser.close();
}
main();
