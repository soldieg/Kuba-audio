import { AncSession, gainDb, SPP_UUID } from './anc.mjs';

const language = new URLSearchParams(location.search).get('lang') || navigator.language;
const modes = KubaUI.mountControls();
const labels = KubaUI.localize(language);
const english = document.documentElement.lang === 'en';
const el = id => document.getElementById(id);
if (english) {
  document.documentElement.lang = 'en';
  document.title = 'Kuba Mali 2 | Audio controls';
  el('back').href = '../en.html';
  el('language').href = '?lang=pt-BR';
  el('language').lang = 'pt-BR';
  el('language').textContent = 'Português';
}

const fields = { anc: el('anc'), trans: el('trans') };
const risk = el('risk');
const riskKey = 'kuba-web-risk-accepted';
const supported = typeof navigator.serial?.requestPort === 'function';
let accepted = false;
try { accepted = localStorage.getItem(riskKey) === '1'; } catch { /* Use the in-memory value. */ }
let session;
let busy = false;
let lastMode;
let phase = 'closed';
const confirmed = { anc: '', trans: '' };
// Gains on the earbuds as [left, right] in dB, or null when unknown or outside the range.
const sides = { anc: null, trans: null };
const limit = { anc: 3, trans: 0 };
const modeKeys = ['normal', 'trans', 'anc'];
const plain = value => value.toFixed(5).replace(/(\.\d\d\d*?)0+$/, '$1');
const shown = value => value.toLocaleString(document.documentElement.lang, { minimumFractionDigits: 2, maximumFractionDigits: 5 });
const shownPair = pair => (pair[0] === pair[1] ? shown(pair[0]) : pair.map(shown).join(' | ')) + ' dB';

const storeKey = 'kuba-web-v1';
const inRange = (kind, value) => Number.isFinite(value) && value >= -30 && value <= limit[kind];
const pairOk = (kind, pair) => Array.isArray(pair) && pair.length === 2 && pair.every(value => inRange(kind, value));
const gainsOk = item => Boolean(item) && pairOk('anc', item.anc) && pairOk('trans', item.trans);
let store = { cycle: modeKeys.slice(), rooms: [null, null, null, null], history: [] };
try {
  const saved = JSON.parse(localStorage.getItem(storeKey));
  if (saved && Array.isArray(saved.cycle) && saved.cycle.length >= 2 && new Set(saved.cycle).size === saved.cycle.length &&
    saved.cycle.every(mode => modeKeys.includes(mode)) && saved.rooms?.length === 4 &&
    saved.rooms.every(room => room === null || (gainsOk(room) && (room.mode === null || modeKeys.includes(room.mode)))) &&
    Array.isArray(saved.history) && saved.history.length <= 12 && saved.history.every(gainsOk)) store = saved;
} catch { /* Damaged or blocked storage starts empty. */ }
function save() {
  try {
    localStorage.setItem(storeKey, JSON.stringify(store));
    return true;
  } catch {
    feedback(labels.storageError);
    return false;
  }
}
let room = 0;
let report = '';
// Gain search: [before] is what Cancel puts back, [found] is the gain in use.
let sweeping = false;
let sweepEnd = null;
let before = null;
let found = null;
const feedback = (text, detail) => { el('feedback').textContent = detail ? `${text} (${detail})` : text; };

function button(parent, text, action) {
  const item = document.createElement('button');
  item.type = 'button';
  item.className = 'button';
  item.textContent = text;
  item.addEventListener('click', action);
  parent.append(item);
  return item;
}

