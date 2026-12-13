import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { REPO_ROOT } from '../../lib/cli-describe';

export function GET() {
  const html = readFileSync(join(REPO_ROOT, 'npm/site/.generated/handbook.html'));
  return new Response(html, { headers: { 'Content-Type': 'text/html; charset=utf-8' } });
}
