export const SPP_UUID = '00001101-0000-1000-8000-00805f9b34fb';
const MODES = { normal: 0x13, anc: 0x14, trans: 0x15 };
const GAINS = new Map([
  [0x14, 0x3e00e9f9], [0x1f, 0x3f800000], [0x44, 0x3f004dce], [0x57, 0x3f800000],
  [0x58, 0x3e00e9f9], [0x59, 0x3f800000], [0x5a, 0x3f004dce], [0x5b, 0x3f800000],
]);
// Header of the only filter file known so far: 7 sections for ANC and 5 for transparency.
const FILTER_HEADER = [1, 0, 2, 0, 0, 0, 0, 0, 24, 1, 3, 0, 24, 1, 0xc8, 0];
const FILTER_SIZE = 496;
const FILTER_HASH = '3033b93cb5114f51';
const FIXED_REPLIES = [
  [0x2e, 'ANC structure', '01'], [0x30, 'Filter block size', 'f0010000'], [0x39, 'Chip', '07'],
  [0x3e, 'ANC channel', '01'], [0x43, 'Filter limit', '0a'],
];
const PAIRS = { anc: [0x14, 0x58], trans: [0x44, 0x5a] };

export class AncError extends Error {
  constructor(code, detail = '') {
    super(detail ? `${code} (${detail})` : code);
    this.code = code;
    this.detail = detail;
  }
}

function crc16(bytes) {
  let crc = 0;
  for (const byte of bytes) {
    crc ^= byte << 8;
    for (let bit = 0; bit < 8; bit++) crc = ((crc << 1) ^ (crc & 0x8000 ? 0x1021 : 0)) & 0xffff;
  }
  return crc;
}

function view(bytes) {
  return new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
}

function frame(sequence, command, params) {
  const bytes = new Uint8Array(9 + params.length);
  bytes.set([0xaa, 0x55, sequence, 0]);
  view(bytes).setUint16(4, 1 + params.length, true);
  bytes[6] = command;
  bytes.set(params, 7);
  view(bytes).setUint16(bytes.length - 2, crc16(bytes.subarray(0, -2)), true);
  return bytes;
}

function gainParams(id, bits) {
  const bytes = new Uint8Array(bits === undefined ? 4 : 8);
  view(bytes).setUint32(0, id, true);
  if (bits !== undefined) view(bytes).setUint32(4, bits, true);
  return bytes;
}

function floatBits(number) {
  const buffer = new DataView(new ArrayBuffer(4));
  buffer.setFloat32(0, number);
  return buffer.getUint32(0);
}

function asFloat(bits) {
  const buffer = new DataView(new ArrayBuffer(4));
  buffer.setUint32(0, bits);
  return buffer.getFloat32(0);
}

export function gainDb(bits) {
  const linear = asFloat(bits);
  return linear > 0 ? Math.round(2e6 * Math.log10(linear)) / 1e5 : null;
}

/** Response in dB of the ANC and transparency filters, in 501 points from 1e-6 to 0.5 of the sample rate. */
export function decodeFilters(raw) {
  if (raw.length !== FILTER_SIZE || FILTER_HEADER.some((byte, i) => raw[i] !== byte)) throw new AncError('filters');
  const data = view(raw);
  let offset = FILTER_HEADER.length;
  return [7, 5].map(count => {
    const sections = Array.from({ length: count }, () => {
      const k = Array.from({ length: 5 }, () => {
        const value = data.getFloat64(offset, true);
        offset += 8;
        return value;
      });
      if (!k.every(Number.isFinite) || Math.abs(k[4]) >= 1 || Math.abs(k[3]) >= 1 + k[4]) throw new AncError('filters');
      return k;
    });
    return Array.from({ length: 501 }, (_, sample) => {
      const w = 2 * Math.PI * 1e-6 * 500000 ** (sample / 500);
      const power = (b, c, d) => (b + c * Math.cos(w) + d * Math.cos(2 * w)) ** 2 + (c * Math.sin(w) + d * Math.sin(2 * w)) ** 2;
      const value = sections.reduce((sum, k) => sum + 10 * Math.log10(power(k[0], k[1], k[2]) / power(1, k[3], k[4])), 0);
      if (!Number.isFinite(value) || Math.abs(value) >= 200) throw new AncError('filters');
      return value;
    });
  });
}

const hex = bytes => [...bytes].map(byte => byte.toString(16).padStart(2, '0')).join('');

export class AncSession {
  static async open(port, onDisconnect) {
    await port.open({ baudRate: 115200 });
    const session = new AncSession(port, onDisconnect);
    try {
      const versionResponse = await session.#query(0x04);
      const protocol = new TextDecoder().decode(versionResponse.subarray(1, 7));
      if (versionResponse.length !== 8 || versionResponse[7] !== 0 || protocol !== 'V2.1.1') {
        throw new AncError('profile');
      }
      const chip = await session.#query(0x39);
      if (chip.length !== 2 || chip[1] !== 0x07) throw new AncError('profile');
      session.identity = Object.freeze({ protocol, chipCode: '0x07', family: 'JL710N' });
      return session;
    } catch (error) {
      await session.close();
      throw error;
    }
  }

