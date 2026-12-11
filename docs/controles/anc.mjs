export const SPP_UUID = '00001101-0000-1000-8000-00805f9b34fb';
const MODES = { normal: 0x13, anc: 0x14, trans: 0x15 };
const GAINS = new Map([
  [0x14, 0x3e00e9f9], [0x1f, 0x3f800000], [0x44, 0x3f004dce], [0x57, 0x3f800000],
  [0x58, 0x3e00e9f9], [0x59, 0x3f800000], [0x5a, 0x3f004dce], [0x5b, 0x3f800000],
]);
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
  return linear > 0 ? Math.round(2000 * Math.log10(linear)) / 100 : null;
}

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

  async applyGains(values) {
    const target = new Map();
    for (const [kind, value] of Object.entries(values)) {
      if (!Object.hasOwn(PAIRS, kind) || !Number.isFinite(value) || value < -30 || value > (kind === 'anc' ? 3 : 0)) {
        throw new AncError('gain');
      }
      for (const id of PAIRS[kind]) {
        target.set(id, value === (kind === 'anc' ? -18 : -6) ? GAINS.get(id) : floatBits(10 ** (value / 20)));
      }
    }
    await this.#writeVerified(target);
  }

  restoreGains() {
    return this.#writeVerified(GAINS);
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
