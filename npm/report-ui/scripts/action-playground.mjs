// The same browser exercise runs on the standalone lab and the embedded production page.
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { launchChromium } from './chromium.mjs';

const axe = createRequire(import.meta.url).resolve('axe-core/axe.min.js');
export async function checkActionPlayground(browser, url) {
  for (const width of [390, 1280]) {
    const page = await browser.newPage({ viewport: { width, height: 900 } });
    const errors = [];
    page.on('pageerror', error => errors.push(error.message));
    await page.goto(url);
    let frame = page.mainFrame();
    if (!new URL(url).pathname.includes('/action-playground/')) {
      const standalone = page.getByRole('link', { name: 'Open the playground in its own tab' });
      assert.equal(await standalone.evaluate(link => link.href), new URL('../../action-playground/', url).href);
      const embed = page.getByTitle('Interactive self-service action playground');
      assert.equal(await embed.count(), 1, 'the guide embeds one action playground');
      await embed.scrollIntoViewIfNeeded();
      const expected = new URL('../../action-playground/index.html', url).href;
      frame = page.frames().find(child => child.url() === expected)
        ?? await page.waitForEvent('framenavigated', {
          predicate: child => child.url() === expected, timeout: 10000,
        });
    }
    const select = frame.getByLabel('Example', { exact: true });
    const click = label => frame.getByRole('button', {name: label, exact: true}).click();
    const assertRun = async text => assert.equal(await frame.locator('dt').filter({hasText: /^Run$/})
      .locator('xpath=following-sibling::dd[1]').innerText(), text);
    for (const [id, partial, complete] of [
      ['fix', 'Fix main independently', 'Merge proposed commit'],
      ['database', 'Create database', 'Bind workload'],
      ['rollback', 'Set health check passing', 'Deploy requested release'],
    ]) {
      await select.selectOption(id);
      await click('Preview as requester'); await click('Submit request');
      if (id === 'rollback') await click('Approve as Bob');
      await click('Finish executor job'); await click(partial); await click('Refresh evidence');
      await assertRun(id === 'fix' ? 'Proposed' : 'Verifying');
      await click(complete); await click('Refresh evidence'); await assertRun('Succeeded · verified');
    }
    // Reopening the request must retain the cancelled run's history, while Git's base persists.
    await select.selectOption('fix');
    for (const action of ['Preview as requester', 'Submit request', 'Finish executor job',
      'Merge proposed commit', 'Cancel as requester', 'Preview as requester']) await click(action);
    assert.match(await frame.locator('#previous').innerText(), /Attempt 1 .*proposed → cancelled/);
    await click('Submit request'); await click('Finish executor job');
    await assertRun('Unverified');
    assert.match(await frame.locator('#journal').innerText(), /Attempt 2 .*executor_succeeded → verifying → unverified/);
    assert.match(await frame.locator('#facts').innerText(), /Base already contained the requested change/);

    await select.selectOption('rollback');
    for (const action of ['Preview as requester', 'Submit request', 'Try requester approval', 'Change proposed effect',
      'Approve as Bob']) await click(action);
    await assertRun('Failed');
    assert.match(await frame.locator('#journal').innerText(), /approval_refused .*approved .*failed/);
    await frame.addScriptTag({path: axe});
    const findings = await frame.evaluate(async () => (await window.axe.run(document)).violations
      .filter(v => ['critical', 'serious'].includes(v.impact)).map(v => v.id));
    assert.deepEqual(findings, []);
    assert.ok(await frame.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    assert.deepEqual(errors, []);
    await page.close();
    console.log('Passed three Chromium journeys, accessibility and layout at width', width);
  }
}

if (import.meta.main) {
  const url = process.argv[2];
  if (!url) throw new Error('Pass a local playground or action guide URL');
  const browser = await launchChromium();
  try {
    await checkActionPlayground(browser, url);
  } finally {
    await browser.close();
  }
}
