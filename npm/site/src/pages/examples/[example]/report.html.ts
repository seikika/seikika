import { execFileSync } from 'node:child_process';
import { getCollection } from 'astro:content';
import type { APIRoute } from 'astro';
import { REPO_ROOT, resolveSeikika } from '../../../lib/cli-describe';

export async function getStaticPaths() {
  const examples = await getCollection('examples', ({ data }) => data.fixtureReport);
  return examples.map(({ id }) => ({ params: { example: id } }));
}

export const GET: APIRoute = ({ params }) => {
  const html = execFileSync(resolveSeikika(), [
    'report', `examples/${params.example}`, '--fixtures', '-o', 'html',
  ], { cwd: REPO_ROOT, encoding: 'utf8', maxBuffer: 32 * 1024 * 1024 });
  return new Response(html, { headers: { 'Content-Type': 'text/html; charset=utf-8' } });
};
