// The web controls with a simulated headset: no Bluetooth is used.
const { chromium } = require('playwright-core');
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
process.chdir(path.resolve(__dirname, '..'));

function fakeSerial() {
  const crc = bytes => bytes.reduce((sum, byte) => {
    sum ^= byte << 8;
    for (let bit = 0; bit < 8; bit++) sum = ((sum << 1) ^ (sum & 0x8000 ? 0x1021 : 0)) & 0xffff;
    return sum;
  }, 0);
  const bits = db => {
    const view = new DataView(new ArrayBuffer(4));
    view.setFloat32(0, 10 ** (db / 20));
    return view.getUint32(0);
  };
  const gains = new Map([[0x14, 0x3e00e9f9], [0x58, 0x3e00e9f9], [0x44, 0x3f004dce], [0x5a, 0x3f004dce]]);
  const db = id => {
    const view = new DataView(new ArrayBuffer(4));
    view.setUint32(0, gains.get(id));
    return Number((20 * Math.log10(view.getFloat32(0))).toFixed(5));
  };
  const word = value => [0, 8, 16, 24].map(shift => value >>> shift & 255);
  const file = new Uint8Array(496);
  file.set([1, 0, 2, 0, 0, 0, 0, 0, 24, 1, 3, 0, 24, 1, 0xc8, 0]);
  for (let i = 0; i < 12; i++) new DataView(file.buffer).setFloat64(16 + i * 40, 1, true);
  class Port extends EventTarget {
    getInfo() { return { bluetoothServiceClassId: 0x1101 }; }
    async open() {
      this.readable = new ReadableStream({ start: reader => { this.incoming = reader; } });
      this.writable = new WritableStream({ write: bytes => this.reply(bytes) });
    }
    async close() {}
    reply(bytes) {
      const at = new DataView(bytes.buffer, bytes.byteOffset);
      const command = bytes[6];
      window.sent.push(command);
      const payload = [command, ...{
        4: () => [...new TextEncoder().encode('V2.1.1'), 0], 0x39: () => [7], 0x34: () => word(496),
        0x35: () => file.slice(at.getUint32(7, true), at.getUint32(7, true) + at.getUint32(11, true)),
        0x2a: () => word(gains.get(at.getUint32(7, true)) ?? bits(0)), 0x2c: () => Array(235).fill(0),
        0x2e: () => [1], 0x30: () => word(496), 0x3e: () => [1], 0x43: () => [10],
        0x29: () => { gains.set(at.getUint32(7, true), at.getUint32(11, true)); return []; },
      }[command]?.() ?? []];
      const body = [0xaa, 0x55, bytes[2], 0, payload.length & 255, payload.length >> 8, ...payload];
      const sum = crc(body);
      this.incoming.enqueue(Uint8Array.from([...body, sum & 255, sum >> 8]));
    }
  }
  window.sent = [];
  window.earbuds = () => ({ anc: [db(0x14), db(0x58)], trans: [db(0x44), db(0x5a)] });
  window.port = new Port();
  Object.defineProperty(navigator, 'serial', { value: { requestPort: async () => window.port } });
}

