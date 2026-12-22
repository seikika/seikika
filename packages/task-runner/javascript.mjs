// Trusted checkout only. Load the consumer's TypeScript, ESLint and actual flat config.
import {readFileSync, realpathSync} from "node:fs";
import {createRequire} from "node:module";
import {relative, resolve, sep} from "node:path";

const [project, config, ...inputs] = process.argv.slice(2);
const root = realpathSync(".");
const tools = createRequire(resolve(root, "package.json"));
const ts = tools("typescript");
const {ESLint} = tools("eslint");
const eslint = new ESLint({cwd: root, overrideConfigFile: resolve(config)});
const parsed = ts.getParsedCommandLineOfConfigFile(resolve(project), {}, {
  ...ts.sys, onUnRecoverableConfigFileDiagnostic() { throw Error("Cannot read project"); }
});
if (!inputs.length || !parsed || parsed.errors.length || parsed.projectReferences?.length)
  throw Error("Expected explicit inputs and one resolved TypeScript project");
const program = ts.createProgram(parsed.fileNames, parsed.options);
if (program.getOptionsDiagnostics().length || program.getGlobalDiagnostics().length)
  throw Error("Cannot establish compiler options or global declarations");

const records = new Map();
for (const input of inputs) {
  const file = realpathSync(input);
  const path = relative(root, file).split(sep).join("/");
  if (file !== resolve(input) || path.startsWith("../") || !/\.[cm]?[jt]sx?$/.test(path) ||
      /\.d\.[cm]?ts$/.test(path) || records.has(path))
    throw Error("Expected distinct local source files");
  const source = program.getSourceFile(file);
  const typed = /\.[cm]?tsx?$/.test(path);
  const checked = !!source && !parsed.options.noCheck &&
    (source.checkJsDirective?.enabled ?? (typed || !!parsed.options.checkJs));
  const diagnostics = checked ? [
    ...program.getSyntacticDiagnostics(source), ...program.getSemanticDiagnostics(source),
  ] : [];
  const effective = await eslint.calculateConfigForFile(file);
  const linted = !!effective && !await eslint.isPathIgnored(file) &&
    Object.values(effective.rules ?? {}).some(rule => (Array.isArray(rule) ? rule[0] : rule) > 0);
  const [result] = linted ? await eslint.lintText(readFileSync(file, "utf8"), {filePath: file}) : [];
  if (linted && (!result || result.fatalErrorCount)) throw Error("Incomplete lint of " + path);
  const data = {
    path, typed, checked, linted,
    typesClean: checked && !diagnostics.length,
    lintClean: linted && !result.messages.length,
    errors: diagnostics.map(d => "TS" + d.code),
    rules: result?.messages.map(m => m.ruleId ?? "configuration") ?? [],
  };
  records.set(path, {type: "record", kind: "source", externalId: "source:" + path, data});
}
for (const record of records.values()) console.log(JSON.stringify(record));
