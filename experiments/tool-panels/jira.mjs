// Asks the stand-in's Jira what the package asks, with jira.js: a client that nobody here wrote,
// which checks each field of an answer against its own model of Jira Cloud. The stand-in answers
// only the package's exact request, so an answer also shows that both clients send the same.
//   node jira.mjs   (in a directory where `npm install jira.js@6.6.0` ran)
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const { createCloudClient } = await import(pathToFileURL(resolve("node_modules/jira.js/dist/index.js")));
const { jira } = JSON.parse(await readFile(new URL(
  "../../crates/seikika-connector-http/tests/fixtures/tools.json", import.meta.url), "utf8"));

// Jira takes a list as `fields=a,b` and as `fields=a&fields=b`; the clients differ in that.
const sorted = (path) => {
  const { pathname, searchParams } = new URL(path, "http://jira");
  const fields = searchParams.getAll("fields").join(",");
  searchParams.set("fields", fields);
  searchParams.sort();
  return pathname + "?" + searchParams;
};
const [[asked, answer]] = Object.entries(jira.answers);
const seen = [];
const server = createServer((request, response) => {
  const [header, value] = jira.credential;
  const same = sorted(request.url) === sorted(asked) && request.headers[header] === value;
  seen.push(request.method + " " + sorted(request.url));
  response.writeHead(same ? 200 : 404, { "content-type": "application/json" });
  response.end(JSON.stringify(same ? answer : {}));
});
await new Promise((ready) => server.listen(0, "127.0.0.1", ready));

const { searchParams: sent } = new URL(asked, "http://jira");
const [email, apiToken] = Buffer.from(jira.credential[1].split(" ")[1], "base64").toString().split(":");
const client = createCloudClient({
  host: "http://127.0.0.1:" + server.address().port,
  auth: { type: "basic", email, apiToken },
});
try {
  const { issues } = await client.issueSearch.searchIssues({
    jql: sent.get("jql"), fields: sent.get("fields").split(","), maxResults: Number(sent.get("maxResults")),
  });
  console.log("ok   jira.js read " + issues.map((i) => i.key + " " + i.fields.status.name).join(", "));
} catch (error) {
  console.log("FAIL jira.js: " + error.message + "\n       it asked " + seen.join("\n       ")
    + "\n       not      GET " + sorted(asked));
  process.exitCode = 1;
}
server.close();
