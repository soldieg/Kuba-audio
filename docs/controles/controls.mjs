import { AncSession, gainDb, SPP_UUID } from './anc.mjs';

const english = new URLSearchParams(location.search).get('lang') === 'en';
const labels = english ? {
  home: 'Home', offline: 'Disconnected', online: 'Kuba Mali 2 connected', connecting: 'Connecting…',
  connect: 'Connect', disconnect: 'Disconnect', modes: 'Listening modes', normal: 'Normal',
  anc: 'Noise cancellation', trans: 'Transparency', gains: 'Listening mode gains',
  gainAnc: 'ANC gain', gainTrans: 'Transparency gain', apply: 'Apply gain', restore: 'Restore gains',
  diagnostic: 'Earbuds and diagnostics', read: 'Read ANC gains', info: 'Device info', export: 'Export diagnostics',
  ancDown: 'Decrease ANC gain', ancUp: 'Increase ANC gain',
  transDown: 'Decrease transparency gain', transUp: 'Increase transparency gain',
  pair: 'Pair the Mali 2 in your system Bluetooth settings. Close any control apps before connecting here.',
  limits: 'Use the native app for battery, system media and volume, and automatic settings restoration.',
  riskTitle: 'Use at your own risk',
  riskText: 'The commands used here worked on the test unit with the native apps. Issues occurred during experiments with functions still under investigation. Other units need testing. Changes may affect how the earbuds work.',
  cancel: 'Cancel', accept: 'I understand, connect',
  unsupported: 'Bluetooth serial access is unavailable in this browser. Use a current version of Chrome on desktop or Android.',
  selected: 'Choose the paired Kuba Mali 2 in the browser dialog.',
  cancelled: 'Device selection cancelled.',
  confirmed: 'Device profile confirmed. ANC controls are ready.',
  modeOk: 'The earbuds confirmed the mode.', gainOk: 'Gain applied and verified on both earbuds.',
  readOk: 'Gains read from the earbuds.', restoreAsk: 'Restore the original ANC gains?',
  restoreOk: 'Original gains restored and verified.', exportAsk: 'Read the device and export a local diagnostic report?',
  exportOk: 'Diagnostic report generated.', disconnected: 'Bluetooth connection closed.',
  profile: 'The device did not identify itself as a compatible ANC profile.',
  timeout: 'The earbuds did not reply. Check Bluetooth and reconnect.',
  rejected: 'The earbuds rejected the command.', reply: 'The device returned an unexpected reply.',
  gain: 'Enter an ANC gain between −30 and +3 dB or a transparency gain between −30 and 0 dB.',
  recovered: 'The change failed. The previous gains were restored and verified.',
  partial: 'The change failed and some gains could not be verified. Reconnect and read the current gains.',
  connectionError: 'Could not open the Bluetooth serial port. Check pairing and close other control apps.',
  protocol: 'ANC protocol', family: 'Chip family', chipCode: 'Chip code',
  gainNames: ['Left FF', 'Left FB', 'Left transparency', 'Left compensation', 'Right FF', 'Right FB', 'Right transparency', 'Right compensation'],
} : {
  offline: 'Desconectado', online: 'Kuba Mali 2 conectado', connecting: 'Conectando…',
  unsupported: 'O acesso serial Bluetooth não está disponível neste navegador. Use uma versão atual do Chrome no computador ou no Android.',
  selected: 'Selecione o Kuba Mali 2 emparelhado na janela do navegador.',
  cancelled: 'Seleção de dispositivo cancelada.',
  confirmed: 'Perfil do dispositivo confirmado. Controles ANC disponíveis.',
  modeOk: 'Modo confirmado pelo fone.', gainOk: 'Ganho aplicado e conferido nos dois fones.',
  readOk: 'Ganhos lidos do fone.', restoreAsk: 'Restaurar os ganhos originais de ANC?',
  restoreOk: 'Ganhos originais restaurados e conferidos.', exportAsk: 'Consultar o fone e exportar um diagnóstico local?',
  exportOk: 'Diagnóstico gerado.', disconnected: 'Conexão Bluetooth encerrada.',
  profile: 'O dispositivo não apresentou um perfil ANC compatível.',
  timeout: 'O fone não respondeu. Verifique o Bluetooth e reconecte.',
  rejected: 'O fone recusou o comando.', reply: 'O dispositivo devolveu uma resposta inesperada.',
  gain: 'Informe um ganho ANC entre −30 e +3 dB ou de transparência entre −30 e 0 dB.',
  recovered: 'A alteração falhou. Os ganhos anteriores foram restaurados e conferidos.',
  partial: 'A alteração falhou e alguns ganhos ficaram sem confirmação. Reconecte e leia os ganhos atuais.',
  connectionError: 'Não foi possível abrir a porta Bluetooth. Confira o emparelhamento e feche outros apps de controle.',
  protocol: 'Protocolo ANC', family: 'Família do chip', chipCode: 'Código do chip',
  gainNames: ['FF esquerdo', 'FB esquerdo', 'Transparência esquerda', 'Compensação esquerda', 'FF direito', 'FB direito', 'Transparência direita', 'Compensação direita'],
};

