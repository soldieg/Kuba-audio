// Loaded from the same local files on Android and GitHub Pages.
globalThis.KubaUI = {
  showProduct(image, folder, phase, labels) {
    const src = folder + 'mali2-' + phase + '.png';
    if (image.getAttribute('src') !== src) image.src = src;
    image.alt = labels[phase === 'connected' ? 'opened' : phase === 'closed' ? 'closed' : 'photo_' + phase];
  },

  mountControls({ native = false } = {}) {
    const buttonClass = native ? 'act' : 'button';
    const modes = document.querySelector('[data-modes]');
    const gains = document.querySelector('[data-gains]');
    const items = ['normal', 'anc', 'trans'].map(key => {
      const button = document.createElement('button');
      button.type = 'button';
      button.className = buttonClass;
      button.dataset.mode = native && key === 'trans' ? 'transparencia' : key;
      button.dataset.text = key;
      button.setAttribute('aria-pressed', 'false');
      return button;
    });
    modes.replaceChildren(...items);
    const rows = ['anc', 'trans'].map(kind => {
      const row = document.createElement('div');
      row.className = 'gain-row';
      row.dataset.kind = kind;
      const label = document.createElement('label');
      label.className = 'gain-label';
      label.htmlFor = kind;
      label.dataset.text = kind === 'anc' ? 'gainAnc' : 'gainTrans';
      const input = document.createElement('input');
      input.id = kind;
      input.placeholder = '—';
      input.inputMode = 'decimal';
      input.dataset.label = kind + 'Db';
      if (native) {
        input.readOnly = true;
      } else {
        input.type = 'number';
        input.min = '-30';
        input.max = kind === 'anc' ? '3' : '0';
        input.step = '0.01';
      }
      function stepButton(step) {
        const button = document.createElement('button');
        button.type = 'button';
        button.className = buttonClass + ' step';
        button.dataset.target = kind;
        button.dataset.step = String(step);
        button.dataset.label = kind + (step > 0 ? 'Up' : 'Down');
        button.textContent = step > 0 ? '+' : '−';
        return button;
      }
      const unit = document.createElement('span');
      unit.textContent = 'dB';
      row.append(label, stepButton(-1), input, stepButton(1), unit);
      if (native && kind === 'trans') {
        const limits = document.createElement('span');
        limits.className = 'gain-limits';
        for (const [value, text, hint] of [[-30, 'minimum', 'minHint'], [0, 'maximum', 'maxHint']]) {
          const button = document.createElement('button');
          button.type = 'button';
          button.className = buttonClass;
          button.dataset.limit = String(value);
          button.dataset.text = text;
          button.dataset.label = hint;
          limits.append(button);
        }
        row.append(limits);
      }
      return row;
    });
    gains.replaceChildren(...rows);
    return items;
  },

  selectMode(buttons, mode) {
    for (const button of buttons) {
      button.setAttribute('aria-pressed', String(button.dataset.mode === mode));
    }
  },

  localize(language) {
    const english = /^en(-|$)/i.test(language);
    const labels = english ? globalThis.kuba_en : globalThis.kuba_pt;
    document.documentElement.lang = english ? 'en' : 'pt-BR';
    document.title = 'Kuba Mali 2 | ' + labels.heading;
    for (const [key, attribute] of Object.entries({
      text: 'textContent', label: 'aria-label', hint: 'title', alt: 'alt'
    })) {
      for (const node of document.querySelectorAll('[data-' + key + ']')) {
        const value = labels[node.dataset[key]];
        if (attribute === 'textContent') node.textContent = value;
        else node.setAttribute(attribute, value);
      }
    }
    return labels;
  },

  stepGain(kind, value, step) {
    return Math.max(-30, Math.min(kind === 'anc' ? 3 : 0, value + step));
  }
};
