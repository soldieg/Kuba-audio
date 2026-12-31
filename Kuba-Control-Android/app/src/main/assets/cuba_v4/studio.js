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
  const layouts = {
    10: [31.25, 62.5, 125, 250, 500, 1000, 2000, 4000, 8000, 16000],
    15: [25, 40, 63, 100, 160, 250, 400, 630, 1000, 1600, 2500, 4000, 6300, 10000, 16000],
    31: [
      20, 25, 31.5, 40, 50, 63, 80, 100, 125, 160, 200, 250, 315, 400, 500, 630, 800, 1000, 1250, 1600, 2000,
      2500, 3150, 4000, 5000, 6300, 8000, 10000, 12500, 16000, 20000,
    ],
  };
  const gainList = (b) => Array.isArray(b) && Boolean(layouts[b.length]) && b.every((x) => number(x, -12, 12));
  const good = (c) => Boolean(c) && gainList(c.l) && gainList(c.r) && c.l.length === c.r.length && number(c.bal, -12, 12);
  const curveOf = (b) => ({ l: b.slice(), r: b.slice(), bal: 0 });
  const copyCurve = (c) => ({ l: c.l.slice(), r: c.r.slice(), bal: c.bal });
  const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
  const pair = (b) => Array.isArray(b) && b.length === 2 && number(b[0], -30, 3) && number(b[1], -30, 0);
  const sidesOk = (b, max) => Array.isArray(b) && b.length === 2 && b.every((x) => number(x, -30, max));
  const modeKeys = ['normal', 'transparencia', 'anc'];
  const roomOk = (r) =>
    r === null ||
    (Boolean(r) &&
      (r.mode === null || modeKeys.includes(r.mode)) &&
      sidesOk(r.gains?.anc, 3) &&
      sidesOk(r.gains?.trans, 0) &&
      (r.eq === null || good(r.eq)));
  // Earlier versions stored ten gains for both ears and rooms with only an ANC and transparency pair.
  const upgradeCurve = (c) => (gainList(c) ? curveOf(c) : c);
  const upgradeRoom = (r) =>
    pair(r) ? { mode: null, gains: { anc: [r[0], r[0]], trans: [r[1], r[1]] }, eq: null } : r;
  const flat = (n = 10) => curveOf(Array(n).fill(0));
  let data = {
    slots: [flat(), flat()],
    saved: [],
    rooms: [null, null, null, null],
    history: [],
    cycle: modeKeys.slice(),
    auto: { call: null, game: null, media: null },
  };
  try {
    const parsed = JSON.parse(
      window.KubaNative?.studio?.() || localStorage.getItem('studio-v1') || 'null',
    );
    if (parsed) {
      parsed.slots = parsed.slots.map(upgradeCurve);
      parsed.saved = parsed.saved.map((p) => (p.bands ? { name: p.name, curve: curveOf(p.bands) } : p));
      parsed.rooms = parsed.rooms.map(upgradeRoom);
      parsed.cycle ??= data.cycle;
      parsed.auto ??= data.auto;
      if (
        parsed.slots.length === 2 &&
        parsed.slots.every(good) &&
        parsed.rooms.length === 4 &&
        parsed.rooms.every(roomOk) &&
        parsed.saved.length <= 32 &&
        parsed.saved.every((p) => typeof p.name === 'string' && p.name.length <= 32 && good(p.curve)) &&
        parsed.history.length <= 12 &&
        parsed.history.every(pair) &&
        parsed.cycle.length >= 2 &&
        parsed.cycle.every((m) => modeKeys.includes(m)) &&
        Object.values(parsed.auto).every((s) => s === null || [0, 1, 2, 3].includes(s))
      )
        data = parsed;
    }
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
  const usable = () => state.connected && state.controlsReady && !busy;
  const modeName = { normal: t.normal, transparencia: t.trans, anc: t.anc };

  // Mode cycle, right under the three mode buttons.
  const cycles = [
    ['normal', 'transparencia', 'anc'],
    ['normal', 'anc', 'transparencia'],
    ['transparencia', 'anc'],
    ['normal', 'transparencia'],
    ['normal', 'anc'],
  ];
  const cycleRow = row(document.querySelector('[data-modes]').parentElement);
  const cyclePick = make('select', cycleRow);
  cyclePick.id = 'modeCycle';
  cyclePick.setAttribute('aria-label', tx('Ciclo do app', 'App cycle'));
  cycles.forEach((c, i) => {
    make('option', cyclePick, c.map((m) => modeName[m]).join(' → ')).value = i;
  });
  cyclePick.value = Math.max(0, cycles.findIndex((c) => same(c, data.cycle)));
  cyclePick.onchange = () => {
    data.cycle = cycles[+cyclePick.value].slice();
    save();
    showGains();
  };
  const nextMode = () => data.cycle[(data.cycle.indexOf(state.mode) + 1) % data.cycle.length];
  const cycleGo = btn(cycleRow, '', () => dispatch('mode', nextMode()));
  cycleGo.id = 'cycleGo';
  btn(cycleRow, tx('Botão rápido do Android', 'Android quick button'), () => dispatch('add-tile'));

  const gains = el('gainBank');
  make('summary', gains, tx('Perfis e histórico de ganhos', 'Profiles and gain history'));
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
  const roomInfo = label(gains, '');
  const roomActions = row(gains);
  const pending = () => [staged.anc ?? state.gains.anc, staged.trans ?? state.gains.trans];
  const stagePair = (p) => {
    if (!usable() || !pair(p)) return;
    staged = { anc: p[0], trans: p[1] };
    refresh();
    message(t.staged);
  };
  const currentRoom = () => {
    const sides = (kind) => (staged[kind] == null ? state.sides?.[kind] : [staged[kind], staged[kind]]);
    const r = { mode: state.mode, gains: { anc: sides('anc'), trans: sides('trans') }, eq: activeCurve() };
    return roomOk(r) ? JSON.parse(JSON.stringify(r)) : null;
  };
  const saveRoom = btn(roomActions, tx('Guardar perfil', 'Save profile'), () => {
    const r = currentRoom();
    if (!r) return;
    data.rooms[room] = r;
    save();
    dispatch('auto');
    showGains();
  });
  saveRoom.id = 'saveRoom';
  const useRoom = btn(roomActions, tx('Usar e fixar', 'Use and pin'), () => {
    const r = data.rooms[room];
    if (!usable() || !r || !window.keepGains()) return;
    if (r.eq) showCurve(r.eq);
    dispatch('profile', r);
  });
  useRoom.id = 'useRoom';
  label(
    gains,
    tx(
      'Um perfil guarda modo, ganhos dos dois lados e EQ. Usar e fixar aplica tudo e repete quando o Mali 2 reconectar.',
      'A profile keeps mode, gains for both sides and EQ. Use and pin applies everything and repeats it when the Mali 2 reconnects.',
    ),
  );
  const history = row(gains);
  const print = (p) => (pair(p) ? p.map((n) => n.toFixed(2)).join(' / ') + ' dB' : '—');
  const printSides = (p) => (p[0] === p[1] ? p[0].toFixed(2) : p.map((n) => n.toFixed(2)).join(' | ')) + ' dB';
  function showGains() {
    readFilters.disabled = !usable();
    cycleGo.textContent = tx('Alternar · ', 'Switch · ') + modeName[nextMode()];
    cycleGo.disabled = !usable();
    roomButtons.forEach((b, i) => b.classList.toggle('gold', i === room));
    comparison.textContent =
      tx('Lido  ', 'Read  ') + print([state.gains.anc, state.gains.trans]) + '  →  ' + print(pending());
    const r = data.rooms[room];
    roomInfo.textContent = r
      ? [
          r.mode ? modeName[r.mode] : tx('Modo atual', 'Current mode'),
          'ANC ' + printSides(r.gains.anc),
          tx('Transp. ', 'Transp. ') + printSides(r.gains.trans),
          r.eq ? 'EQ ' + r.eq.l.length + tx(' bandas', ' bands') : tx('EQ desligado', 'EQ off'),
        ].join(' · ')
      : tx('Perfil vazio. Ajuste o fone e guarde.', 'Empty profile. Adjust the earbuds and save.');
    saveRoom.disabled = !usable() || !currentRoom();
    useRoom.disabled = !usable() || !r;
    history.replaceChildren();
    data.history.forEach((p, i) => {
      btn(history, '#' + (i + 1) + '  ' + print(p), () => stagePair(p)).disabled = !usable();
    });
    showSides();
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

  const addSection = (id, after, name) => {
    const box = document.createElement('details');
    box.className = 'audioTools';
    box.id = id;
    after.after(box);
    make('summary', box, name);
    return box;
  };
  const lados = addSection('sideGains', gains, tx('Ganhos por lado', 'Gains per side'));
  label(
    lados,
    tx(
      'Ajusta cada lado em separado. Os nomes seguem o protocolo do chip: confirme no ouvido qual lado muda.',
      'Adjusts each side on its own. Names follow the chip protocol: confirm by ear which side changes.',
    ),
  );
  const sideFields = [
    ['anc', 3, t.gainAnc],
    ['trans', 0, t.gainTrans],
  ].flatMap(([kind, max, name]) => {
    const line = row(lados);
    make('span', line, name);
    return [tx('Esq.', 'Left'), tx('Dir.', 'Right')].map((side, i) => {
      const field = make('input', line);
      Object.assign(field, { type: 'number', min: -30, max, step: 0.5 });
      field.setAttribute('aria-label', name + ' ' + side);
      field.placeholder = side;
      field.oninput = () => {
        field.dataset.edited = '1';
      };
      return { field, kind, max, i };
    });
  });
  const sideGo = btn(row(lados), tx('Aplicar por lado', 'Apply per side'), () => {
    const value = { anc: [], trans: [] };
    for (const { field, kind, max, i } of sideFields) {
      if (!field.value || !number(field.valueAsNumber, -30, max)) {
        message(t.gain);
        return;
      }
      value[kind][i] = field.valueAsNumber;
    }
    if (!window.keepGains()) return;
    for (const { field } of sideFields) delete field.dataset.edited;
    dispatch('apply', value);
  });
  sideGo.id = 'applySides';
  function showSides() {
    sideGo.disabled = !usable();
    for (const { field, kind, i } of sideFields) {
      field.disabled = !usable();
      if (!state.connected) delete field.dataset.edited;
      if (!field.dataset.edited) field.value = state.sides?.[kind]?.[i] ?? '';
    }
  }

  const autoBox = addSection('autoProfile', lados, tx('Perfil automático', 'Automatic profile'));
  label(
    autoBox,
    tx(
      'Troca de perfil pelo tipo de som do celular. Sem som com regra, volta ao perfil fixado.',
      'Switches profile by the kind of sound on the phone. With no matching sound, the pinned profile returns.',
    ),
  );
  for (const [kind, name] of [
    ['call', tx('Chamada', 'Call')],
    ['game', tx('Jogo', 'Game')],
    ['media', tx('Música e vídeo', 'Music and video')],
  ]) {
    const line = row(autoBox);
    make('span', line, name);
    const choice = make('select', line);
    choice.dataset.auto = kind;
    choice.setAttribute('aria-label', name);
    make('option', choice, tx('Não trocar', 'Do not switch')).value = '';
    roomNames.forEach((n, i) => {
      make('option', choice, n).value = i;
    });
    choice.value = data.auto[kind] ?? '';
    choice.onchange = () => {
      data.auto[kind] = choice.value === '' ? null : +choice.value;
      if (save()) dispatch('auto');
    };
  }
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

  const eq = el('equalizer');
  make('summary', eq, tx('Equalizador musical', 'Music EQ'));
  label(
    eq,
    tx(
      'Ganhos em dB por frequência (Hz). Ligue para ouvir na música deste celular. A curva fica no app e volta quando o Mali 2 reconectar.',
      'Gains in dB by frequency (Hz). Turn on to hear it on music from this phone. The curve stays in the app and returns when the Mali 2 reconnects.',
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
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [5, 4, 3, 1, 0, 0, 0, 0, 0, 0],
    [-2, -2, -1, 0, 1, 3, 3, 1, 0, 0],
    [-2, 0, 2, 4, -2, -2, 0, 0, 4, 4],
    [0, 0, 0, 4, 4, 4, 0, 2, 3, 4],
    [4, 3, 1, 0, -1, 0, 2, 2, 1, 1],
  ];
  const half = (v) => Math.max(-12, Math.min(12, Math.round(v * 2) / 2)) + 0;
  // Reads a gain between the known points on a logarithmic frequency axis.
  function interpolate(points, values, hz) {
    if (hz <= points[0]) return values[0];
    for (let i = 1; i < points.length; i++)
      if (hz <= points[i])
        return (
          values[i - 1] +
          ((values[i] - values[i - 1]) * Math.log(hz / points[i - 1])) / Math.log(points[i] / points[i - 1])
        );
    return values.at(-1);
  }
  const resize = (values, n) =>
    values.length === n
      ? values.slice()
      : layouts[n].map((hz) => half(interpolate(layouts[values.length], values, hz)));
  const resizeCurve = (c, n) => ({ l: resize(c.l, n), r: resize(c.r, n), bal: c.bal });
  let side = 0,
    ear = 'both',
    band = 5,
    pointer = null,
    live = false,
    sent = '';
  const undo = [],
    redo = [];
  const shown = (c) => (ear === 'r' ? c.r : c.l);
  function activeCurve() {
    return live ? copyCurve(data.slots[side]) : null;
  }
  function mark() {
    undo.push([side, copyCurve(data.slots[side])]);
    if (undo.length > 64) undo.shift();
    redo.length = 0;
  }
  function replace(c) {
    if (!good(c) || same(c, data.slots[side])) return;
    mark();
    data.slots[side] = copyCurve(c);
    save();
    draw();
  }
  function edit(values) {
    const c = copyCurve(data.slots[side]);
    if (ear !== 'r') c.l = values.slice();
    if (ear !== 'l') c.r = values.slice();
    return c;
  }
  function move(from, to) {
    if (!from.length) return;
    const [s, c] = from.pop();
    to.push([s, copyCurve(data.slots[s])]);
    side = s;
    data.slots[s] = c;
    save();
    draw();
  }
  names.forEach((n, i) =>
    btn(presetRow, n, () => replace(edit(resize(presets[i], data.slots[side].l.length)))),
  );
  const ab = row(eq);
  const tabs = ['A', 'B'].map((n, i) =>
    btn(ab, n, () => {
      side = i;
      draw();
    }),
  );
  const copy = btn(ab, '', () => {
    const c = data.slots[side];
    side = 1 - side;
    replace(c);
    side = 1 - side;
    draw();
  });
  const back = btn(ab, tx('Desfazer', 'Undo'), () => move(undo, redo));
  const forward = btn(ab, tx('Refazer', 'Redo'), () => move(redo, undo));
  const shape = row(eq);
  const count = make('select', shape);
  count.id = 'eqBands';
  count.setAttribute('aria-label', tx('Quantidade de bandas', 'Number of bands'));
  for (const n of Object.keys(layouts)) make('option', count, n + tx(' bandas', ' bands')).value = n;
  count.onchange = () => replace(resizeCurve(data.slots[side], +count.value));
  const ears = [
    ['both', tx('Dois lados', 'Both sides')],
    ['l', tx('Esquerdo', 'Left')],
    ['r', tx('Direito', 'Right')],
  ].map(([key, n]) => {
    const b = btn(shape, n, () => {
      ear = key;
      draw();
    });
    b.dataset.ear = key;
    return b;
  });
  const graph = make('canvas', eq);
  graph.id = 'musicChart';
  graph.setAttribute('aria-label', tx('Curvas A e B em dB', 'Curves A and B in dB'));
  const freqName = (hz) =>
    hz >= 1000 ? +(hz / 1000).toFixed(2) + 'k' : String(hz === 31.25 ? 31 : hz === 62.5 ? 62 : hz);
  const bar = row(eq),
    pick = make('select', bar),
    slider = make('input', bar),
    info = make('output', bar);
  pick.setAttribute('aria-label', tx('Frequência', 'Frequency'));
  pick.onchange = () => {
    band = +pick.value;
    draw();
  };
  Object.assign(slider, { type: 'range', min: -12, max: 12, step: 0.5 });
  slider.setAttribute('aria-label', 'dB');
  slider.oninput = () => {
    const v = shown(data.slots[side]).slice();
    v[band] = slider.valueAsNumber;
    replace(edit(v));
  };
  const balanceRow = row(eq);
  make('span', balanceRow, tx('Balanço E / D', 'Balance L / R'));
  const balance = make('input', balanceRow);
  Object.assign(balance, { id: 'eqBalance', type: 'range', min: -12, max: 12, step: 0.5 });
  balance.setAttribute('aria-label', tx('Balanço', 'Balance'));
  const balanceInfo = make('output', balanceRow);
  balance.oninput = () => replace({ ...copyCurve(data.slots[side]), bal: balance.valueAsNumber });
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
  function sync() {
    const curve = JSON.stringify(data.slots[side]);
    if (!live || curve === sent) return;
    sent = curve;
    dispatch('eq-apply', data.slots[side]);
  }
  function draw() {
    sync();
    const slot = data.slots[side],
      n = slot.l.length,
      hz = layouts[n],
      b = shown(slot);
    // With one ear selected the grey line is the other ear. Otherwise it is the other slot.
    const alt = ear === 'both' ? resize(data.slots[1 - side].l, n) : ear === 'l' ? slot.r : slot.l;
    if (pick.options.length !== n) {
      pick.replaceChildren();
      hz.forEach((f, i) => {
        make('option', pick, freqName(f) + ' Hz').value = i;
      });
    }
    band = Math.min(band, n - 1);
    tabs.forEach((v, i) => v.classList.toggle('gold', i === side));
    ears.forEach((v) => v.classList.toggle('gold', v.dataset.ear === ear));
    count.value = String(n);
    copy.textContent = side ? 'B → A' : 'A → B';
    back.disabled = !undo.length;
    forward.disabled = !redo.length;
    pick.value = String(band);
    slider.value = b[band];
    info.textContent = b[band] + ' dB   Δ ' + (b[band] - alt[band]) + ' dB';
    balance.value = slot.bal;
    balanceInfo.textContent = slot.bal
      ? (slot.bal > 0 ? tx('Direito +', 'Right +') : tx('Esquerdo +', 'Left +')) + Math.abs(slot.bal) + ' dB'
      : tx('Centro', 'Centre');
    if (!eq.open) return;
    const { c, w, h } = canvas(graph);
    const x = (i) => 27 + ((w - 46) * i) / (n - 1),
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
    const every = n === 31 ? 3 : n === 15 ? 2 : 1,
      first = n === 31 ? 2 : 0;
    b.forEach((g, i) => {
      c.fillStyle = i === band ? 'white' : '#f1c84b';
      c.beginPath();
      c.arc(x(i), y(g), i === band ? 5 : n === 31 ? 2.4 : 3.4, 0, Math.PI * 2);
      c.fill();
      if (i % every === first) c.fillText(freqName(hz[i]), x(i), h - 9);
    });
  }
  graph.onpointerdown = (e) => {
    if (pointer !== null) return;
    const r = graph.getBoundingClientRect(),
      last = data.slots[side].l.length - 1;
    pointer = e.pointerId;
    graph.setPointerCapture(pointer);
    mark();
    band = Math.min(last, Math.max(0, Math.round(((e.clientX - r.left - 27) * last) / (r.width - 46))));
    graph.onpointermove(e);
  };
  graph.onpointermove = (e) => {
    if (pointer !== e.pointerId) return;
    const r = graph.getBoundingClientRect();
    const v = shown(data.slots[side]).slice();
    v[band] = half(12 - ((e.clientY - r.top - 15) * 24) / (r.height - 44));
    data.slots[side] = edit(v);
    draw();
  };
  graph.onlostpointercapture = () => {
    pointer = null;
    save();
  };
  function showCurve(c) {
    const at = data.slots.findIndex((s) => same(s, c));
    if (at >= 0) side = at;
    else replace(c);
    draw();
  }
  window.addEventListener('resize', draw);
  label(
    eq,
    tx(
      'Amarelo • curva em edição. Cinza • outra curva, ou o outro lado quando só um está selecionado.',
      'Gold • curve being edited. Grey • other curve, or the other side when only one is selected.',
    ),
  );
  const bank = row(eq),
    name = make('input', bank),
    saved = row(eq);
  bank.id = 'eqBank';
  name.placeholder = tx('Nome do preset', 'Preset name');
  name.maxLength = 32;
  const note = label(eq, '');
  function list() {
    saved.replaceChildren();
    for (const p of data.saved)
      btn(saved, p.name, () => {
        name.value = p.name;
        replace(p.curve);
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
    data.saved = [...rest, { name: key, curve: copyCurve(data.slots[side]) }];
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
  transfer.id = 'eqTransfer';
  json.placeholder = tx('Curva em JSON', 'Curve as JSON');
  json.maxLength = 1024;
  btn(transfer, tx('Exportar', 'Export'), () => {
    const c = data.slots[side];
    json.value = JSON.stringify(same(c.l, c.r) && !c.bal ? c.l : c);
    json.select();
  });
  btn(transfer, tx('Importar', 'Import'), () => {
    try {
      const v = upgradeCurve(JSON.parse(json.value));
      if (!good(v)) throw Error();
      replace(v);
      note.textContent = '';
    } catch {
      note.textContent = tx(
        'Use 10, 15 ou 31 ganhos de −12 a +12, ou uma curva exportada pelo app.',
        'Use 10, 15 or 31 gains from −12 to +12, or a curve exported by the app.',
      );
    }
  });

  // Hearing test. Reference: ISO 226 free-field threshold, relative to 1 kHz. Half of the difference is applied.
  const testHz = [125, 250, 500, 1000, 2000, 4000, 8000];
  const threshold = [22.1, 11.4, 4.4, 2.4, -1.3, -5.4, 12.6];
  const fromHearing = (heard, n) => {
    const base = (heard[0][3] + heard[1][3]) / 2;
    const [l, r] = heard.map((levels) => {
      const fix = levels.map((v, i) => Math.max(-6, Math.min(6, (v - base - (threshold[i] - threshold[3])) / 2)));
      return layouts[n].map((hz) => half(interpolate(testHz, fix, hz)));
    });
    return { l, r, bal: 0 };
  };
  const hearing = make('details', eq);
  hearing.id = 'hearing';
  make('summary', hearing, tx('Criar curva pelo ouvido', 'Create a curve by ear'));
  label(
    hearing,
    tx(
      'Em silêncio, com os dois fones, deixe o volume no meio. Em cada tom, baixe até quase sumir e toque em Próximo. São 14 tons. Não é exame de audição.',
      'In a quiet room, wear both earbuds with volume at half. For each tone, lower it until it almost fades and tap Next. There are 14 tones. This is not a hearing exam.',
    ),
  );
  const testInfo = label(hearing, ''),
    testRow = row(hearing);
  let step = -1,
    level = -50,
    heard = [[], []];
  const playTone = () => dispatch('tone', { hz: testHz[step % 7], ear: Math.floor(step / 7), db: level });
  const softer = btn(testRow, tx('Mais baixo', 'Softer'), () => changeLevel(-4));
  const louder = btn(testRow, tx('Mais alto', 'Louder'), () => changeLevel(4));
  const nextTone = btn(testRow, '', () => {
    if (step >= 0) heard[Math.floor(step / 7)][step % 7] = level;
    else heard = [[], []];
    step++;
    if (step === 14) {
      endTest();
      replace(fromHearing(heard, data.slots[side].l.length));
      testInfo.textContent = tx('Curva criada. Ligue o EQ para ouvir.', 'Curve created. Turn EQ on to hear it.');
      return;
    }
    level = -50;
    playTone();
    showTest();
  });
  nextTone.id = 'nextTone';
  const cancelTest = btn(testRow, tx('Cancelar', 'Cancel'), () => endTest());
  function changeLevel(by) {
    level = Math.max(-90, Math.min(-20, level + by));
    playTone();
    showTest();
  }
  function endTest() {
    if (step >= 0) dispatch('tone-stop');
    step = -1;
    showTest();
  }
  function showTest() {
    const on = step >= 0;
    softer.disabled = louder.disabled = cancelTest.disabled = !on;
    nextTone.textContent = on ? tx('Próximo', 'Next') : tx('Começar', 'Start');
    testInfo.textContent = on
      ? step + 1 + '/14 · ' + (step < 7 ? tx('Esquerdo', 'Left') : tx('Direito', 'Right')) +
        ' · ' + testHz[step % 7] + ' Hz · ' + level + ' dBFS'
      : '';
  }
  hearing.ontoggle = () => {
    if (!hearing.open) endTest();
  };
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) endTest();
  });
  showTest();
  eq.ontoggle = (e) => {
    if (e.target !== eq) return;
    if (!eq.open) endTest();
    draw();
  };

  const power = btn(row(eq), '', () => {
    if (live) dispatch('eq-off');
    else dispatch('eq-apply', data.slots[side]);
  });
  power.id = 'eqPower';
  const status = label(eq, '');
  status.id = 'eqStatus';
  window.kubaEq = ({ state: eqState, curve }) => {
    const resumed = !live;
    live = eqState === 'active' || eqState === 'waiting';
    if (!live) sent = '';
    else if (resumed && good(curve)) {
      curve = copyCurve(curve);
      sent = JSON.stringify(curve);
      if (pointer === null) showCurve(curve);
    }
    power.disabled = eqState === 'old';
    power.textContent = live ? tx('Desligar EQ', 'Turn EQ off') : tx('Ligar EQ na música', 'Turn EQ on for music');
    power.classList.toggle('gold', live);
    status.textContent =
      {
        active: tx('Ligado. Mude a curva e ouça na hora.', 'On. Change the curve and hear it right away.'),
        waiting: tx('Ligado. Aguardando o Mali 2 conectar.', 'On. Waiting for the Mali 2 to connect.'),
        unsupported: tx(
          'Este celular recusou o equalizador do sistema.',
          'This phone refused the system equalizer.',
        ),
        old: tx('Precisa do Android 9 ou superior.', 'Requires Android 9 or later.'),
      }[eqState] || '';
    showGains();
  };
  window.kubaEq({ state: 'off' });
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
