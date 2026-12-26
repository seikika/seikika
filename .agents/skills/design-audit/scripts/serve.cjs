// A static server for one directory, on a loopback port the kernel picks, so nothing left over from
// an earlier round can answer in its place (#648).
const fs = require("fs");
const http = require("http");
const path = require("path");

const TYPES = {
  ".css": "text/css", ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".json": "application/json",
  ".mjs": "text/javascript", ".png": "image/png", ".svg": "image/svg+xml", ".wasm": "application/wasm",
  ".webp": "image/webp", ".woff2": "font/woff2",
};

// Serves the files under `dir`, a directory request as its index.html. Resolves to {url, close}.
async function serve(dir) {
  const root = fs.realpathSync(dir);
  const server = http.createServer((request, response) => {
    const fail = (status) => response.writeHead(status).end();
    let file;
    try {
      file = path.join(root, decodeURIComponent(new URL(request.url, "http://localhost").pathname));
      if (fs.statSync(file).isDirectory()) file = path.join(file, "index.html");
      file = fs.realpathSync(file);
    } catch {
      return fail(404);
    }
    if (!file.startsWith(root + path.sep)) return fail(404);
    response.setHeader("content-type", TYPES[path.extname(file)] || "application/octet-stream");
    fs.createReadStream(file).on("error", () => fail(500)).pipe(response);
  });
  await new Promise((resolve, reject) => server.once("error", reject).listen(0, "127.0.0.1", resolve));
  return {
    url: `http://127.0.0.1:${server.address().port}`,
    close: () => {
      server.closeAllConnections();
      server.close();
    },
  };
}

module.exports = { serve };
