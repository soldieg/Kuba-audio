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
const feedback = (text, detail) => { el('feedback').textContent = detail ? `${text} (${detail})` : text; };

function render() {
  KubaUI.showProduct(el('product'), '../assets/', session ? 'connected' : phase, labels);
  el('connect').disabled = busy || !supported;
  el('connect').hidden = Boolean(session);
  el('disconnect').hidden = !session;
  el('disconnect').disabled = busy;
  el('live-controls').disabled = !session || busy;
  el('apply').disabled = !Object.entries(fields).some(([kind, field]) => field.value !== '' && field.value !== confirmed[kind]);
  el('connection-status').textContent = session ? labels.online : busy ? labels.connecting : labels.offline;
  el('connection-status').toggleAttribute('data-connected', Boolean(session));
  KubaUI.selectMode(modes, lastMode);
}

function clearConnection() {
  phase = 'closed';
  session = null;
  lastMode = null;
  el('details').hidden = true;
  el('requirements').hidden = false;
  for (const [kind, field] of Object.entries(fields)) field.value = confirmed[kind] = '';
  render();
}

function refreshGains(gains) {
  for (const [kind, left, right] of [['anc', 0x14, 0x58], ['trans', 0x44, 0x5a]]) {
    const db = gains.get(left) === gains.get(right) ? gainDb(gains.get(left)) : null;
    const field = fields[kind];
    field.value = confirmed[kind] = db === null || db < -30 || db > Number(field.max) ? '' : db.toFixed(2);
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
  if (!session || busy) return;
  busy = true;
  render();
  try {
    await operation(session);
    feedback(done);
  } catch (error) {
    feedback(labels[error.code] ?? labels.reply, error.code === 'rejected' ? error.detail : undefined);
    if (error.code === 'partial' && session) {
      for (const [kind, field] of Object.entries(fields)) field.value = confirmed[kind] = '';
    }
  } finally {
    busy = false;
    render();
  }
}

function showDetails(text) {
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
for (const button of modes) button.addEventListener('click', () => run(async current => {
  await current.setMode(button.dataset.mode);
  lastMode = button.dataset.mode;
}, labels.modeOk));

for (const field of Object.values(fields)) field.addEventListener('input', render);
for (const button of document.querySelectorAll('[data-step]')) button.addEventListener('click', () => {
  const field = fields[button.dataset.target];
  if (!Number.isFinite(field.valueAsNumber)) {
    feedback(labels.gain);
    return;
  }
  field.value = KubaUI.stepGain(button.dataset.target, field.valueAsNumber, Number(button.dataset.step)).toFixed(2);
  render();
});
el('gain-form').addEventListener('submit', event => {
  event.preventDefault();
  const values = {};
  for (const [kind, field] of Object.entries(fields)) {
    if (field.value !== '' && field.value !== confirmed[kind]) values[kind] = field.valueAsNumber;
  }
  if (!Object.keys(values).length) return;
  run(async current => {
    await current.applyGains(values);
    refreshGains(await current.readProfile());
  }, labels.gainOk);
});
el('restore').addEventListener('click', () => {
  if (window.confirm(labels.restoreAsk)) run(async current => {
    await current.restoreGains();
    refreshGains(await current.readProfile());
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
