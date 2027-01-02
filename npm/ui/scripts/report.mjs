import { Script } from "node:vm";

// The hosted client is an ES module. Its only module syntax must be the final
// named export list. Keep this boundary fail-closed across bundler upgrades.
export function reportBody(source) {
  const exports = /export\s*\{[^{}]*\};?\s*$/.exec(source);
  if (!exports || !source.includes("seikika-report-data") || /<\/script|\bimport\s*\(/i.test(source)) {
    throw new Error("Expected a self-contained, inline-safe report chunk");
  }
  const body = source.slice(0, exports.index);
  new Script(wrapClient(body));
  return body;
}

export function wrapClient(body) {
  return '(()=>{"use strict";\n' + body + '\n})();\n';
}

// Vue scopes its selectors to the compilation root. Check that replacing the
// report stylesheet with the portal's matching JS/CSS pair loses no rules.
export function sharedTemplate(html, css) {
  const sheets = [...html.matchAll(/<style>(.*?)<\/style>/gs)].filter(match => match[1].includes(".seikika-report"));
  const normalize = text => text.replaceAll(/data-v-[a-f0-9]{8}/g, "data-v").replace("/*$vite$:1*/", "");
  if (sheets.length !== 1 || /<\/style/i.test(css) || normalize(sheets[0][1]) !== normalize(css)) {
    throw new Error("Expected a single matching report stylesheet");
  }
  return html.replace(sheets[0][0], "<style>/*REPORT_CSS*/</style>");
}
