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
      await page.click('#equalizer summary');
      const presets = page.locator('#equalizer .mixRow').first();
      await presets.locator('button').nth(1).click();
      const input = page.locator('#equalizer input:not([type=range])');
      await input.first().fill('Teste');
      await page.locator('#equalizer .mixRow').nth(3).locator('button').first().click();
      const values = () => page.evaluate(() => JSON.parse(localStorage.test));
      assert.equal((await values()).slots[0][0], 5);
      const transfer = page.locator('#equalizer .mixRow').last();
      await input.last().fill('[999]');
      await transfer.locator('button').last().click();
      assert.equal((await values()).slots[0][0], 5);
      await input.last().fill('[1,2,3,4,5,6,7,8,9,10]');
      await transfer.locator('button').last().click();
      assert.equal((await values()).slots[0][9], 10);
      const ab = page.locator('#equalizer .mixRow').nth(1);
      await ab.locator('button').nth(2).click();
      await ab.locator('button').nth(1).click();
      await page.locator('#musicChart').scrollIntoViewIfNeeded();
      const r = await page.locator('#musicChart').boundingBox();
      await page.mouse.move(r.x + 27, r.y + 90);
      await page.mouse.down();
      await page.mouse.move(r.x + 27, r.y + 15, { steps: 4 });
      await page.mouse.up();
      await page.waitForFunction(() => JSON.parse(localStorage.test).slots[1][0] === 12);
      assert.equal((await values()).slots[0][0], 1);
      assert.equal(await page.evaluate(() => sent.length), 0);
      await page.reload();
      assert.equal((await values()).saved[0].name, 'Teste');
      await page.evaluate(() => {
        window.kubaUpdate({
          busy: false,
          connected: true,
          controlsReady: true,
          gains: { anc: -18, trans: -6 },
        });
      });
      await page.click('#gainBank summary');
      await page.locator('#gainBank .mixRow').nth(1).locator('button').first().click();
      await page.locator('#gainBank .mixRow').nth(1).locator('button').last().click();
      assert.equal(await page.evaluate(() => sent.length), 0);
      await page.click('#apply');
      assert.deepEqual(await page.evaluate(() => sent[0]), {
        action: 'apply',
        value: { anc: -18, trans: -6 },
      });
      assert.deepEqual((await values()).history, [[-18, -6]]);
      await page.click('#ancBank summary');
      await page.evaluate(() => window.kubaFilters([Array(501).fill(0), Array(501).fill(1)]));
      await page.click('#equalizer summary');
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
