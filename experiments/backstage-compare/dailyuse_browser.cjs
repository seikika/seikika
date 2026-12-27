// Round-2 R2-D browser channel: drive each product's real web UI and read the rendered facts a
// person sees for one component, plus (Seikika) the per-user scorecard gate. Uses the pre-installed
// Playwright + Chromium. Start the two servers first with dailyuse_agent.py (Seikika in dev mode so
// the UI can carry an identity via ?as=user:…), then:  node dailyuse_browser.cjs
//
// What it checks:
//   Seikika  — as owner p3 and outsider p20, open #entity/component:c15 and read Owner/System/
//              Lifecycle (public, both see) and the scorecard rule count (owner sees "1 of 1",
//              outsider sees "0 of 0" — the detail facet is gated).
//   Backstage — open the component page; records whether the frontend is browsable at all (guest
//              sign-in is disabled in the bench install).
//
// Config via env: SEIKIKA_UI_URL (default http://127.0.0.1:18091), BS_URL (default
// http://127.0.0.1:7007), COMPONENT (default component:c15).
const { chromium } = require('playwright');

const SEIKIKA = process.env.SEIKIKA_UI_URL || 'http://127.0.0.1:18091';
const BS = process.env.BS_URL || 'http://127.0.0.1:7007';
const COMPONENT = process.env.COMPONENT || 'component:c15';

async function seikikaEntity(browser, user) {
  const pg = await browser.newPage({ deviceScaleFactor: 1 });
  try {
    await pg.goto(`${SEIKIKA}/?as=${encodeURIComponent(user)}#entity/${encodeURIComponent(COMPONENT)}`,
      { waitUntil: 'networkidle', timeout: 20000 });
    await pg.waitForTimeout(4000);
    const txt = (await pg.innerText('body')).replace(/\s+/g, ' ');
    // the detail column follows the "Service N / Component · … scorecard" heading
    const m = txt.match(/Service \d+ Component · \d+ scorecard[\s\S]{0,700}/);
    const detail = m ? m[0] : txt.slice(-700);
    const rule = (detail.match(/(\d+) of (\d+) pass/) || [null, '?', '?']);
    return {
      account: (txt.match(/Account:\s*(Person \d+)/) || [])[1] || null,
      ownerTeam: /Owner Team 3/.test(detail),
      systemS7: /System System 7/.test(detail),
      lifecycle: /Lifecycle experimental/.test(detail),
      healthSummary: /health Bronze/.test(detail),
      ruleCount: `${rule[1]} of ${rule[2]} pass`,
    };
  } finally { await pg.close(); }
}

(async () => {
  const b = await chromium.launch({ executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE || undefined });
  const out = { component: COMPONENT };

  out.seikika = {
    p3_owner: await seikikaEntity(b, 'user:p3'),
    p20_outsider: await seikikaEntity(b, 'user:p20'),
  };

  // Backstage: can the frontend even be browsed?
  {
    const pg = await b.newPage({ deviceScaleFactor: 1 });
    try {
      await pg.goto(`${BS}/`, { waitUntil: 'domcontentloaded', timeout: 25000 });
      await pg.waitForTimeout(1500);
      await pg.getByRole('button', { name: /enter/i }).click({ timeout: 8000 }).catch(() => {});
      await pg.waitForTimeout(3000);
      const txt = (await pg.innerText('body')).replace(/\s+/g, ' ');
      out.backstage = {
        browsable: !/enter as a guest|cannot sign in as a guest/i.test(txt),
        message: (txt.match(/cannot sign in as a guest[^.]*\./i) || [])[0] || null,
      };
    } catch (e) { out.backstage = { error: String(e).slice(0, 160) }; }
    finally { await pg.close(); }
  }

  await b.close();

  // grade
  const s = out.seikika;
  const publicOk = ['p3_owner', 'p20_outsider'].every(w =>
    s[w].ownerTeam && s[w].systemS7 && s[w].lifecycle && s[w].healthSummary);
  const gateOk = /1 of 1/.test(s.p3_owner.ruleCount) && /0 of 0/.test(s.p20_outsider.ruleCount);
  out.verdict = {
    seikika_public_facts_both_users: publicOk,
    seikika_detail_gate_visible: gateOk,     // owner sees rule, outsider does not
    backstage_browsable: out.backstage.browsable === true,
  };
  console.log(JSON.stringify(out, null, 1));
})();
