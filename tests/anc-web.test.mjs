import assert from 'node:assert/strict';
import { test } from 'node:test';
import { AncSession, decodeFilters, gainDb } from '../docs/controles/anc.mjs';

function packet(seq, payload) {
  const data = Buffer.from([0xaa, 0x55, seq, 0, payload.length & 255, payload.length >> 8, ...payload, 0, 0]);
  let checksum = 0;
  for (const byte of data.subarray(0, -2)) {
    checksum ^= byte * 256;
    for (let bit = 0; bit < 8; bit++) checksum = (checksum * 2 ^ (checksum >= 32768 ? 4129 : 0)) & 65535;
  }
  data.writeUInt16LE(checksum, data.length - 2);
  return data;
}

// Filters that change nothing: every section has b0 = 1 and the rest zero.
function flatFilters() {
  const file = Buffer.alloc(496);
  Buffer.from([1, 0, 2, 0, 0, 0, 0, 0, 24, 1, 3, 0, 24, 1, 0xc8, 0]).copy(file);
  for (let section = 0; section < 12; section++) file.writeDoubleLE(1, 16 + section * 40);
  return file;
}

class TestPort extends EventTarget {
  commands = [];
  writes = [];
  gains = new Map([[0x14, 0x3e00e9f9], [0x58, 0x3e00e9f9], [0x44, 0x3f004dce], [0x5a, 0x3f004dce]]);
  chip = 7;
  failOnce;
  noReply = false;
  closed = false;

  async open(options) {
    assert.equal(options.baudRate, 115200);
    this.readable = new ReadableStream({ start: reader => { this.incoming = reader; } });
    this.writable = new WritableStream({ write: bytes => this.reply(Buffer.from(bytes)) });
  }

  async close() {
    assert.equal(this.readable.locked, false);
    assert.equal(this.writable.locked, false);
    this.closed = true;
  }

  reply(bytes) {
    const sequence = bytes[2], command = bytes[6];
    this.commands.push(bytes);
    if (this.noReply) return;
    let payload = [command];
    if (command === 4) payload.push(...Buffer.from('V2.1.1'), 0);
    if (command === 0x39) payload.push(this.chip);
    if (command === 0x2a) {
      const bits = Buffer.alloc(4);
      bits.writeUInt32LE(this.gains.get(bytes.readUInt32LE(7)) ?? 0x3f800000);
      payload.push(...bits);
    }
    if (command === 0x29) {
      const id = bytes.readUInt32LE(7);
      this.writes.push(id);
      this.gains.set(id, bytes.readUInt32LE(11));
      if (id === this.failOnce) {
        this.failOnce = null;
        payload = [0xfe, 8];
      }
    }
    if (command === 0x34) {
      const size = Buffer.alloc(4);
      size.writeUInt32LE(496);
      payload.push(...size);
    }
    if (command === 0x35) payload.push(...flatFilters().subarray(bytes.readUInt32LE(7), bytes.readUInt32LE(7) + bytes.readUInt32LE(11)));
    const fixed = { 0x2e: [1], 0x30: [0xf0, 1, 0, 0], 0x3e: [1], 0x43: [10], 0x2c: Array(235).fill(0) }[command];
    if (fixed) payload.push(...fixed);
    const valid = packet(sequence, payload);
    const corrupt = Buffer.from(valid);
    corrupt[corrupt.length - 1] ^= 8;
    this.incoming.enqueue(Uint8Array.from([0x00, ...packet(sequence - 1, payload), ...corrupt, ...valid.subarray(0, 4)]));
    this.incoming.enqueue(valid.subarray(4));
  }
}

test('validates captured handshake, filters stale frames, reads and writes only changed paired gains', async () => {
  const port = new TestPort();
  const session = await AncSession.open(port, assert.fail);
  try {
    assert.deepEqual(port.commands.map(bytes => bytes.toString('hex')), ['aa550200010004e336', 'aa5503000100394c7b']);
    assert.equal(session.identity.family, 'JL710N');
    await session.setMode('trans');
    assert.equal(port.commands.at(-1)[6], 0x15);
    await session.applyGains({ anc: -17 });
    assert.deepEqual(port.writes, [0x14, 0x58]);
    assert.deepEqual([...await session.readProfile()].map(([, bits]) => gainDb(bits)), [-17, -17, -6, -6]);
    await session.applyGains({ anc: -17 });
    assert.equal(port.writes.length, 2);
    const count = port.commands.length;
    await assert.rejects(session.applyGains({ trans: 1 }), { code: 'gain' });
    assert.equal(port.commands.length, count);
  } finally {
    await session.close();
  }
  assert.equal(port.closed, true);
});