const el = id => document.getElementById(id);
if (english) {
  document.documentElement.lang = 'en';
  document.title = 'Kuba Mali 2 | Audio controls';
  el('back').href = '../en.html';
  el('language').href = './';
  el('language').lang = 'pt-BR';
  el('language').textContent = 'Português';
  for (const element of document.querySelectorAll('[data-text]')) element.textContent = labels[element.dataset.text];
  for (const element of document.querySelectorAll('[data-label]')) element.setAttribute('aria-label', labels[element.dataset.label]);
}

const fields = { anc: el('anc'), trans: el('trans') };
const modes = [...document.querySelectorAll('[data-mode]')];
const risk = el('risk');
const riskKey = 'kuba-web-risk-accepted';
const supported = typeof navigator.serial?.requestPort === 'function';
let accepted = false;
try { accepted = localStorage.getItem(riskKey) === '1'; } catch { /* Use the in-memory value. */ }
let session;
let busy = false;
let lastMode;
let animation = 0;
const confirmed = { anc: '', trans: '' };
const feedback = (text, detail) => { el('feedback').textContent = detail ? `${text} (${detail})` : text; };

function render() {
  el('connect').disabled = busy || !supported;
  el('connect').hidden = Boolean(session);
  el('disconnect').hidden = !session;
  el('disconnect').disabled = busy;
  el('live-controls').disabled = !session || busy;
  el('apply').disabled = !Object.entries(fields).some(([kind, field]) => field.value !== '' && field.value !== confirmed[kind]);
  el('connection-status').textContent = session ? labels.online : busy ? labels.connecting : labels.offline;
  el('connection-status').toggleAttribute('data-connected', Boolean(session));
  for (const button of modes) button.setAttribute('aria-pressed', String(button.dataset.mode === lastMode));
}

function animate(connected) {
  const image = el('product');
  const playback = ++animation;
  image.onerror = () => {
    if (playback !== animation) return;
    image.onerror = null;
    image.src = connected ? '../assets/mali2-connected.png' : '../assets/mali2-closed.png';
  };
  image.src = `../assets/mali2-${connected ? 'connection' : 'disconnection'}.gif?play=${playback}`;
}

function clearConnection() {
  if (session) animate(false);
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
  render();
  feedback(labels.selected);
  try {
    const port = await navigator.serial.requestPort({ filters: [{ bluetoothServiceClassId: SPP_UUID }] });
    const service = port.getInfo().bluetoothServiceClassId;
    if (service !== 0x1101 && String(service).toLowerCase() !== SPP_UUID) {
      throw new Error('Unexpected service class');
    }
    let current;
    current = await AncSession.open(port, () => {
      if (!current || session !== current) return;
      clearConnection();
      feedback(labels.disconnected);
    });
    try {
      refreshGains(await current.readProfile());
    } catch (error) {
      await current.close();
      clearConnection();
      throw error;
    }
    session = current;
    el('requirements').hidden = true;
    animate(true);
    feedback(labels.confirmed);
  } catch (error) {
    feedback(error.name === 'NotFoundError' ? labels.cancelled : labels[error.code] ?? labels.connectionError, error.detail);
  } finally {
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
  field.value = Math.max(-30, Math.min(Number(field.max), field.valueAsNumber + Number(button.dataset.step))).toFixed(2);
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
