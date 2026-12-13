import { execFileSync } from 'node:child_process';
import { REPO_ROOT, resolveSeikika } from '../../lib/cli-describe';

export function GET() {
  const html = execFileSync(resolveSeikika(), ['report', 'integrations/portal', '--fixtures', '-o', 'html'],
    { cwd: REPO_ROOT, encoding: 'utf8', maxBuffer: 32 * 1024 * 1024 });
  return new Response(html, { headers: { 'Content-Type': 'text/html; charset=utf-8' } });
}
