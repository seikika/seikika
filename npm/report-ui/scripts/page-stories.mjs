// Match static Storybook entry routes, without executing a fixture or trusting a
// matching title. A declared route is evidence of an example, not task success.
import ts from "typescript";
import { storyNameFromExport, toId } from "storybook/internal/csf";
import { syntax } from "./page-discovery.mjs";

const presets = new Map(Object.entries({
  overview:"overview", catalog:"catalog", catalogKind:"catalog/:id", entity:"entity/:id",
  scorecards:"scorecards", scorecard:"scorecard/:id", rule:"rule/:id/:id",
  tracks:"tracks", track:"track/:id", campaigns:"campaigns", campaign:"campaign/:id",
  compare:"compare", compareFactor:"compare/:id",
}));

function literal(node, constants) {
  if (!node) return;
  if (ts.isStringLiteralLike(node)) return node.text;
  if (ts.isIdentifier(node)) return constants.get(node.text);
  if (ts.isPropertyAccessExpression(node) && node.expression.getText() === "r" && constants.has("r")) return presets.get(node.name.text);
  if (ts.isCallExpression(node) && node.expression.getText() === "encodeURIComponent") return ":id";
  if (ts.isBinaryExpression(node) && node.operatorToken.kind === ts.SyntaxKind.PlusToken) {
    const left = literal(node.left, constants);
    const right = literal(node.right, constants);
    if (left !== undefined && right !== undefined) return left + right;
  }
}

function entry(node) {
  if (ts.isCallExpression(node)) return node;
  if (ts.isObjectLiteralExpression(node)) {
    const spread = node.properties.find(ts.isSpreadAssignment);
    if (spread && ts.isCallExpression(spread.expression)) return spread.expression;
  }
}

export function examples(path, source) {
  const file = syntax(path,source);
  const meta = file.statements.find(ts.isExportAssignment)?.expression;
  if (!meta || !ts.isObjectLiteralExpression(meta)) return [];
  const title = meta.properties.find(prop => prop.name?.getText() === "title")?.initializer;
  if (!title || !ts.isStringLiteral(title)) return [];
  const hosted = path.endsWith("/portal.stories.ts");
  const report = file.statements.some(node => ts.isImportDeclaration(node) && node.moduleSpecifier.text === "./report"
    && node.importClause?.namedBindings?.elements?.some(item => item.name.text === "page"));
  if (!hosted && !report) return [];
  const constants = new Map();
  const rows = [];
  for (const statement of file.statements.filter(ts.isVariableStatement)) {
    for (const {name,initializer} of statement.declarationList.declarations) {
      if (!initializer) continue;
      const call = entry(initializer);
      if (call?.expression.getText() === "routes") constants.set(name.getText(),"");
      else if (ts.isStringLiteralLike(initializer) || ts.isBinaryExpression(initializer)) {
        constants.set(name.getText(),literal(initializer,constants));
      }
      if (!statement.modifiers?.some(m => m.kind === ts.SyntaxKind.ExportKeyword)) continue;
      if (call?.expression.getText() !== (hosted ? "story" : "page")) continue;
      const route = literal(call.arguments[hosted ? 0 : 1],constants);
      if (!route) continue;
      const id = toId(title.text,storyNameFromExport(name.getText()));
      const tags = ts.getJSDocTags(statement).filter(tag => tag.tagName.text === "pageId");
      if (tags.length > 1) throw new Error("Duplicate story destination " + id);
      rows.push({id, route, path, exportName:name.getText(), pageId:tags[0]?.comment});
    }
  }
  return rows;
}

export function destination(route, routes) {
  const [path, query] = route.split("?");
  const [name, detail] = path.split("/");
  const params = new URLSearchParams(query);
  const view = params.get("view");
  const panel = params.get("panel");
  if (detail && (name === "rule" || name === "scorecard") && panel && panel !== "results") return name + "." + panel;
  if (name === "actions" && params.has("run")) return "actions.run";
  if (name === "overview" && view === "standards" && params.has("entity")) return "overview.standards.detail";
  if (name === "overview" && params.has("source")) return "federation.source";
  if (name === "overview" && params.has("card") && (!view || view === "practices")) return "federation.practice";
  if (name === "overview" && view === "practices" && params.has("right")) return "federation.pair";
  if (name === "catalog" && params.has("collection")) return "catalog.collection";
  if (view && !["cards","grid","names","brief"].includes(view)) {
    if (name === "overview" && view === "sources") return "federation.sources";
    return name + "." + (view === "classic" ? "full" : view);
  }
  return detail && routes.has(name + ".detail") ? name + ".detail" : name;
}
