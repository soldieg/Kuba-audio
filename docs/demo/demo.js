'use strict';

const defaults = { anc: -18, trans: -6 };
const storageKey = 'kuba-audio-demo';
let saved = null;
try {
  saved = JSON.parse(localStorage.getItem(storageKey));
} catch {
  // The demo still works in browsers that disable local storage.
}
let connected = false;
let mode = 'normal';
let gains = { ...defaults };
let playing = false;
let volume = 45;
let remembering = Boolean(saved);

function saveSettings() {
  try {
    if (remembering) localStorage.setItem(storageKey, JSON.stringify({ mode, gains }));
    else localStorage.removeItem(storageKey);
  } catch {
    // Keep the settings available for the current tab.
  }
  saved = remembering ? { mode, gains: { ...gains } } : null;
}

function updateDemo(message, clearDraft = false) {
  window.kubaUpdate({ connected, mode, gains, battery: connected ? 78 : null, message, clearDraft });
  window.kubaMedia({ playing, volume, fixed: false });
}

function downloadDemoReport() {
  if (!window.confirm('Gerar um diagnóstico simulado do dispositivo?')) return;
  const report = JSON.stringify({ simulated: true, device: 'Kuba Mali 2', mode, gains, battery: 78 }, null, 2);
  const url = URL.createObjectURL(new Blob([report], { type: 'application/json' }));
  const link = document.createElement('a');
  link.href = url;
  link.download = 'kuba-mali2-diagnostico-demo.json';
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

window.KubaNative = {
  send(payload) {
    const { action, value } = JSON.parse(payload);
    switch (action) {
      case 'connect':
        connected = true;
        mode = saved?.mode ?? 'normal';
        gains = { ...(saved?.gains ?? defaults) };
        document.querySelector('#disconnect').disabled = false;
        updateDemo('Conexão simulada.', true);
        break;
      case 'cache-settings':
        remembering = value;
        saveSettings();
        break;
      case 'mode':
        mode = value;
        saveSettings();
        updateDemo('Modo selecionado na demonstração.');
        break;
      case 'apply':
        gains = { ...gains, ...value };
        saveSettings();
        updateDemo('Ganhos aplicados na demonstração.', true);
        break;
      case 'reset':
      case 'restore':
        if (!window.confirm('Restaurar os valores desta demonstração?')) break;
        if (action === 'restore') mode = 'normal';
        gains = { ...defaults };
        saveSettings();
        updateDemo('Valores de demonstração restaurados.', true);
        break;
      case 'ganhos':
        updateDemo('Ganhos de exemplo exibidos.');
        break;
      case 'info':
        window.kubaDeviceDetails('Demonstração · Kuba Mali 2 · Bateria de exemplo: 78%');
        break;
      case 'exportar-anc':
        downloadDemoReport();
        break;
      case 'toggle':
        playing = !playing;
        updateDemo(playing ? 'Reprodução simulada.' : 'Pausa simulada.');
        break;
      case 'prev':
      case 'next':
        updateDemo(action === 'prev' ? 'Faixa anterior simulada.' : 'Próxima faixa simulada.');
        break;
      case 'volume-set':
      case 'volume-up':
      case 'volume-down':
        volume = Math.max(0, Math.min(100, action === 'volume-set' ? value : volume + (action === 'volume-up' ? 5 : -5)));
        updateDemo();
        break;
      case 'auri':
        window.location.assign('https://kuba.audio/products/auri');
        break;
    }
  }
};

document.querySelector('#disconnect').addEventListener('click', event => {
  connected = false;
  event.currentTarget.disabled = true;
  updateDemo('Desconexão simulada.', true);
});
window.kubaRemember(remembering);
updateDemo();
