const { chromium } = require('playwright-core');
const assert = require('node:assert/strict');
const { pathToFileURL } = require('node:url');
const path = require('node:path');
const pagePath = path.resolve(
  __dirname,
  '../Kuba-Control-Android/app/build/intermediates/assets/debug/mergeDebugAssets/cuba_v4/index.html',
);
(async () => {
  const browser = await chromium.launch({ channel: 'chrome', headless: true });
  try {
    for (const locale of ['pt-BR', 'en-US']) {
      const page = await browser.newPage({ locale, viewport: { width: 390, height: 850 } });
      page.setDefaultTimeout(5000);
      const errors = [];
      page.on('pageerror', (e) => errors.push(String(e)));
      await page.addInitScript(() => {
        window.sent = [];
        window.KubaNative = {
          send: (x) => sent.push(JSON.parse(x)),
          studio: () => localStorage.getItem('test') || '',
          saveStudio: (d) => {
            localStorage.setItem('test', d);
            return true;
          },
        };
      });
      await page.goto(pathToFileURL(pagePath).href);
      await page.click('#equalizer > summary');
      const presets = page.locator('#equalizer .mixRow').first();
      await presets.locator('button').nth(1).click();
      await page.fill('#eqBank input', 'Teste');
      await page.locator('#eqBank button').first().click();
      const values = () => page.evaluate(() => JSON.parse(localStorage.test));
      const curve = async (slot) => (await values()).slots[slot];
      const importCurve = async (text) => {
        await page.fill('#eqTransfer input', text);
        await page.locator('#eqTransfer button').last().click();
      };
      assert.equal((await curve(0)).l[0], 5);
      for (const bad of ['[999]', '[1,2,3]', '{"l":[1],"r":[1],"bal":0}', 'x']) await importCurve(bad);
      assert.equal((await curve(0)).r[0], 5);
      await importCurve('[1,2,3,4,5,6,7,8,9,10]');
      assert.equal((await curve(0)).r[9], 10);
      const ab = page.locator('#equalizer .mixRow').nth(1);
      await ab.locator('button').nth(2).click();
      await ab.locator('button').nth(1).click();
      await page.locator('#musicChart').scrollIntoViewIfNeeded();
      const r = await page.locator('#musicChart').boundingBox();
      await page.mouse.move(r.x + 27, r.y + 90);
      await page.mouse.down();
      await page.mouse.move(r.x + 27, r.y + 15, { steps: 4 });
      await page.mouse.up();
      await page.waitForFunction(() => JSON.parse(localStorage.test).slots[1].l[0] === 12);
      assert.equal((await curve(0)).l[0], 1);
      // Band layouts, one ear at a time and balance.
      const drawn = await curve(1);
      for (const n of [31, 15, 10]) {
        await page.selectOption('#eqBands', String(n));
        assert.equal((await curve(1)).l.length, n);
        assert.equal((await curve(1)).r.length, n);
      }
      // Going to fewer bands interpolates, so Undo must bring the exact curve back.
      for (let i = 0; i < 3; i++) await ab.locator('button').nth(3).click();
      assert.deepEqual(await curve(1), drawn);
      await page.selectOption('#eqBands', '31');
      assert.equal((await curve(1)).l[0], 12);
      await page.click('[data-ear=l]');
      await presets.locator('button').first().click();
      assert.deepEqual((await curve(1)).l, Array(31).fill(0));
      assert.equal((await curve(1)).r[0], 12);
      await page.click('[data-ear=both]');
      await page.locator('#eqBalance').evaluate((e) => {
        e.value = -3;
        e.dispatchEvent(new Event('input'));
      });
      assert.equal((await curve(1)).bal, -3);
      assert.equal(await page.evaluate(() => sent.length), 0);
      const take = () => page.evaluate(() => sent.splice(0));
      await page.click('#eqPower');
      assert.deepEqual(await take(), [{ action: 'eq-apply', value: await curve(1) }]);
      await page.evaluate((c) => window.kubaEq({ state: 'active', curve: c }), await curve(1));
      assert.deepEqual(await take(), []);
      await presets.locator('button').nth(1).click();
      assert.deepEqual(await take(), [{ action: 'eq-apply', value: await curve(1) }]);
      await page.click('#eqPower');
      assert.deepEqual(await take(), [{ action: 'eq-off' }]);
      await page.evaluate(() => window.kubaEq({ state: 'unsupported' }));
      assert.notEqual(await page.locator('#eqStatus').textContent(), '');
      await page.reload();
      // Reopening the app keeps the curve that is already playing, even when it is slot B.
      await page.evaluate((c) => window.kubaEq({ state: 'active', curve: c }), await curve(1));
      assert.deepEqual(await take(), []);
      assert.equal((await values()).saved[0].name, 'Teste');
      // Hearing test. Equal levels at every tone must boost where the ear needs less, never beyond 6 dB.
      await page.click('#equalizer > summary');
      await page.click('#hearing summary');
      for (let i = 0; i < 15; i++) await page.click('#nextTone');
      const tones = await take();
      assert.deepEqual(tones[0], { action: 'tone', value: { hz: 125, ear: 0, db: -50 } });
      assert.deepEqual(tones[13].value, { hz: 8000, ear: 1, db: -50 });
      assert.equal(tones[14].action, 'tone-stop');
      const heard = await curve(1);
      assert.deepEqual(heard.l, heard.r);
      assert.equal(heard.l[17], 0);
      assert.equal(heard.l[8], -6);
      await page.click('#nextTone');
      await page.click('#hearing summary');
      await page.waitForFunction(() => sent.at(-1).action === 'tone-stop');
      await take();
      const sides = { anc: [-18, -18], trans: [-6, -6] };
      const update = (extra) =>
        page.evaluate(
          (x) =>
            window.kubaUpdate({
              busy: false,
              connected: true,
              controlsReady: true,
              mode: 'anc',
              gains: { anc: -18, trans: -6 },
              ...x,
            }),
          { sides, ...extra },
        );
      await update();
      // Cycle order chosen by the user.
      await page.selectOption('#modeCycle', '1');
      await page.click('#cycleGo');
      assert.deepEqual(await take(), [{ action: 'mode', value: 'transparencia' }]);
      await page.click('#gainBank summary');
      await page.click('#saveRoom');
      const room = (await values()).rooms[0];
      assert.deepEqual(room, { mode: 'anc', gains: sides, eq: heard });
      await take();
      await page.click('#useRoom');
      assert.deepEqual(await take(), [{ action: 'profile', value: room }]);
      assert.deepEqual((await values()).history, [[-18, -6]]);
      await page.click('#sideGains summary');
      const fields = page.locator('#sideGains input');
      await fields.nth(1).fill('-20');
      await update();
      assert.equal(await fields.nth(1).inputValue(), '-20');
      await page.click('#applySides');
      assert.deepEqual(await take(), [{ action: 'apply', value: { anc: [-18, -20], trans: [-6, -6] } }]);
      await fields.nth(2).fill('4');
      await page.click('#applySides');
      assert.deepEqual(await take(), []);
      await page.click('#autoProfile summary');
      await page.selectOption('[data-auto=call]', '0');
      assert.deepEqual(await take(), [{ action: 'auto' }]);
      assert.equal((await values()).auto.call, 0);
      await page.locator('#gainBank .mixRow').nth(2).locator('button').first().click();
      await page.click('#apply');
      assert.deepEqual(await page.evaluate(() => sent[0]), {
        action: 'apply',
        value: { anc: -18, trans: -6 },
      });
      await page.click('#ancBank summary');
      await page.evaluate(() => window.kubaFilters([Array(501).fill(0), Array(501).fill(1)]));
      await page.evaluate(() =>
        window.kubaMic({
          state: 'ready',
          input: 'USB',
          bands: Array(9).fill(-18),
          rms: -18,
          peak: -3,
          seconds: 5,
        }),
      );
      for (const width of [320, 390, 700, 1100]) {
        await page.setViewportSize({ width, height: 850 });
        assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width);
      }
      assert.equal(await page.evaluate(() => sent.length), 1);
      const auto = page.locator('#micTest button').filter({hasText:'60 s'});
      await auto.click();
      assert.equal(await page.evaluate(() => sent.at(-1).action), 'mic-auto');
      await page.evaluate(() => window.kubaMic({state:'ambient', seconds:4, rms:-28}));
      assert(await auto.isDisabled());
      assert((await page.locator('#micTest').innerText()).includes('4/60 s'));
      await page.locator('#micTest button').filter({hasText:/Cancelar|Cancel/}).click();
      assert.equal(await page.evaluate(() => sent.at(-1).action), 'mic-clear');
      await page.evaluate(() => window.kubaMic({state:'noRoute'}));
      assert(await auto.isEnabled());
      assert.deepEqual(errors, []);
      if (process.env.KUBA_SHOTS) {
        await page.setViewportSize({ width: 390, height: 850 });
        await page.locator('.controls').screenshot({ path: path.join(process.env.KUBA_SHOTS, locale + '.png') });
      }
      // Data written by earlier versions must survive the update.
      await page.evaluate(() => {
        const old = [5, 4, 3, 1, 0, 0, 0, 0, 0, 0];
        localStorage.test = JSON.stringify({
          slots: [old, old],
          saved: [{ name: 'Antigo', bands: old }],
          rooms: [[-19, -1], null, null, null],
          history: [[-18, -6]],
        });
      });
      await page.reload();
      await page.click('#equalizer > summary');
      await page.locator('#eqBalance').evaluate((e) => {
        e.value = 1;
        e.dispatchEvent(new Event('input'));
      });
      const migrated = await values();
      assert.equal(migrated.saved[0].curve.r[0], 5);
      assert.deepEqual(migrated.rooms[0].gains, { anc: [-19, -19], trans: [-1, -1] });
      assert.deepEqual(errors, []);
      console.log(locale, 'OK');
      await page.close();
    }
  } finally {
    await browser.close();
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