const cycleButtons = modeKeys.map(mode => button(el('cycle'), '', () => {
  if (!store.cycle.includes(mode)) store.cycle.push(mode);
  else if (store.cycle.length === 2) return feedback(labels.cycleMin);
  else store.cycle = store.cycle.filter(item => item !== mode);
  save();
  render();
}));
const nextMode = () => store.cycle[(store.cycle.indexOf(lastMode) + 1) % store.cycle.length];
const roomButtons = labels.profileNames.map((name, index) => button(el('rooms'), name, () => {
  room = index;
  render();
}));
const sideFields = {};
for (const kind of ['anc', 'trans']) {
  const line = document.createElement('div');
  line.className = 'small-fields';
  const name = document.createElement('span');
  name.className = 'kind';
  name.textContent = labels[kind];
  line.append(name);
  sideFields[kind] = ['left', 'right'].map(side => {
    const box = document.createElement('label');
    const input = document.createElement('input');
    Object.assign(input, { type: 'number', min: -30, max: limit[kind], step: 'any', id: `${kind}-${side}` });
    input.setAttribute('aria-label', `${labels[kind]}, ${labels[side]}`);
    box.append(labels[side], input);
    line.append(box);
    return input;
  });
  button(line, labels.applySides, () => {
    const pair = sideFields[kind].map(input => input.valueAsNumber);
    if (!pairOk(kind, pair)) return feedback(labels.gain);
    change({ [kind]: pair }, labels.gainOk);
  }).id = `${kind}-sides`;
  el('sides').append(line);
}

function renderSaved() {
  cycleButtons.forEach((item, index) => {
    const at = store.cycle.indexOf(modeKeys[index]);
    item.textContent = (at < 0 ? '' : `${at + 1}. `) + labels[modeKeys[index]];
    item.setAttribute('aria-pressed', String(at >= 0));
  });
  el('cycle-go').textContent = `${labels.cycleGo} ${labels[nextMode()]}`;
  roomButtons.forEach((item, index) => item.setAttribute('aria-pressed', String(index === room)));
  const saved = store.rooms[room];
  el('room-info').textContent = saved
    ? [saved.mode && labels[saved.mode], `${labels.gainAnc}: ${shownPair(saved.anc)}`, `${labels.gainTrans}: ${shownPair(saved.trans)}`]
      .filter(Boolean).join('. ')
    : labels.emptyProfile;
  el('room-save').disabled = !gainsOk(sides);
  el('room-use').disabled = !saved;
  el('history-hint').hidden = store.history.length > 0;
  el('history').replaceChildren();
  for (const item of store.history) {
    button(el('history'), `ANC ${shownPair(item.anc)}, ${labels.trans} ${shownPair(item.trans)}`,
      () => change({ anc: item.anc, trans: item.trans }, labels.gainOk));
  }
}

function renderFinder() {
  const idle = Boolean(session) && !busy;
  for (const id of ['finder-from', 'finder-to', 'finder-step']) el(id).disabled = sweeping;
  el('finder-go').textContent = sweeping ? labels.finderStop : labels.finderStart;
  el('finder-go').disabled = !sweeping && (!idle || !sides.anc);
  el('finder-keep').disabled = sweeping || !idle || found === null;
  el('finder-cancel').disabled = !sweeping && (!idle || found === null);
  el('finder-value').textContent = found === null ? '' : `${shown(found)} dB`;
  el('curves-read').disabled = sweeping || !idle;
}

function render() {
  KubaUI.showProduct(el('product'), '../assets/', session ? 'connected' : phase, labels);
  el('connect').disabled = busy || !supported;
  el('connect').hidden = Boolean(session);
  el('disconnect').hidden = !session;
  el('disconnect').disabled = busy || sweeping;
  el('live-controls').disabled = !session || busy || sweeping;
  el('apply').disabled = !Object.entries(fields).some(([kind, field]) => field.value !== '' && field.value !== confirmed[kind]);
  el('connection-status').textContent = session ? labels.online : busy ? labels.connecting : labels.offline;
  el('connection-status').toggleAttribute('data-connected', Boolean(session));
  KubaUI.selectMode(modes, lastMode);
  renderSaved();
  renderFinder();
}

