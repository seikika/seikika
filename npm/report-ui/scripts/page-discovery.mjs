// Observe the application's router independently of its page documentation.
// Only static destinations count. Aliases, list layouts and filters are states.
import ts from "typescript";
import { parse } from "vue/compiler-sfc";

export function syntax(path, code) {
  const file = ts.createSourceFile(path, code, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
  if (file.parseDiagnostics.length) throw new Error(`Cannot parse ${path}: ${file.parseDiagnostics[0].messageText}`);
  return file;
}

function visit(node, inspect) {
  inspect(node);
  ts.forEachChild(node, child => visit(child, inspect));
}

function declaration(doc, path, line) {
  const fields = {};
  const problems = [];
  for (const tag of doc.tags) {
    const key = tag.tagName.text;
    if (!["pageId","audience","task","alternative","entry"].includes(key)) continue;
    if (Object.hasOwn(fields,key)) problems.push("Repeated @" + key);
    fields[key] = typeof tag.comment === "string" ? tag.comment.trim() : "";
  }
  const [alternative, ...reason] = (fields.alternative ?? "").split(" - ");
  return { path, line, problems, id: fields.pageId, audience: fields.audience ?? "",
    task: fields.task ?? "", entry: Object.hasOwn(fields,"entry"), purpose: typeof doc.comment === "string" ? doc.comment.trim() : "",
    alternative, reason: reason.join(" - ").trim() };
}

function paths(file, add) {
  const parser = file.statements.find(node => ts.isFunctionDeclaration(node) && node.name?.text === "parsePath");
  if (!parser?.body) throw new Error("Missing report router");
  const exact = new Set();
  const prefixes = new Set();
  for (const node of parser.body.statements.filter(ts.isIfStatement)) {
    const before = exact.size + prefixes.size;
    visit(node.expression, part => {
      if (ts.isBinaryExpression(part) && part.operatorToken.kind === ts.SyntaxKind.EqualsEqualsEqualsToken &&
          part.left.getText() === "h" && ts.isStringLiteralLike(part.right)) exact.add(part.right.text);
      if (ts.isCallExpression(part) && ["h.startsWith","h.indexOf"].includes(part.expression.getText()) &&
          ts.isStringLiteralLike(part.arguments[0])) prefixes.add(part.arguments[0].text);
    });
    if (before === exact.size + prefixes.size) throw new Error("Unclassified route condition " + node.expression.getText());
  }
  for (const name of exact) add(name,name);
  for (const prefix of prefixes) {
    const name = prefix.replace(/\/$/,"");
    add(name + (exact.has(name) ? ".detail" : ""), prefix + (name === "rule" ? ":scorecard/:rule" : ":id"));
  }
}

// The same selector can choose different content in the federation shell.
function selector(path, key, value, add) {
  if (key === "view") {
    if (["names","classic","brief","grid","cards"].includes(value)) return;
    if (value === "map") {
      if (path.endsWith("/CatalogView.vue")) add("catalog.map","catalog?view=map");
      if (path.endsWith("/ReportView.vue")) add("entity.map","entity/:id?view=map");
      return;
    }
    if (value === "runs") return add("actions.runs","actions?view=runs");
    if (value === "sources" || (value === "guide" && path.endsWith("/FederationSummary.vue"))) {
      return add("federation." + value, "overview?view=" + value);
    }
    add("overview." + value, "overview?view=" + value);
  }
  if (key === "run" && path.endsWith("/ReportApp.vue")) add("actions.run","actions?run=:id");
  if (key === "collection" && path.endsWith("/CatalogView.vue")) add("catalog.collection","catalog?collection=:name");
  if (key === "entity" && path.endsWith("/StandardsGuide.vue")) add("overview.standards.detail","overview?view=standards&entity=:id");
  if (key === "source" && path.endsWith("/FederationCatalog.vue")) add("federation.source","overview?source=:id");
  if (key === "right" && path.endsWith("/FederationSummary.vue")) add("federation.pair","overview?view=practices&left=:left&right=:right");
  if (key === "card" && path.endsWith("/FederationSummary.vue")) add("federation.practice","overview?card=:card&rule=:rule");
}

function selectors(file, path, add) {
  visit(file, node => {
    if (ts.isPropertyAccessExpression(node) && /(?:^|\.)query(?:\.value)?$/.test(node.expression.getText())) {
      if (node.name.text !== "view") selector(path,node.name.text,"",add);
      const parent = node.parent;
      if (node.name.text === "view" && ts.isBinaryExpression(parent) &&
          parent.operatorToken.kind === ts.SyntaxKind.EqualsEqualsEqualsToken &&
          ts.isStringLiteralLike(parent.right)) selector(path,"view",parent.right.text,add);
    }
    if (ts.isVariableDeclaration(node) && node.name.getText() === "panels" && path.endsWith("/lib/standard-panel.ts")) {
      const list = node.initializer && (ts.isAsExpression(node.initializer) ? node.initializer.expression : node.initializer);
      if (!list || !ts.isArrayLiteralExpression(list)) throw new Error("Expected explicit standard views");
      for (const panel of list.elements) {
        if (!ts.isStringLiteralLike(panel)) throw new Error("Unclassified standard view " + panel.getText());
        if (panel.text === "results") continue; // The default is already counted by paths().
        add("scorecard." + panel.text, "scorecard/:id?panel=" + panel.text);
        add("rule." + panel.text, "rule/:scorecard/:rule?panel=" + panel.text);
      }
    }
    if (ts.isVariableDeclaration(node) && node.name.getText() === "extraViews" && path.endsWith("/PortalApp.vue")) {
      if (!node.initializer || !ts.isArrayLiteralExpression(node.initializer)) throw new Error("Expected explicit portal routes");
      for (const item of node.initializer.elements) {
        if (!ts.isStringLiteralLike(item)) throw new Error("Unclassified portal destination " + item.getText());
        add(item.text,item.text);
      }
    }
  });
}

export function inspect(path, source, routes, declarations) {
  function add(id, route) {
    if (routes.has(id) && routes.get(id).route !== route) throw new Error("Ambiguous destination " + id);
    if (!routes.has(id)) routes.set(id,{id,route,router:path});
  }
  function script(code, offset) {
    const file = syntax(path,code);
    if (path.endsWith("/lib/routes.ts")) paths(file,add);
    selectors(file,path,add);
    for (const node of file.statements) {
      for (const doc of node.jsDoc ?? []) {
        if (doc.tags?.some(t => t.tagName.text === "pageId")) {
          declarations.push(declaration(doc,path,offset + file.getLineAndCharacterOfPosition(doc.pos).line));
        }
      }
    }
  }
  if (!path.endsWith(".vue")) return script(source,1);
  const {descriptor, errors} = parse(source,{filename:path});
  if (errors.length) throw new Error("Cannot parse " + path + ": " + errors[0]);
  for (const block of [descriptor.scriptSetup,descriptor.script]) {
    if (block) script(block.content,block.loc.start.line);
  }
  function template(node) {
    for (const prop of node.props ?? []) {
      if (prop.exp?.content && ["if","else-if"].includes(prop.name) && prop.exp.content.includes("query")) {
        selectors(syntax(path,prop.exp.content),path,add);
      }
    }
    for (const child of node.children ?? []) template(child);
  }
  if (descriptor.template?.ast) template(descriptor.template.ast);
}
