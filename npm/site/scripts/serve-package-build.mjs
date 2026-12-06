// Serve the same fresh output directory that the focused package verifier built.
import { preview } from 'astro';
import { join } from 'node:path';

export async function servePackageBuild(root, outDir) {
  const server = await preview({ root: join(root, 'npm/site'), outDir, logLevel: 'silent',
    server: { host: '127.0.0.1', port: 0 } });
  return { url: 'http://127.0.0.1:' + server.port, stop: () => server.stop() };
}