function clearConnection() {
  phase = 'closed';
  session = null;
  lastMode = null;
  sweepEnd?.(false);
  before = found = null;
  el('details').hidden = el('issue').hidden = el('curves').hidden = true;
  el('requirements').hidden = false;
  forgetGains();
  render();
}

function forgetGains() {
  for (const [kind, field] of Object.entries(fields)) {
    field.value = confirmed[kind] = '';
    sides[kind] = null;
    for (const input of sideFields[kind]) input.value = '';
  }
}

function refreshGains(gains) {
  for (const [kind, left, right] of [['anc', 0x14, 0x58], ['trans', 0x44, 0x5a]]) {
    const pair = [gainDb(gains.get(left)), gainDb(gains.get(right))];
    sides[kind] = pairOk(kind, pair) ? pair : null;
    fields[kind].value = confirmed[kind] = sides[kind] && pair[0] === pair[1] ? plain(pair[0]) : '';
    sideFields[kind].forEach((input, side) => { input.value = sides[kind] ? plain(pair[side]) : ''; });
  }
}

async function connect() {
  if (busy || session || !supported) return;
  busy = true;
  phase = 'pairing';
  render();
  feedback(labels.selected);
  try {
    const port = await navigator.serial.requestPort({ filters: [{ bluetoothServiceClassId: SPP_UUID }] });
    const service = port.getInfo().bluetoothServiceClassId;
    if (service !== 0x1101 && String(service).toLowerCase() !== SPP_UUID) {
      throw new Error('Unexpected service class');
    }
    phase = 'open';
    render();
    let current;
    current = await AncSession.open(port, () => {
      if (!current || session !== current) return;
      clearConnection();
      feedback(labels.disconnected);
    });
    try {
      phase = 'reading';
      render();
      refreshGains(await current.readProfile());
    } catch (error) {
      await current.close();
      clearConnection();
      throw error;
    }
    session = current;
    el('requirements').hidden = true;

    feedback(labels.confirmed);
  } catch (error) {
    feedback(error.name === 'NotFoundError' ? labels.cancelled : labels[error.code] ?? labels.connectionError, error.detail);
  } finally {
    phase = 'closed';
    busy = false;
    render();
  }
}

async function run(operation, done) {
  if (!session || busy) return false;
  busy = true;
  render();
  try {
    await operation(session);
    feedback(done);
    return true;
  } catch (error) {
    feedback(labels[error.code] ?? labels.reply, error.code === 'rejected' ? error.detail : undefined);
    if (error.code === 'partial' && session) forgetGains();
    return false;
  } finally {
    busy = false;
    render();
  }
}

/** Applies gains and, for a profile, its mode. The gains in use before go to the history. */
async function change(values, done, mode = null) {
  const old = inUse();
  const ok = await run(async current => {
    await current.applyGains(values);
    refreshGains(await current.readProfile());
    if (mode) {
      await current.setMode(mode);
      lastMode = mode;
    }
  }, done);
  if (!ok) return;
  before = found = null;
  keep(old);
  render();
}

const inUse = () => gainsOk(sides) ? { anc: sides.anc, trans: sides.trans } : null;

/** Puts the gains used before a change in the history. */
function keep(old) {
  const same = (a, b) => JSON.stringify([a.anc, a.trans]) === JSON.stringify([b.anc, b.trans]);
  if (old && !same(old, sides)) {
    store.history = [old, ...store.history.filter(item => !same(item, old))].slice(0, 12);
    save();
  }
}

const temporary = value => run(async current => {
  await current.applyGains({ anc: value });
  refreshGains(await current.readProfile());
}, labels.gainOk);

/** Moves the ANC gain while the user listens. Stop keeps the last gain in use and Cancel puts the first one back. */
async function sweep(from, to, step) {
  sweeping = true;
  before ??= sides.anc;
  let cancelled = false;
  let stopped = false;
  let wake = () => {};
  sweepEnd = cancel => {
    stopped = true;
    cancelled ||= cancel;
    wake();
  };
  const way = to > from ? 1 : -1;
  for (let i = 0; !stopped; i++) {
    const value = Number((from + way * step * i).toFixed(5));
    if ((to - value) * way < 0) break;
    if (!await temporary(value)) break;
    found = value;
    render();
    if (stopped) break;
    await new Promise(resolve => {
      wake = resolve;
      setTimeout(resolve, 1800);
    });
  }
  sweeping = false;
  sweepEnd = null;
  if (cancelled) await giveBack();
  render();
}

