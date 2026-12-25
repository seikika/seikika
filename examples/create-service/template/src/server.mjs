import { createServer } from 'node:http';
import { pathToFileURL } from 'node:url';

export const server = createServer((request, response) => {
  const healthy = request.url === '/healthz';
  response.writeHead(healthy ? 200 : 404, { 'content-type': 'text/plain' });
  response.end(healthy ? 'ok' : 'not found');
});

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  server.listen(Number(process.env.PORT ?? 8080));
}
