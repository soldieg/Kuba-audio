'use strict';
(() => {
  const tx = (pt, en) => (document.documentElement.lang.startsWith('en') ? en : pt);
  const make = (tag, parent, caption, cls) => {
    const item = document.createElement(tag);
    if (caption != null) item.textContent = caption;
    if (cls) item.className = cls;
    parent.append(item);
    return item;
  };
  const row = (p) => make('div', p, null, 'mixRow');
  const btn = (p, name, fn) => {
    const b = make('button', p, name, 'act');
    b.type = 'button';
    b.onclick = fn;
    return b;
  };
  const label = (p, name) => make('p', p, name, 'mixNote');
  const title = (p, name) => make('h3', p, name, 'mono-label');
  const number = (x, min, max) => Number.isFinite(x) && x >= min && x <= max;
  const good = (b) =>
    Array.isArray(b) && b.length === 10 && b.every((x) => Number.isInteger(x) && number(x, -12, 12));
  const pair = (b) => Array.isArray(b) && b.length === 2 && number(b[0], -30, 3) && number(b[1], -30, 0);
  const flat = () => Array(10).fill(0);
  let data = { slots: [flat(), flat()], saved: [], rooms: [null, null, null, null], history: [] };
  try {
    const parsed = JSON.parse(
      window.KubaNative?.studio?.() || localStorage.getItem('studio-v1') || 'null',
    );
    if (
      parsed &&
      parsed.slots.length === 2 &&
      parsed.slots.every(good) &&
      parsed.rooms.length === 4 &&
      parsed.rooms.every((p) => p === null || pair(p)) &&
      parsed.saved.length <= 32 &&
      parsed.saved.every((p) => typeof p.name === 'string' && p.name.length <= 32 && good(p.bands)) &&
      parsed.history.length <= 12 &&
      parsed.history.every(pair)
    )
      data = parsed;
  } catch {
    /* Ignore damaged or unavailable storage. */
  }
  const save = () => {
    try {
      const json = JSON.stringify(data);
      if (window.KubaNative?.saveStudio) {
        if (!window.KubaNative.saveStudio(json)) throw Error();
      } else localStorage.setItem('studio-v1', json);
      return true;
    } catch {
      message(tx('Falha ao guardar perfil', 'Unable to save profile'));
      return false;
    }
  };
  const gains = el('gainBank');
  make('summary', gains, tx('Perfis e histórico de ganhos', 'Gain profiles and history'));
  const roomNames = [
    tx('Escritório', 'Office'),
    tx('Rua', 'Street'),
    tx('Academia', 'Gym'),
    tx('Transporte', 'Transit'),
  ];
  const roomRow = row(gains);
  let room = 0;
  const roomButtons = roomNames.map((n, i) =>
    btn(roomRow, n, () => {
      room = i;
      showGains();
    }),
  );
  const comparison = label(gains, '');
  const roomActions = row(gains);
  const pending = () => [staged.anc ?? state.gains.anc, staged.trans ?? state.gains.trans];
  const usable = () => state.connected && state.controlsReady && !busy;
  const stagePair = (p) => {
    if (!usable() || !pair(p)) return;
    staged = { anc: p[0], trans: p[1] };
    refresh();
    message(t.staged);
  };
  const saveRoom = btn(roomActions, tx('Guardar par', 'Save pair'), () => {
    if (pair(pending())) {
      data.rooms[room] = pending();
      save();
      showGains();
    }
  });
  const useRoom = btn(roomActions, '', () => stagePair(data.rooms[room]));
  label(
    gains,
    tx(
      'ANC / Transparência em dB. Selecione e toque em Aplicar para enviar.',
      'ANC / Transparency in dB. Select and tap Apply to send.',
    ),
  );
  const history = row(gains);
  const print = (p) => (pair(p) ? p.map((n) => n.toFixed(2)).join(' / ') + ' dB' : '—');
  function showGains() {
    readFilters.disabled = !usable();
    roomButtons.forEach((b, i) => b.classList.toggle('gold', i === room));
    comparison.textContent =
      tx('Lido  ', 'Read  ') + print([state.gains.anc, state.gains.trans]) + '  →  ' + print(pending());
    saveRoom.disabled = !usable() || !pair(pending());
    if (data.rooms[room] && pair([state.gains.anc, state.gains.trans])) {
      const [a, b] = data.rooms[room];
      comparison.textContent +=
        ' · Δ ' + (a - state.gains.anc).toFixed(2) + ' / ' + (b - state.gains.trans).toFixed(2) + ' dB';
    }
    useRoom.textContent = print(data.rooms[room]);
    useRoom.disabled = !usable() || !data.rooms[room];
    history.replaceChildren();
    data.history.forEach((p, i) => {
      btn(history, '#' + (i + 1) + '  ' + print(p), () => stagePair(p)).disabled = !usable();
    });
  }
  window.showGainBank = showGains;
  window.keepGains = () => {
    const p = [state.gains.anc, state.gains.trans];
    if (!usable()) return false;
    if (!pair(p)) return true;
    data.history = [p, ...data.history.filter((x) => x[0] !== p[0] || x[1] !== p[1])].slice(0, 12);
    showGains();
    return save();
  };
  const filters = el('ancBank');
  make('summary', filters, tx('Curvas de ANC no fone', 'Earbud ANC curves'));
  label(
    filters,
    tx(
      'Leia os filtros do fone. Os 11 pontos editam apenas a prévia. Frequência relativa f/Fs em escala logarítmica, sem taxa interna conhecida.',
      'Read earbud filters. The 11 points edit the preview only. Logarithmic relative frequency f/Fs, internal rate unknown.',
    ),
  );
  const readFilters = btn(filters, tx('Ler filtros', 'Read filters'), () => dispatch('read-filters'));
  const panel = make('div', filters);
  panel.hidden = true;
  const groups = row(panel);
  let curves = null,
    group = 0,
    point = 5,
    filterPointer = null;
  const empty = () => [Array(11).fill(0), Array(11).fill(0)];
  let edits = empty(),
    undoCurve = [];
  const groupsBtns = ['ANC', tx('Transparência', 'Transparency')].map((n, i) =>
    btn(groups, n, () => {
      group = i;
      plot();
    }),
  );
  const plotArea = make('canvas', panel);
  plotArea.id = 'ancChart';
  const editor = row(panel),
    select = make('select', editor),
    delta = make('input', editor);
  for (let i = 0; i < 11; i++) make('option', select, '#' + (i + 1)).value = i;
  select.setAttribute('aria-label', tx('Ponto', 'Point'));
  select.onchange = () => {
    point = +select.value;
    plot();
  };
  const detail = label(panel, '');
  Object.assign(delta, { type: 'range', min: -6, max: 6, step: 0.1 });
  delta.setAttribute('aria-label', 'Δ dB');
  const clone = (a) => a.map((v) => v.slice());
  function snapshot() {
    undoCurve.push(clone(edits));
    if (undoCurve.length > 50) undoCurve.shift();
  }
  delta.oninput = () => {
    snapshot();
    edits[group][point] = delta.valueAsNumber;
    plot();
  };
  const operations = row(panel);
  btn(operations, tx('Desfazer', 'Undo'), () => {
    if (undoCurve.length) edits = undoCurve.pop();
    plot();
  });
  btn(operations, tx('Zerar grupo', 'Reset group'), () => {
    snapshot();
    edits[group].fill(0);
    plot();
  });
  btn(operations, tx('Salvar curvas', 'Save curves'), () => {
    data.filters = clone(edits);
    if (save()) plot();
  });
  const restoreCurve = btn(operations, tx('Abrir salvas', 'Load saved'), () => {
    snapshot();
    edits = clone(data.filters);
    plot();
  });
  function plot() {
    if (!curves || !filters.open) return;
    groupsBtns.forEach((b, i) => b.classList.toggle('gold', i === group));
    const original = curves[group],
      values = edits[group];
    restoreCurve.disabled = !(
      Array.isArray(data.filters) &&
      data.filters.length === 2 &&
      data.filters.every((v) => Array.isArray(v) && v.length === 11 && v.every((g) => number(g, -6, 6)))
    );
    const { c, w, h } = canvas(plotArea),
      x = (i) => 26 + ((w - 43) * i) / 10,
      y = (v) => 14 + ((24 - v) * (h - 44)) / 48;
    for (const db of [-24, -12, 0, 12, 24]) {
      c.fillStyle = '#aaa493';
      c.fillText(db, 11, y(db) + 3);
      c.strokeStyle = '#453f31';
      c.beginPath();
      c.moveTo(24, y(db));
      c.lineTo(w - 12, y(db));
      c.stroke();
    }
    for (const edited of [false, true]) {
      c.beginPath();
      c.strokeStyle = edited ? '#f1c84b' : '#969084';
      c.lineWidth = 2;
      original.forEach((v, i) => {
        const j = Math.min(9, Math.floor(i / 50)),
          f = i / 50 - j;
        const offset = values[j] + (values[j + 1] - values[j]) * f * f * (3 - 2 * f);
        c.lineTo(x(i / 50), y(v + (edited ? offset : 0)));
      });
      c.stroke();
    }
    values.forEach((v, i) => {
      c.fillStyle = i === point ? 'white' : '#f1c84b';
      c.beginPath();
      c.arc(x(i), y(original[50 * i] + v), i === point ? 5 : 3, 0, Math.PI * 2);
      c.fill();
      c.fillText(i + 1, x(i), h - 10);
    });
    delta.value = values[point];
    select.value = String(point);
    const base = original[point * 50];
    detail.textContent =
      'f/Fs ' +
      (1e-6 * Math.pow(500000, point / 10)).toFixed(7) +
      ' · ' +
      base.toFixed(2) +
      ' → ' +
      (base + values[point]).toFixed(2) +
      ' dB · Δ ' +
      values[point].toFixed(1) +
      ' dB';
  }
  plotArea.onpointerdown = (e) => {
    if (filterPointer !== null) return;
    filterPointer = e.pointerId;
    plotArea.setPointerCapture(filterPointer);
    const r = plotArea.getBoundingClientRect();
    point = Math.max(0, Math.min(10, Math.round(((e.clientX - r.left - 26) * 10) / (r.width - 43))));
    snapshot();
    plotArea.onpointermove(e);
  };
  plotArea.onpointermove = (e) => {
    if (filterPointer !== e.pointerId) return;
    const r = plotArea.getBoundingClientRect();
    const v = 24 - (48 * (e.clientY - r.top - 14)) / (r.height - 44) - curves[group][50 * point];
    edits[group][point] = Math.min(6, Math.max(-6, Math.round(v * 10) / 10));
    plot();
  };
  plotArea.onlostpointercapture = () => {
    filterPointer = null;
  };
  filters.ontoggle = plot;
  window.addEventListener('resize', plot);
  window.kubaFilters = (v) => {
    curves = v;
    edits = empty();
    undoCurve = [];
    panel.hidden = !v;
    plot();
  };
  window.resetFilterDraft = () => {
    edits = empty();
    undoCurve = [];
    plot();
  };

  showGains();

  const eq = el('equalizer');
  make('summary', eq, tx('Equalizador musical  ·  10 bandas', 'Music EQ  ·  10 bands'));
  label(
    eq,
    tx(
      'Curvas de projeto em dB por frequência (Hz). O áudio permanece inalterado.',
      'Design curves in dB by frequency (Hz). Audio stays unchanged.',
    ),
  );
  const presetRow = row(eq);
  const names = [
    tx('Plano', 'Flat'),
    tx('Graves', 'Bass'),
    tx('Vocal', 'Voice'),
    'Rock',
    'Jazz',
    'Cinema',
  ];
  const presets = [
    flat(),
    [5, 4, 3, 1, 0, 0, 0, 0, 0, 0],
    [-2, -2, -1, 0, 1, 3, 3, 1, 0, 0],
    [-2, 0, 2, 4, -2, -2, 0, 0, 4, 4],
    [0, 0, 0, 4, 4, 4, 0, 2, 3, 4],
    [4, 3, 1, 0, -1, 0, 2, 2, 1, 1],
  ];
  let side = 0,
    band = 5,
    pointer = null;
  const undo = [],
    redo = [];
  function mark() {
    undo.push([side, data.slots[side].slice()]);
    if (undo.length > 64) undo.shift();
    redo.length = 0;
  }
  function replace(v) {
    if (good(v)) {
      mark();
      data.slots[side] = v.slice();
      save();
      draw();
    }
  }
  function move(from, to) {
    if (!from.length) return;
    const [s, v] = from.pop();
    to.push([s, data.slots[s].slice()]);
    side = s;
    data.slots[s] = v;
    save();
    draw();
  }
  names.forEach((n, i) => btn(presetRow, n, () => replace(presets[i])));
  const ab = row(eq);
  const tabs = ['A', 'B'].map((n, i) =>
    btn(ab, n, () => {
      side = i;
      draw();
    }),
  );
  const copy = btn(ab, '', () => {
    const v = data.slots[side];
    side = 1 - side;
    replace(v);
    side = 1 - side;
    draw();
  });
  const back = btn(ab, tx('Desfazer', 'Undo'), () => move(undo, redo));
  const forward = btn(ab, tx('Refazer', 'Redo'), () => move(redo, undo));
  const graph = make('canvas', eq);
  graph.id = 'musicChart';
  graph.setAttribute('aria-label', tx('Curvas A e B em dB', 'Curves A and B in dB'));
  const freq = ['31', '62', '125', '250', '500', '1k', '2k', '4k', '8k', '16k'];
  const bar = row(eq),
    pick = make('select', bar),
    slider = make('input', bar),
    info = make('output', bar);
  pick.setAttribute('aria-label', tx('Frequência', 'Frequency'));
  freq.forEach((x, i) => {
    make('option', pick, x + ' Hz').value = i;
  });
  pick.onchange = () => {
    band = +pick.value;
    draw();
  };
  Object.assign(slider, { type: 'range', min: -12, max: 12, step: 1 });
  slider.setAttribute('aria-label', 'dB');
  slider.oninput = () => {
    const v = data.slots[side].slice();
    v[band] = slider.valueAsNumber;
    replace(v);
  };
  function canvas(el) {
    const w = el.clientWidth,
      h = el.clientHeight,
      d = window.devicePixelRatio || 1;
    el.width = Math.round(w * d);
    el.height = Math.round(h * d);
    const c = el.getContext('2d');
    c.scale(d, d);
    c.font = '10px monospace';
    c.textAlign = 'center';
    return { c, w, h };
  }
  function draw() {
    const b = data.slots[side],
      alt = data.slots[1 - side];
    tabs.forEach((v, i) => v.classList.toggle('gold', i === side));
    copy.textContent = side ? 'B → A' : 'A → B';
    back.disabled = !undo.length;
    forward.disabled = !redo.length;
    pick.value = String(band);
    slider.value = b[band];
    info.textContent = b[band] + ' dB   Δ ' + (b[band] - alt[band]) + ' dB';
    if (!eq.open) return;
    const { c, w, h } = canvas(graph);
    const x = (i) => 27 + ((w - 46) * i) / 9,
      y = (v) => 15 + ((12 - v) * (h - 44)) / 24;
    for (const g of [-12, -6, 0, 6, 12]) {
      c.fillStyle = '#aaa493';
      c.fillText(g, 11, y(g) + 3);
      c.strokeStyle = g ? '#39342b' : '#716951';
      c.beginPath();
      c.moveTo(26, y(g));
      c.lineTo(w - 12, y(g));
      c.stroke();
    }
    for (const v of [alt, b]) {
      c.strokeStyle = v === b ? '#f1c84b' : '#868274';
      c.lineWidth = 2;
      c.beginPath();
      v.forEach((g, i) => c.lineTo(x(i), y(g)));
      c.stroke();
    }
    b.forEach((g, i) => {
      c.fillStyle = i === band ? 'white' : '#f1c84b';
      c.beginPath();
      c.arc(x(i), y(g), i === band ? 5 : 3.4, 0, Math.PI * 2);
      c.fill();
      c.fillText(freq[i], x(i), h - 9);
    });
  }
  graph.onpointerdown = (e) => {
    if (pointer !== null) return;
    const r = graph.getBoundingClientRect();
    pointer = e.pointerId;
    graph.setPointerCapture(pointer);
    mark();
    band = Math.min(9, Math.max(0, Math.round(((e.clientX - r.left - 27) * 9) / (r.width - 46))));
    graph.onpointermove(e);
  };
  graph.onpointermove = (e) => {
    if (pointer !== e.pointerId) return;
    const r = graph.getBoundingClientRect();
    data.slots[side][band] = Math.max(
      -12,
      Math.min(12, Math.round(12 - ((e.clientY - r.top - 15) * 24) / (r.height - 44))),
    );
    draw();
  };
  graph.onlostpointercapture = () => {
    pointer = null;
    save();
  };
  eq.ontoggle = draw;
  window.addEventListener('resize', draw);
  label(
    eq,
    tx(
      'Amarelo • curva ativa no editor. Cinza • comparação.',
      'Gold • selected curve. Grey • comparison.',
    ),
  );
  const bank = row(eq),
    name = make('input', bank),
    saved = row(eq);
  name.placeholder = tx('Nome do preset', 'Preset name');
  name.maxLength = 32;
  const note = label(eq, '');
  function list() {
    saved.replaceChildren();
    for (const p of data.saved)
      btn(saved, p.name, () => {
        name.value = p.name;
        replace(p.bands);
        list();
      });
    store.disabled = !name.value.trim();
    store.textContent = data.saved.some((p) => p.name === name.value.trim())
      ? tx('Substituir', 'Replace')
      : tx('Salvar', 'Save');
  }
  const store = btn(bank, '', () => {
    const key = name.value.trim();
    if (!key) return;
    const rest = data.saved.filter((p) => p.name !== key);
    if (rest.length >= 32) {
      note.textContent = tx('Limite de 32 presets', '32 preset limit');
      return;
    }
    data.saved = [...rest, { name: key, bands: data.slots[side].slice() }];
    save();
    list();
  });
  btn(bank, tx('Excluir', 'Delete'), () => {
    data.saved = data.saved.filter((p) => p.name !== name.value.trim());
    save();
    list();
  });
  name.oninput = list;
  const transfer = row(eq),
    json = make('input', transfer);
  json.placeholder = tx('Dez ganhos em JSON', 'Ten gains in JSON');
  json.maxLength = 256;
  btn(transfer, tx('Exportar', 'Export'), () => {
    json.value = JSON.stringify(data.slots[side]);
    json.select();
  });
  btn(transfer, tx('Importar', 'Import'), () => {
    try {
      const v = JSON.parse(json.value);
      if (!good(v)) throw Error();
      replace(v);
      note.textContent = '';
    } catch {
      note.textContent = tx('Use dez inteiros de −12 a +12.', 'Use ten integers from −12 to +12.');
    }
  });
  btn(eq, tx('Aplicar no DSP • indisponível', 'Apply to DSP • unavailable'), () => {}).disabled = true;
  list();
  draw();

  const mic = el('micTest');
  title(mic, tx('Microfone', 'Microphone'));
  label(
    mic,
    tx(
      'Grava 5 s em memória. Fale ou fique em silêncio para medir o ambiente. Confira a entrada usada.',
      'Records 5 s in memory. Speak or stay silent to sample the room. Check the active input.',
    ),
  );
  const actions = row(mic);
  const record = btn(actions, tx('Gravar 5 s', 'Record 5 s'), () => dispatch('mic-record'));
  label(mic,tx('Experimental · Android 12+. Selecione Normal ou ANC. O microfone do Mali 2 pode reduzir a qualidade da música. Alterna os modos por 60 s e mantém o último.', 'Experimental · Android 12+. Select Normal or ANC. Mali 2 microphone may reduce music quality. Switches modes for 60 s and keeps the last one.'));
  const auto = btn(actions, tx('ANC adaptativo · 60 s','Adaptive ANC · 60 s'), () => dispatch('mic-auto'));
  const play = btn(actions, tx('Ouvir', 'Listen'), () => dispatch('mic-play'));
  const clear = btn(actions, tx('Apagar', 'Discard'), () => {
    reference = null;
    dispatch('mic-clear');
  });
  let reference = null,
    last;
  const ref = btn(actions, tx('Referência A', 'Set A'), () => {
    reference = last;
    window.kubaMic(last);
  });
  const meter = make('canvas', mic),
    reading = label(mic, '');
  window.kubaMic = (d) => {
    last = d;
    auto.disabled = record.disabled = d.state === 'recording' || d.state === 'ambient';
    play.disabled = ref.disabled = d.state !== 'ready';
    clear.disabled = d.state === 'idle';
    clear.textContent = record.disabled ? tx('Cancelar', 'Cancel') : tx('Apagar', 'Discard');
    meter.hidden = !d.bands;
    if (!d.bands) {
      reading.textContent =
        {
          ambient: d.seconds ? 'Mali 2 · ' + d.seconds + '/60 s · ' + d.rms.toFixed(1) + ' dBFS' : tx('Conferindo o microfone do Mali 2…','Checking Mali 2 microphone…'),
          ended: tx('Teste encerrado. Confira o modo ativo.', 'Test ended. Check active mode.'),
          noRoute: tx('Confira Android 12+, modo Normal ou ANC e microfone Bluetooth do Mali 2 disponível fora de chamada.', 'Check Android 12+, Normal or ANC mode and Mali 2 Bluetooth microphone outside calls.'),
          denied: tx('Permita o microfone para testar.', 'Allow microphone access to test.'),
          error: tx('Entrada ou reprodução indisponível.', 'Input or playback unavailable.'),
          recording: tx('Gravando…', 'Recording…'),
        }[d.state] || '';
      return;
    }
    const { c, w, h } = canvas(meter);
    d.bands.forEach((v, i) => {
      const col = w / 9,
        level = (h - 22) * Math.max(0, Math.min(1, (v + 90) / 90));
      c.fillStyle = '#f1c84b';
      c.fillRect((i + 0.18) * col, h - 20 - level, col * 0.64, level);
      c.fillText(['63', '125', '250', '500', '1k', '2k', '4k', '8k', '16k'][i], (i + 0.5) * col, h - 6);
    });
    reading.textContent =
      (d.input || tx('Entrada do sistema', 'System input')) +
      ' · ' +
      d.seconds.toFixed(1) +
      ' s · RMS ' +
      d.rms.toFixed(1) +
      ' dBFS · ' +
      tx('Pico ', 'Peak ') +
      d.peak.toFixed(1) +
      ' dBFS' +
      (d.peak >= -0.1 ? tx(' • saturação', ' • clipping') : '') +
      (reference && reference.input === d.input
        ? ' · Δ ' + (d.rms - reference.rms).toFixed(1) + ' dB'
        : '');
  };
  window.kubaMic({ state: 'idle' });
  window.addEventListener('resize', () => window.kubaMic(last));
})();