async function giveBack() {
  if (before && session && !await temporary(before)) return;
  before = found = null;
  render();
}

function drawCurves(curves) {
  const [width, height, left, foot] = [600, 260, 44, 24];
  const all = curves.flat();
  const low = Math.floor(Math.min(...all, -6) / 6) * 6;
  const high = Math.ceil(Math.max(...all, 6) / 6) * 6;
  const x = index => left + index / 500 * (width - left - 8);
  const y = value => 10 + (high - value) / (high - low) * (height - foot - 10);
  const grid = Array.from({ length: 5 }, (_, i) => low + (high - low) * i / 4).map(value =>
    `<line x1="${left}" x2="${width - 8}" y1="${y(value)}" y2="${y(value)}"/><text x="${left - 6}" y="${y(value) + 4}" text-anchor="end">${value.toFixed(0)}</text>`);
  const ticks = [1e-5, 1e-4, 1e-3, 1e-2, 1e-1].map(value =>
    `<text x="${x(500 * Math.log(value / 1e-6) / Math.log(500000))}" y="${height - 6}" text-anchor="middle">${value}</text>`);
  const tones = ['var(--gold)', '#a7cf96'];
  const paths = curves.map((curve, i) =>
    `<path stroke="${tones[i]}" d="M${curve.map((value, index) => `${x(index).toFixed(1)} ${y(value).toFixed(1)}`).join('L')}"/>`);
  el('curves').innerHTML = `<svg viewBox="0 0 ${width} ${height}" role="img">${grid.join('')}${ticks.join('')}${paths.join('')}</svg>` +
    `<div class="key"><span style="--tone:${tones[0]}"></span><span style="--tone:${tones[1]}"></span></div><p class="hint"></p>`;
  el('curves').querySelector('svg').setAttribute('aria-label', labels.curves);
  el('curves').querySelectorAll('.key span').forEach((item, i) => { item.textContent = [labels.anc, labels.trans][i]; });
  el('curves').querySelector('.hint').textContent = labels.curvesAxis;
  el('curves').hidden = false;
}

function showDetails(text) {
  el('issue').hidden = true;
  el('details').textContent = text;
  el('details').hidden = false;
}

function describe(identity) {
  return `${labels.protocol}: ${identity.protocol}\n${labels.family}: ${identity.family}\n${labels.chipCode}: ${identity.chipCode}`;
}