test('rejects an unverified family before allowing gain or mode commands', async () => {
  const port = new TestPort();
  port.chip = 0xa7;
  await assert.rejects(AncSession.open(port, assert.fail), { code: 'profile' });
  assert.deepEqual(port.commands.map(bytes => bytes[6]), [0x04, 0x39]);
  assert.equal(port.closed, true);
});

test('restores both gains after the second write changes a value but reports failure', async () => {
  const port = new TestPort();
  const session = await AncSession.open(port, assert.fail);
  try {
    port.failOnce = 0x58;
    await assert.rejects(session.applyGains({ anc: -17 }), { code: 'recovered' });
    assert.deepEqual(port.writes, [0x14, 0x58, 0x58, 0x14]);
    assert.deepEqual([...await session.readProfile()].map(([, bits]) => gainDb(bits)), [-18, -18, -6, -6]);
  } finally {
    await session.close();
  }
});

test('times out and closes a session when the device stops replying', async () => {
  const port = new TestPort();
  let disconnects = 0;
  const session = await AncSession.open(port, () => { disconnects++; });
  port.noReply = true;
  await assert.rejects(session.readProfile(), { code: 'timeout' });
  assert.equal(disconnects, 1);
  await session.close();
  assert.equal(port.closed, true);
  await assert.rejects(session.setMode('normal'), { code: 'disconnected' });
});

test('keeps five decimals and writes each side on its own', async () => {
  const port = new TestPort();
  const session = await AncSession.open(port, assert.fail);
  try {
    await session.applyGains({ anc: [-17.12345, -18] });
    assert.deepEqual(port.writes, [0x14]);
    assert.deepEqual([...await session.readProfile()].map(([, bits]) => gainDb(bits)), [-17.12345, -18, -6, -6]);
    for (const anc of [[-17], [-17, 4], [-17, NaN]]) {
      await assert.rejects(session.applyGains({ anc }), { code: 'gain' });
    }
  } finally {
    await session.close();
  }
});

test('reads the filter file in blocks and refuses another format', async () => {
  const port = new TestPort();
  const session = await AncSession.open(port, assert.fail);
  try {
    const curves = await session.readFilters();
    assert.deepEqual(curves.map(curve => curve.length), [501, 501]);
    assert(curves.flat().every(value => value === 0));
    const blocks = port.commands.filter(bytes => bytes[6] === 0x35).map(bytes => [bytes.readUInt32LE(7), bytes.readUInt32LE(11)]);
    assert.deepEqual(blocks, [[0, 200], [200, 200], [400, 96]]);
    const other = flatFilters();
    other[0] = 2;
    assert.throws(() => decodeFilters(other), { code: 'filters' });
  } finally {
    await session.close();
  }
});

test('full check changes nothing, uses only known commands and puts the mode back', async () => {
  const port = new TestPort();
  const session = await AncSession.open(port, assert.fail);
  try {
    const before = new Map(port.gains);
    const names = Array.from({ length: 8 }, (_, i) => `gain ${i}`);
    const report = await session.diagnose('anc', names);
    assert.deepEqual(port.gains, before);
    assert.equal(port.commands.at(-1)[6], 0x14);
    const known = [0x04, 0x13, 0x14, 0x15, 0x29, 0x2a, 0x2c, 0x2e, 0x30, 0x34, 0x35, 0x39, 0x3e, 0x3f, 0x43];
    assert(port.commands.every(bytes => known.includes(bytes[6])));
    assert.match(report, /\[ok\] gain 0: -18\.00000 dB/);
    assert.match(report, /\[≠\] ANC filters: [0-9a-f]{16}/);
    assert.doesNotMatch(report, /\[x\]/);
    const count = port.commands.length;
    assert.match(await session.diagnose(null, names), /Modes: skipped/);
    assert(!port.commands.slice(count).some(bytes => [0x13, 0x14, 0x15].includes(bytes[6])));
  } finally {
    await session.close();
  }
});
