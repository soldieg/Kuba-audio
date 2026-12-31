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
      const values = () => page.evaluate(() => JSON.parse(localStorage.test));
      const curve = async () => (await values()).curve;
      const take = () => page.evaluate(() => sent.splice(0));
      const openTab = (name) => page.click(`[data-tab=${name}]`);
      const shot = async (name) => {
        if (process.env.KUBA_SHOTS)
          await page.screenshot({ path: path.join(process.env.KUBA_SHOTS, `${locale}-${name}.png`), fullPage: name !== 'full' });
      };
      const slide = (id, value) =>
        page.locator(id).evaluate((e, v) => {
          e.value = v;
          e.dispatchEvent(new Event('input'));
        }, value);

      // Equalizer: presets, exact values, steps, undo and presets rewritten by the user.
      await openTab('eq');
      const presets = page.locator('#eqPresets button');
      await presets.nth(1).click();
      assert.equal((await curve()).l[0], 5);
      await page.selectOption('#eqBand', '0');
      await page.fill('#eqValue', '3.25');
      await page.locator('#eqValue').press('Enter');
      assert.equal((await curve()).l[0], 3.25);
      await page.click('#gainMore');
      await page.click('#gainMore');
      await page.click('#gainLess');
      assert.equal((await curve()).r[0], 3.75);
      await page.click('#bandNext');
      await page.click('#gainLess');
      assert.equal((await curve()).l[1], 3.5);
      await page.click('#allMore');
      assert.equal((await curve()).l[9], 0.5);
      await page.click('#eqKeep');
      const mine = await curve();
      await presets.nth(0).click();
      assert.deepEqual((await curve()).l, Array(10).fill(0));
      await presets.nth(1).click();
      assert.deepEqual(await curve(), mine);
      await page.click('#eqFactory');
      assert.equal((await curve()).l[0], 5);
      assert.deepEqual((await values()).custom, {});

      // The chart is locked until the user allows drawing.
      const drag = async () => {
        await page.locator('#musicChart').scrollIntoViewIfNeeded();
        const r = await page.locator('#musicChart').boundingBox();
        await page.mouse.move(r.x + 27, r.y + 90);
        await page.mouse.down();
        await page.mouse.move(r.x + 27, r.y + 15, { steps: 4 });
        await page.mouse.up();
      };
      const before = await curve();
      await drag();
      assert.deepEqual(await curve(), before);
      await page.check('#eqUnlock');
      await drag();
      await page.waitForFunction(() => JSON.parse(localStorage.test).curve.l[0] === 12);

      // Band layouts, one ear at a time and balance.
      const drawn = await curve();
      for (const n of [31, 15, 10]) {
        await page.selectOption('#eqBands', String(n));
        assert.equal((await curve()).l.length, n);
        assert.equal((await curve()).r.length, n);
      }
      const undo = page.getByRole('button', { name: /^(Desfazer|Undo)$/ }).first();
      for (let i = 0; i < 3; i++) await undo.click();
      assert.deepEqual(await curve(), drawn);
      await page.selectOption('#eqBands', '31');
      await page.click('[data-ear=l]');
      await presets.first().click();
      assert.deepEqual((await curve()).l, Array(31).fill(0));
      assert.equal((await curve()).r[0], 12);
      await page.click('[data-ear=both]');
      await slide('#eqBalance', -2);
      await slide('#eqBalance', -3);
      assert.equal((await curve()).bal, -3);
      // One drag of a slider is one undo step.
      await undo.click();
      assert.equal((await curve()).bal, 0);
      await slide('#eqBalance', -3);
      await page.locator('#eqBalance').dispatchEvent('change');

      // Saved profiles, import and export.
      await page.fill('#eqBank input', 'Teste');
      await page.locator('#eqBank button').click();
      assert.equal((await values()).preset, 's:Teste');
      const importCurve = async (text) => {
        await page.fill('#eqTransfer input', text);
        await page.locator('#eqTransfer button').last().click();
      };
      const kept = await curve();
      for (const bad of ['[999]', '[1,2,3]', '{"l":[1],"r":[1],"bal":0}', 'x']) await importCurve(bad);
      assert.deepEqual(await curve(), kept);
      await importCurve('[1,2,3,4,5,6,7,8,9,10]');
      assert.equal((await curve()).r[9], 10);
      await page.locator('#eqSaved button').first().click();
      assert.deepEqual(await curve(), kept);
      await page.click('#eqBase summary');
      await page.fill('#eqBase textarea', Array.from({ length: 12 }, (_, i) => `${20 * 2 ** i}; ${i}`).join('\n'));
      await page.locator('#eqBase button').first().click();
      assert.equal((await values()).base.length, 31);
      assert.equal((await values()).base[17], 0);

      // Power and synchronisation with Android.
      assert.deepEqual((await take()).filter((x) => x.action.startsWith('eq')), []);
      await page.click('#eqPower');
      assert.deepEqual(await take(), [{ action: 'eq-apply', value: await curve() }]);
      await page.evaluate((c) => window.kubaEq({ state: 'active', curve: c }), await curve());
      assert.deepEqual(await take(), []);
      await shot('eq');
      await presets.nth(1).click();
      assert.deepEqual(await take(), [{ action: 'eq-apply', value: await curve() }]);
      await page.click('#eqPower');
      assert.deepEqual(await take(), [{ action: 'eq-off' }]);
      await page.evaluate(() => window.kubaEq({ state: 'unsupported' }));
      assert.notEqual(await page.locator('#eqStatus').textContent(), '');

      // Large chart: the button asks Android to rotate, and the back key closes it.
      await page.click('#eqFull');
      assert.deepEqual(await take(), [{ action: 'landscape', value: true }]);
      await page.setViewportSize({ width: 800, height: 360 });
      await page.waitForFunction(() => document.querySelector('#musicChart').clientHeight > 120);
      assert.equal(await page.evaluate(() => document.querySelector('#eqStage').scrollHeight), 360);
      await shot('full');
      await page.evaluate(() => window.kubaBack());
      assert.deepEqual(await take(), [{ action: 'landscape', value: false }]);
      // The browser merges resizes that arrive together, so wait until the page has seen the portrait one.
      await page.evaluate(() => {
        window.portraitSeen = false;
        window.addEventListener('resize', () => (window.portraitSeen = window.innerWidth < window.innerHeight), { once: true });
      });
      await page.setViewportSize({ width: 390, height: 850 });
      await page.waitForFunction(() => window.portraitSeen);
      assert.equal(await page.evaluate(() => document.body.classList.contains('eqFull')), false);
      await page.setViewportSize({ width: 800, height: 360 });
      await page.waitForFunction(() => document.body.classList.contains('eqFull'));
      await page.setViewportSize({ width: 390, height: 850 });
      await page.waitForFunction(() => !document.body.classList.contains('eqFull'));
      await page.reload();
      await openTab('eq');
      await page.evaluate((c) => window.kubaEq({ state: 'active', curve: c }), await curve());
      assert.deepEqual(await take(), []);

      // Hearing test. Equal levels at every tone must stay inside 6 dB.
      await page.click('#hearing summary');
      for (let i = 0; i < 15; i++) await page.click('#nextTone');
      const tones = (await take()).filter((x) => x.action.startsWith('tone'));
      assert.deepEqual(tones[0], { action: 'tone', value: { hz: 125, ear: 0, db: -50 } });
      assert.deepEqual(tones[13].value, { hz: 8000, ear: 1, db: -50 });
      assert.equal(tones[14].action, 'tone-stop');
      const heard = await curve();
      assert.deepEqual(heard.l, heard.r);
      assert(heard.l.every((g) => Math.abs(g) <= 6) && heard.l.some(Boolean));
      await page.click('#nextTone');
      await openTab('anc');
      assert.equal((await take()).at(-1).action, 'tone-stop');

      const sides = { anc: [-18, -18], trans: [-6, -6] };
      const update = (extra) =>
        page.evaluate(
          (x) =>
            window.kubaUpdate({
              busy: false, connected: true, controlsReady: true, mode: 'anc', battery: 82,
              gains: { anc: -18, trans: -6 }, ...x,
            }),
          { sides, ...extra },
        );
      await update();
      // Cycle chosen by tapping: remove Transparency and Normal goes to the end.
      await page.click('[data-cycle=transparencia]');
      assert.deepEqual((await values()).cycle, ['normal', 'anc']);
      await page.click('[data-cycle=anc]');
      assert.deepEqual((await values()).cycle, ['normal', 'anc']);
      await page.click('[data-cycle=transparencia]');
      await page.click('[data-cycle=normal]');
      await page.click('[data-cycle=normal]');
      assert.deepEqual((await values()).cycle, ['anc', 'transparencia', 'normal']);
      await take();
      await page.click('#cycleGo');
      assert.deepEqual(await take(), [{ action: 'mode', value: 'transparencia' }]);

      // Gains with five decimal places, together and per side.
      await page.click('#anc');
      await page.fill('#anc', '-17.12345');
      await page.press('#anc', 'Enter');
      await page.click('#apply');
      assert.deepEqual(await take(), [{ action: 'apply', value: { anc: -17.12345 } }]);
      await page.evaluate(() => window.kubaUpdate({ clearDraft: true }));
      const fields = page.locator('#ancSides input');
      await fields.nth(1).fill('-20.00001');
      await update();
      assert.equal(await fields.nth(1).inputValue(), '-20.00001');
      await page.click('[data-sides=anc]');
      assert.deepEqual(await take(), [{ action: 'apply', value: { anc: [-18, -20.00001] } }]);
      await openTab('trans');
      await page.locator('#transSides input').first().fill('4');
      await page.click('[data-sides=trans]');
      assert.deepEqual(await take(), []);
      await shot('trans');
      await openTab('anc');

      // Gain sweep: temporary values, manual steps and the final choice.
      await page.click('#finderGo');
      await page.waitForFunction(() => sent.length >= 2);
      assert.deepEqual((await take()).slice(0, 2).map((x) => x.value), [
        { anc: -24, temp: true },
        { anc: -23.5, temp: true },
      ]);
      // Cancel while a command runs waits, then puts back the gain of each side.
      await update({ busy: true });
      await page.locator('#finder button').nth(4).click();
      assert.deepEqual(await take(), []);
      await update();
      assert.deepEqual(await take(), [{ action: 'apply', value: { anc: -18, temp: true } }]);
      await page.click('#finderGo');
      await page.click('#finderGo');
      await page.locator('#finder button').nth(3).click();
      const chosen = (await take()).at(-1);
      assert.equal(chosen.action, 'apply');
      assert.equal(chosen.value.temp, undefined);

      // Room level: quiet keeps the lower limit, loud moves towards the other one, Stop restores.
      await page.click('#roomGo');
      assert.equal((await take()).at(-1).action, 'mic-level');
      await page.evaluate(() => window.kubaMic({ state: 'level', rms: -65 }));
      assert.deepEqual((await take()).at(-1), { action: 'apply', value: { anc: -24, temp: true } });
      await page.evaluate(() => window.kubaMic({ state: 'level', rms: -20 }));
      assert.deepEqual(await take(), []);
      await shot('anc');
      await page.click('#roomGo');
      assert.deepEqual(await take(), [{ action: 'mic-clear' }, { action: 'apply', value: { anc: -18, temp: true } }]);

      // A refused microphone ends the test instead of listening forever.
      await page.click('#roomGo');
      await take();
      await page.evaluate(() => window.kubaMic({ state: 'denied' }));
      assert.deepEqual(await take(), [{ action: 'apply', value: { anc: -18, temp: true } }]);
      assert(await page.locator('#micTest button').first().isEnabled());

      await openTab('profiles');
      await page.click('#saveRoom');
      const room = (await values()).rooms[0];
      assert.deepEqual(room, { mode: 'anc', gains: sides, eq: heard });
      await take();
      await page.click('#useRoom');
      assert.deepEqual(await take(), [{ action: 'profile', value: room }]);
      assert.deepEqual((await values()).history, [[-18, -6]]);
      // Automatic rules carry the curve that Android needs.
      await page.locator('[data-rule=call] select').first().selectOption('0');
      await page.locator('[data-rule=media] select').nth(1).selectOption('s:Teste');
      const rules = (await values()).rules;
      assert.deepEqual(rules[0], { kind: 'call', room: 0, curve: null });
      assert.deepEqual(rules[1], { kind: 'media', room: null, curve: kept });
      assert.equal(await page.locator('#appPick, #mediaAccess').count(), 0);
      await page.evaluate(() => window.kubaPanel({ show: true, hideIcon: false }));
      await shot('profiles');
      await take();
      await page.locator('#gainHistory button').first().click();
      assert.deepEqual(await take(), []);
      await openTab('anc');
      await page.click('#apply');
      assert.deepEqual(await take(), [{ action: 'apply', value: { anc: -18, trans: -6 } }]);

      assert.deepEqual(await page.locator('#tabs button').evaluateAll((all) => all.map((b) => b.dataset.tab)), ['anc', 'trans', 'eq', 'profiles']);
      assert(!(await page.isVisible('#runCheck')));
      await page.click('#experimentalButton');
      await page.click('#hideIcon');
      assert.deepEqual(await take(), [{ action: 'panel', value: { show: true, hideIcon: true } }]);
      await page.click('#runCheck');
      assert.deepEqual(await take(), [{ action: 'diagnose' }]);
      await page.evaluate(() => window.kubaReport({ text: '[≠] Chip: 0x39 = 08', odd: 1, failed: 0 }));
      await page.click('#sendReport');
      const [issue] = await take();
      assert(issue.action === 'issue' && issue.value.body.includes('Chip: 0x39 = 08'));
      await page.evaluate(() => window.kubaFilters([Array(501).fill(0), Array(501).fill(1)]));
      await shot('device');

      // Existing microphone test.
      await openTab('anc');
      await page.evaluate(() =>
        window.kubaMic({ state: 'ready', input: 'USB', bands: Array(9).fill(-18), rms: -18, peak: -3, seconds: 5 }),
      );
      const auto = page.locator('#micTest button').filter({ hasText: '60 s' });
      await auto.click();
      assert.equal((await take()).at(-1).action, 'mic-auto');
      await page.evaluate(() => window.kubaMic({ state: 'ambient', seconds: 4, rms: -28 }));
      assert(await auto.isDisabled());
      await page.evaluate(() => window.kubaMic({ state: 'noRoute' }));
      assert(await auto.isEnabled());
      for (const name of ['anc', 'trans', 'eq', 'profiles']) {
        await openTab(name);
        for (const width of [320, 390, 700, 1100]) {
          await page.setViewportSize({ width, height: 850 });
          assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width, name + width);
        }
      }
      await page.setViewportSize({ width: 390, height: 850 });

      // Data written by earlier versions must survive the update.
      await page.evaluate(() => {
        const bass = [5, 4, 3, 1, 0, 0, 0, 0, 0, 0];
        const other = { l: Array(15).fill(2), r: Array(15).fill(1), bal: 0 };
        localStorage.test = JSON.stringify({
          slots: [bass, other], saved: [{ name: 'Antigo', bands: bass }],
          rooms: [[-19, -1], null, null, null], history: [[-18, -6]], auto: { call: 0, game: null, media: null },
        });
      });
      await page.reload();
      await openTab('eq');
      await slide('#eqBalance', 1);
      const migrated = await values();
      assert.equal(migrated.curve.l[0], 5);
      assert.equal(migrated.saved[0].curve.r[0], 5);
      assert.equal(migrated.saved[1].curve.r[0], 1);
      assert.deepEqual(migrated.rooms[0].gains, { anc: [-19, -19], trans: [-1, -1] });
      assert.deepEqual(migrated.rules, [{ kind: 'call', room: 0, curve: null }]);
      // Rules for one app, from version 1.4.0, go away and everything else stays.
      await page.evaluate(() => {
        const d = JSON.parse(localStorage.test);
        d.auto.push({ app: 'music.app', name: 'X', room: 1, eq: '' });
        localStorage.test = JSON.stringify(d);
      });
      await page.reload();
      await openTab('eq');
      await slide('#eqBalance', 2);
      const kept140 = await values();
      assert.deepEqual(kept140.rules, migrated.rules);
      assert.deepEqual(kept140.saved, migrated.saved);
      assert.deepEqual(kept140.rooms, migrated.rooms);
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