(async () => {
  const browser = await chromium.launch({ channel: 'chrome', headless: true });
  try {
    await Promise.all(['pt-BR', 'en-US'].map(async lang => {
      const page = await browser.newPage({ locale: lang, viewport: { width: 1100, height: 900 } });
      page.setDefaultTimeout(12000);
      const errors = [];
      page.on('pageerror', error => errors.push(error.message));
      page.on('dialog', dialog => dialog.accept());
      await page.addInitScript(fakeSerial);
      await page.route('http://localhost/**', route => {
        let file = 'docs' + new URL(route.request().url()).pathname;
        if (file.endsWith('/')) file += 'index.html';
        if (!fs.existsSync(file)) return route.fulfill({ status: 404 });
        return route.fulfill({ path: file, contentType: file.endsWith('.mjs') ? 'text/javascript' : undefined });
      });
      const earbuds = () => page.evaluate(() => window.earbuds());
      const idle = () => page.waitForFunction(() => !document.getElementById('live-controls').disabled);
      const pressed = () => page.locator('[data-modes] [aria-pressed=true]').getAttribute('data-mode');
      await page.goto('http://localhost/controles/');
      await page.click('#connect');
      await page.click('#accept');
      await idle();
      assert.equal(await page.inputValue('#anc'), '-18.00');

      await page.fill('#anc', '-17.12345');
      await page.click('#apply');
      await idle();
      assert.deepEqual((await earbuds()).anc, [-17.12345, -17.12345]);
      assert.equal(await page.inputValue('#anc'), '-17.12345');
      assert.equal(await page.locator('#history button').count(), 1);

      await page.fill('#anc-left', '-20');
      await page.fill('#anc-right', '-19.5');
      await page.click('#anc-sides');
      await idle();
      assert.deepEqual((await earbuds()).anc, [-20, -19.5]);
      assert.equal(await page.inputValue('#anc'), '', 'different sides have no single value');

      // Normal leaves the cycle, so the button goes from ANC to transparency.
      await page.click('[data-mode=anc]');
      await idle();
      await page.locator('#cycle button').first().click();
      await page.click('#cycle-go');
      await idle();
      assert.equal(await pressed(), 'trans');

      await page.click('#room-save');
      await page.click('#restore');
      await idle();
      assert.deepEqual(await earbuds(), { anc: [-18, -18], trans: [-6, -6] });
      await page.click('[data-mode=normal]');
      await idle();
      await page.click('#room-use');
      await idle();
      assert.deepEqual((await earbuds()).anc, [-20, -19.5]);
      assert.equal(await pressed(), 'trans');

      await page.click('#experimental summary');
      await page.fill('#finder-from', '-24');
      await page.click('#finder-go');
      await page.waitForFunction(() => window.earbuds().anc[0] === -23.5);
      assert(await page.isDisabled('#apply'), 'other controls wait for the search');
      await page.click('#finder-cancel');
      await idle();
      assert.deepEqual((await earbuds()).anc, [-20, -19.5], 'cancel puts both sides back');
      await page.click('#finder-go');
      await page.waitForFunction(() => window.earbuds().anc[0] === -24);
      await page.click('#finder-go');
      await idle();
      await page.click('#finder-keep');
      assert.deepEqual((await earbuds()).anc, [-24, -24]);

      await page.click('#curves-read');
      await page.waitForSelector('#curves svg');
      assert.equal(await page.locator('#curves path').count(), 2);

      await page.click('#full-check');
      await page.waitForSelector('#issue:not([hidden])');
      assert.match(await page.innerText('#details'), /\[ok\] Modes: 3 confirmed/);
      assert.equal(await pressed(), 'trans');

      if (process.env.KUBA_SHOTS) await page.screenshot({ path: `${process.env.KUBA_SHOTS}/web-${lang}.png`, fullPage: true });
      for (const width of [320, 360, 700, 1100]) {
        await page.setViewportSize({ width, height: 850 });
        assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width);
        const cut = await page.evaluate(() => [...document.querySelectorAll('button,input,summary,p')]
          .filter(item => item.clientWidth && item.scrollWidth > item.clientWidth + 2).map(item => item.id || item.innerText));
        assert.deepEqual(cut, [], `cut text at ${width}`);
        if (width === 360 && process.env.KUBA_SHOTS) await page.screenshot({ path: `${process.env.KUBA_SHOTS}/web-${lang}-360.png`, fullPage: true });
      }

      // Profiles, history and cycle survive a new visit.
      await page.reload();
      assert(await page.locator('#history button').count() > 1);
      assert.equal(await page.locator('#cycle [aria-pressed=true]').count(), 2);
      assert(await page.isDisabled('#room-use'));
      await page.click('#connect');
      await idle();
      await page.evaluate(() => window.port.dispatchEvent(new Event('disconnect')));
      await page.waitForSelector('#connect:not([hidden])');
      assert(await page.isDisabled('#room-save'));
      assert.deepEqual(errors, []);
      console.log(lang, 'OK');
      await page.close();
    }));
  } finally {
    await browser.close();
  }
})().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