  #port;
  #reader;
  #writer;
  #sequence = 2;
  #buffer = new Uint8Array();
  #pending;
  #closing;
  #readTask;
  #disconnect;

  constructor(port, onDisconnect) {
    this.#port = port;
    this.#reader = port.readable.getReader();
    this.#writer = port.writable.getWriter();
    this.#disconnect = onDisconnect;
    this.#readTask = this.#read();
    port.addEventListener('disconnect', this.#lost);
  }

  #lost = () => {
    if (this.#closing) return;
    this.close();
    this.#disconnect();
  };

  close() {
    if (!this.#closing) {
      this.#port.removeEventListener('disconnect', this.#lost);
      this.#pending?.finish(new AncError('disconnected'));
      this.#closing = (async () => {
        await Promise.allSettled([this.#reader.cancel(), this.#writer.abort(), this.#readTask]);
        this.#reader.releaseLock();
        this.#writer.releaseLock();
        await this.#port.close().catch(() => {});
      })();
    }
    return this.#closing;
  }

  async #read() {
    try {
      for (;;) {
        const { value, done } = await this.#reader.read();
        if (done) break;
        this.#receive(value);
      }
    } catch {
      // A closed RFCOMM stream is reported through the same path on mobile and desktop.
    }
    this.#lost();
  }