el('connect').addEventListener('click', () => {
  if (accepted) connect();
  else risk.showModal();
});
el('accept').addEventListener('click', event => {
  event.preventDefault();
  accepted = true;
  try { localStorage.setItem(riskKey, '1'); } catch { /* Use the in-memory value. */ }
  risk.close();
  connect();
});
el('disconnect').addEventListener('click', () => run(async current => {
  await current.close();
  clearConnection();
}, labels.disconnected));
const useMode = mode => run(async current => {
  await current.setMode(mode);
  lastMode = mode;
}, labels.modeOk);
for (const item of modes) item.addEventListener('click', () => useMode(item.dataset.mode));
el('cycle-go').addEventListener('click', () => useMode(nextMode()));
el('room-save').addEventListener('click', () => {
  if (!gainsOk(sides)) return;
  store.rooms[room] = { mode: lastMode ?? null, anc: sides.anc, trans: sides.trans };
  if (save()) feedback(labels.profileSaved);
  render();
});
el('room-use').addEventListener('click', () => {
  const saved = store.rooms[room];
  if (saved) change({ anc: saved.anc, trans: saved.trans }, labels.appliedProfile, saved.mode);
});
el('finder-go').addEventListener('click', () => {
  if (sweeping) return sweepEnd(false);
  const [from, to, step] = ['finder-from', 'finder-to', 'finder-step'].map(id => el(id).valueAsNumber);
  if (!inRange('anc', from) || !inRange('anc', to) || from === to || !(step >= 0.00001)) return feedback(labels.gain);
  sweep(from, to, step);
});
el('finder-keep').addEventListener('click', () => {
  keep(before && sides.trans && { anc: before, trans: sides.trans });
  before = found = null;
  feedback(labels.gainOk);
  render();
});
el('finder-cancel').addEventListener('click', () => {
  if (sweeping) sweepEnd(true);
  else giveBack();
});
document.addEventListener('visibilitychange', () => {
  if (document.hidden) sweepEnd?.(false);
});
el('curves-read').addEventListener('click', () => run(async current => drawCurves(await current.readFilters()), labels.curvesOk));
el('full-check').addEventListener('click', () => run(async current => {
  report = await current.diagnose(lastMode, labels.gainNames);
  showDetails(report);
  el('issue').hidden = false;
}, labels.fullCheckOk));
el('issue').addEventListener('click', () => {
  // The user reviews the text on GitHub and decides whether to send it.
  const body = `${labels.issueBody}\n\n\n\`\`\`\n${report}\n\`\`\`\n`;
  const address = new URL('https://github.com/soldieg/Kuba-audio/issues/new');
  address.search = new URLSearchParams({ title: `Kuba Mali 2: ${labels.fullCheck}`, body });
  window.open(address, '_blank', 'noopener');
});

for (const field of Object.values(fields)) field.addEventListener('input', render);
for (const button of document.querySelectorAll('[data-step]')) button.addEventListener('click', () => {
  const field = fields[button.dataset.target];
  if (!Number.isFinite(field.valueAsNumber)) {
    feedback(labels.gain);
    return;
  }
  field.value = plain(KubaUI.stepGain(button.dataset.target, field.valueAsNumber, Number(button.dataset.step)));
  render();
});
el('gain-form').addEventListener('submit', event => {
  event.preventDefault();
  const values = {};
  for (const [kind, field] of Object.entries(fields)) {
    if (field.value !== '' && field.value !== confirmed[kind]) values[kind] = field.valueAsNumber;
  }
  if (!Object.keys(values).length) return;
  change(values, labels.gainOk);
});
el('restore').addEventListener('click', () => {
  if (window.confirm(labels.restoreAsk)) run(async current => {
    const old = inUse();
    await current.restoreGains();
    refreshGains(await current.readProfile());
    before = found = null;
    keep(old);
  }, labels.restoreOk);
});
el('info').addEventListener('click', () => {
  if (session && !busy) showDetails(describe(session.identity));
});
el('read').addEventListener('click', () => run(async current => {
  const gains = await current.readGains();
  refreshGains(gains);
  const lines = [...gains.values()].map((bits, index) => `${labels.gainNames[index]}: ${gainDb(bits) ?? '—'} dB`);
  showDetails(lines.join('\n'));
}, labels.readOk));
el('export').addEventListener('click', () => {
  if (window.confirm(labels.exportAsk)) run(async current => {
    const gains = Object.fromEntries([...await current.readGains()].map(([id, bits]) => [`0x${id.toString(16)}`, { bits, dB: gainDb(bits) }]));
    const report = { product: 'Kuba Mali 2', timestamp: new Date().toISOString(), identity: current.identity, lastConfirmedMode: lastMode ?? null, gains };
    const url = URL.createObjectURL(new Blob([JSON.stringify(report, null, 2)], { type: 'application/json' }));
    const link = document.createElement('a');
    link.href = url;
    link.download = 'kuba-mali2-diagnostic.json';
    link.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }, labels.exportOk);
});
if (!supported) feedback(labels.unsupported);
render();
