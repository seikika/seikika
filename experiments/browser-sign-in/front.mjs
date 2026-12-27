// TLS in front of two replicas, one request to each in turn, as a load balancer without affinity.
import { readFileSync } from "node:fs";
import { request } from "node:http";
import { createServer } from "node:https";

const [port, tls, ...replicas] = process.argv.slice(2);
let turn = 0;
createServer({ key: readFileSync(`${tls}/key.pem`), cert: readFileSync(`${tls}/cert.pem`) }, (req, res) => {
  const to = request({
    host: "127.0.0.1", port: Number(replicas[turn++ % replicas.length]),
    method: req.method, path: req.url, headers: req.headers,
  }, (answer) => {
    res.writeHead(answer.statusCode, answer.rawHeaders);
    answer.pipe(res);
  });
  to.on("error", () => res.writeHead(502).end());
  req.pipe(to);
}).listen(Number(port), "127.0.0.1", () => console.log("front ready"));