  #receive(chunk) {
    const bytes = new Uint8Array(this.#buffer.length + chunk.length);
    bytes.set(this.#buffer);
    bytes.set(chunk, this.#buffer.length);
    let offset = 0;
    while (offset + 6 <= bytes.length) {
      if (bytes[offset] !== 0xaa || bytes[offset + 1] !== 0x55) {
        offset++;
        continue;
      }
      const length = bytes[offset + 4] | bytes[offset + 5] << 8;
      if (length < 1 || length > 256) {
        offset++;
        continue;
      }
      const size = length + 8;
      if (offset + size > bytes.length) break;
      const candidate = bytes.subarray(offset, offset + size);
      if (view(candidate).getUint16(size - 2, true) !== crc16(candidate.subarray(0, -2))) {
        offset++;
        continue;
      }
      offset += size;
      const pending = this.#pending;
      if (pending?.sequence !== candidate[2]) continue;
      const payload = candidate.slice(6, -2);
      if (payload[0] === 0xfe) {
        pending.finish(new AncError('rejected', payload[1]?.toString(16).padStart(2, '0')));
      } else if (payload[0] === pending.command) {
        pending.finish(null, payload);
      }
    }
    this.#buffer = bytes.slice(offset);
  }

  #query(command, params = new Uint8Array()) {
    if (this.#closing || this.#pending) throw new AncError(this.#closing ? 'disconnected' : 'busy');
    const sequence = this.#sequence;
    this.#sequence = sequence === 255 ? 1 : sequence + 1;
    return new Promise((resolve, reject) => {
      const finish = (error, payload) => {
        if (this.#pending?.finish !== finish) return;
        clearTimeout(timer);
        this.#pending = null;
        if (error) reject(error);
        else resolve(payload);
      };
      const timer = setTimeout(() => {
        finish(new AncError('timeout'));
        this.#lost();
      }, 3500);
      this.#pending = { sequence, command, finish };
      this.#writer.write(frame(sequence, command, params)).catch(() => {
        finish(new AncError('disconnected'));
        this.#lost();
      });
    });
  }

  async setMode(mode) {
    const command = Object.hasOwn(MODES, mode) && MODES[mode];
    if (!this.identity || !command) throw new AncError('profile');
    if ((await this.#query(command)).length !== 1) throw new AncError('reply');
  }

  async #readGain(id) {
    const reply = await this.#query(0x2a, gainParams(id));
    if (reply.length !== 5) throw new AncError('reply');
    const bits = view(reply).getUint32(1, true);
    if (!Number.isFinite(asFloat(bits))) throw new AncError('reply');
    return bits;
  }

  async readGains(ids = GAINS.keys()) {
    if (!this.identity) throw new AncError('profile');
    const result = new Map();
    for (const id of ids) {
      if (!GAINS.has(id)) throw new AncError('gain');
      result.set(id, await this.#readGain(id));
    }
    return result;
  }

  readProfile() {
    return this.readGains([...PAIRS.anc, ...PAIRS.trans]);
  }

  /** Each value is one gain for both sides or a [left, right] pair, in dB. */
  async applyGains(values) {
    const target = new Map();
    for (const [kind, gain] of Object.entries(values)) {
      const sides = Array.isArray(gain) ? gain : [gain, gain];
      const max = kind === 'anc' ? 3 : 0;
      if (!Object.hasOwn(PAIRS, kind) || sides.length !== 2 ||
        !sides.every(value => Number.isFinite(value) && value >= -30 && value <= max)) {
        throw new AncError('gain');
      }
      for (const [side, id] of PAIRS[kind].entries()) {
        const value = sides[side];
        target.set(id, value === (kind === 'anc' ? -18 : -6) ? GAINS.get(id) : floatBits(10 ** (value / 20)));
      }
    }
    await this.#writeVerified(target);
  }

  restoreGains() {
    return this.#writeVerified(GAINS);
  }

  /** Reads the filter file. Nothing is written to the earbuds. */
  async readFilterFile() {
    if (!this.identity) throw new AncError('profile');
    const words = (...values) => {
      const bytes = new Uint8Array(4 * values.length);
      values.forEach((value, i) => view(bytes).setUint32(4 * i, value, true));
      return bytes;
    };
    await this.#query(0x3f, new TextEncoder().encode('123456'));
    const size = await this.#query(0x34, words(0));
    if (size.length !== 5 || view(size).getUint32(1, true) !== FILTER_SIZE) throw new AncError('filters');
    const raw = new Uint8Array(FILTER_SIZE);
    for (let offset = 0; offset < FILTER_SIZE; offset += 200) {
      const count = Math.min(200, FILTER_SIZE - offset);
      const part = await this.#query(0x35, words(offset, count));
      if (part.length !== count + 1) throw new AncError('filters');
      raw.set(part.subarray(1), offset);
    }
    return raw;
  }

  async readFilters() {
    return decodeFilters(await this.readFilterFile());
  }

  /** Same checks as the native apps. [mode] is put back at the end. Without it, the mode test is skipped. */
  async diagnose(mode, gainNames) {
    const lines = [`[ok] ANC protocol: ${this.identity.protocol}`];
    const check = async (name, action) => {
      try {
        const [ok, note] = await action();
        lines.push(`${ok === null ? '[i]' : ok ? '[ok]' : '[≠]'} ${name}: ${note}`);
      } catch (error) {
        if (this.#closing) throw error;
        lines.push(`[x] ${name}: ${error.code ?? 'reply'} ${error.detail ?? ''}`.trimEnd());
      }
    };
    await check('Reply time', async () => {
      const start = performance.now();
      for (let i = 0; i < 5; i++) await this.#query(0x04);
      return [null, `${Math.round((performance.now() - start) / 5)} ms`];
    });
    for (const [command, name, expected] of FIXED_REPLIES) {
      await check(name, async () => {
        const reply = hex((await this.#query(command)).subarray(1));
        return [reply === expected, `0x${command.toString(16).toUpperCase()} = ${reply.toUpperCase()}`];
      });
    }
    await check('All gains block', async () => {
      const size = (await this.#query(0x2c)).length - 1;
      return [size === 235 || size === 236, `${size} bytes`];
    });
    for (const [i, id] of [...GAINS.keys()].entries()) {
      await check(gainNames[i], async () => [true, `${gainDb(await this.#readGain(id))?.toFixed(5) ?? '-'} dB`]);
    }
    await check('Gain write', async () => {
      await this.#writeGain(0x14, await this.#readGain(0x14));
      return [true, 'same value confirmed'];
    });
    await check('ANC filters', async () => {
      const raw = await this.readFilterFile();
      const hash = hex(new Uint8Array(await crypto.subtle.digest('SHA-256', raw))).slice(0, 16);
      decodeFilters(raw);
      return [hash === FILTER_HASH, hash];
    });
    if (mode) await check('Modes', async () => {
      try {
        for (const item of Object.keys(MODES)) await this.setMode(item);
      } finally {
        await this.setMode(mode);
      }
      return [true, '3 confirmed'];
    });
    else lines.push('[i] Modes: skipped, choose a mode on the page first');
    return lines.join('\n');
  }

  async #writeGain(id, bits) {
    await this.#query(0x29, gainParams(id, bits));
    await new Promise(resolve => setTimeout(resolve, 120));
    if (await this.#readGain(id) !== bits) throw new AncError('verify');
  }

  async #writeVerified(target) {
    const before = await this.readGains(target.keys());
    const changed = [];
    try {
      for (const [id, bits] of target) {
        if (before.get(id) === bits) continue;
        changed.push(id);
        await this.#writeGain(id, bits);
      }
    } catch (error) {
      let recovered = true;
      for (const id of changed.reverse()) {
        try {
          await this.#writeGain(id, before.get(id));
        } catch {
          recovered = false;
        }
      }
      throw new AncError(recovered ? 'recovered' : 'partial', error.code ?? 'reply');
    }
  }
}
