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
  // Holding the button repeats the step.
  const stepper = (p, name, hint, fn) => {
    const b = btn(p, name, fn);
    b.classList.add('stepper');
    b.setAttribute('aria-label', hint);
    let wait, repeat;
    const stop = () => {
      clearTimeout(wait);
      clearInterval(repeat);
    };
    b.onpointerdown = () => {
      stop();
      wait = setTimeout(() => {
        repeat = setInterval(fn, 90);
      }, 420);
    };
    b.onpointerup = b.onpointercancel = b.onpointerleave = stop;
    return b;
  };
  const label = (p, name) => make('p', p, name, 'mixNote');
  const title = (p, name) => make('h3', p, name, 'mono-label');
  const check = (p, name, fn) => {
    const box = make('label', p, null, 'cache-toggle option');
    const input = make('input', box);
    input.type = 'checkbox';
    make('span', box, name);
    input.onchange = () => fn(input.checked);
    return input;
  };
  const choice = (p, name, items, fn) => {
    const s = make('select', p);
    s.setAttribute('aria-label', name);
    for (const [value, text] of items) make('option', s, text).value = value;
    s.onchange = () => fn(s.value);
    return s;
  };
  const field = (p, name, min, max) => {
    const input = make('input', p);
    Object.assign(input, { type: 'number', min, max, step: 'any', inputMode: 'decimal' });
    input.setAttribute('aria-label', name);
    return input;
  };
  const fold = (p, id, name) => {
    const box = make('details', p, null, 'fold');
    box.id = id;
    make('summary', box, name, 'act');
    return box;
  };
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
  const upgradeCurve = (c) => (gainList(c) ? curveOf(c) : c);
  const upgradeRoom = (r) =>
    pair(r) ? { mode: null, gains: { anc: [r[0], r[0]], trans: [r[1], r[1]] }, eq: null } : r;
  const presets = [
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [5, 4, 3, 1, 0, 0, 0, 0, 0, 0],
    [-2, -2, -1, 0, 1, 3, 3, 1, 0, 0],
    [-2, 0, 2, 4, -2, -2, 0, 0, 4, 4],
    [0, 0, 0, 4, 4, 4, 0, 2, 3, 4],
    [4, 3, 1, 0, -1, 0, 2, 2, 1, 1],
  ];
  const presetNames = [
    tx('Plano', 'Flat'),
    tx('Graves', 'Bass'),
    tx('Vocal', 'Voice'),
    'Rock',
    'Jazz',
    'Cinema',
  ];
  const kinds = ['call', 'game', 'media'];
  const fresh = () => ({
    curve: curveOf(presets[0]),
    preset: 'f0',
    custom: {},
    saved: [],
    rooms: [null, null, null, null],
    history: [],
    cycle: modeKeys.slice(),
    auto: kinds.map((kind) => ({ kind, room: null, eq: '' })),
    base: null,
  });
  // Earlier versions had two curves, rooms without mode or EQ, and one profile per kind of sound.
  function upgrade(old) {
    const d = { ...fresh(), ...old };
    d.saved = d.saved.map((p) => (p.bands ? { name: p.name, curve: curveOf(p.bands) } : p));
    d.rooms = d.rooms.map(upgradeRoom);
    if (old.slots) {
      const [a, b] = old.slots.map(upgradeCurve);
      d.curve = a;
      const extra = tx('Curva B', 'Curve B');
      if (good(b) && !same(a, b) && b.l.concat(b.r).some(Boolean) && !d.saved.some((p) => p.name === extra))
        d.saved.push({ name: extra, curve: b });
      d.preset = 'f0';
      delete d.slots;
    }
    if (!Array.isArray(d.auto)) d.auto = kinds.map((kind) => ({ kind, room: old.auto?.[kind] ?? null, eq: '' }));
    return d;
  }
  const ruleOk = (r) =>
    (kinds.includes(r.kind) || (typeof r.app === 'string' && typeof r.name === 'string')) &&
    (r.room === null || [0, 1, 2, 3].includes(r.room)) &&
    typeof r.eq === 'string';
  let data = fresh();
  try {
    const stored = JSON.parse(window.KubaNative?.studio?.() || localStorage.getItem('studio-v1') || 'null');
    if (stored) {
      const d = upgrade(stored);
      if (
        good(d.curve) &&
        Object.values(d.custom).every(good) &&
        d.rooms.length === 4 &&
        d.rooms.every(roomOk) &&
        d.saved.length <= 33 &&
        d.saved.every((p) => typeof p.name === 'string' && p.name.length <= 32 && good(p.curve)) &&
        d.history.length <= 12 &&
        d.history.every(pair) &&
        d.cycle.length >= 2 &&
        d.cycle.every((m) => modeKeys.includes(m)) &&
        d.auto.every(ruleOk) &&
        (d.base === null || (d.base.length === 31 && d.base.every(Number.isFinite)))
      )
        data = d;
    }
  } catch {
    /* Ignore damaged or unavailable storage. */
  }
  // A preset is one of the six originals (f0 to f5), possibly rewritten by the user, or a saved one (s:name).
  const original = (key) =>
    key[0] === 'f' ? curveOf(presets[+key[1]]) : data.saved.find((p) => 's:' + p.name === key)?.curve;
  const presetCurve = (key) => data.custom[key] ?? original(key);
  const presetName = (key) => (key[0] === 'f' ? presetNames[+key[1]] : key.slice(2));
  const allPresets = () => [...presets.map((_, i) => 'f' + i), ...data.saved.map((p) => 's:' + p.name)];
  const save = () => {
    // Android reads the rules without this page, so each one carries its own curve.
    data.rules = data.auto
      .map(({ kind, app, room, eq }) => ({ kind, app, room, curve: (eq && presetCurve(eq)) || null }))
      .filter((r) => r.room !== null || r.curve);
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
  if (!allPresets().includes(data.preset)) data.preset = 'f0';
  const usable = () => state.connected && state.controlsReady && !busy;
  const modeName = { normal: t.normal, transparencia: t.trans, anc: t.anc };
  const db = (n) => Number(n.toFixed(5)).toLocaleString(document.documentElement.lang, { minimumFractionDigits: 2, maximumFractionDigits: 5 });

  // One button per area instead of folded sections.
  let tab = 'anc';
  const tabButtons = [
    ['anc', 'ANC'],
    ['trans', t.trans],
    ['eq', tx('Equalização', 'Equalizer')],
    ['profiles', tx('Perfis', 'Profiles')],
  ].map(([key, name]) => {
    const b = btn(el('tabs'), name, () => openTab(key));
    b.dataset.tab = key;
    b.setAttribute('role', 'tab');
    return b;
  });
  el('transGain').append(document.querySelector('.gain-row[data-kind=trans]'));
  function openTab(key) {
    if (tab === 'eq' && key !== 'eq') leaveEq();
    tab = key;
    for (const b of tabButtons) b.setAttribute('aria-selected', String(b.dataset.tab === key));
    for (const panel of document.querySelectorAll('.tab')) panel.hidden = panel.id !== 'tab-' + key;
    const home = { anc: 'ancGain', trans: 'transGain' }[key];
    if (home) el(home).append(el('gainActions'));
    if (key === 'eq') draw();
    if (key === 'anc') window.kubaMic(last);
  }

  // Modes in the order the user taps them. The same list feeds the widget, the panel and the quick button.
  const cycleBox = document.querySelector('[data-modes]').parentElement;
  label(cycleBox, tx('Sequência: toque para tirar ou pôr no fim da fila.', 'Cycle: tap to remove or to add at the end.'));
  const cycleRow = row(cycleBox);
  cycleRow.id = 'modeCycle';
  const cycleChips = modeKeys.map((m) => {
    const b = btn(cycleRow, '', () => {
      if (data.cycle.includes(m)) {
        if (data.cycle.length === 2) return message(tx('Deixe pelo menos dois modos.', 'Keep at least two modes.'));
        data.cycle = data.cycle.filter((x) => x !== m);
      } else data.cycle = [...data.cycle, m];
      if (save()) dispatch('auto');
      showGains();
    });
    b.dataset.cycle = m;
    return b;
  });
  const nextMode = () => data.cycle[(data.cycle.indexOf(state.mode) + 1) % data.cycle.length];
  const cycleGo = btn(cycleBox, '', () => dispatch('mode', nextMode()));
  cycleGo.id = 'cycleGo';

  const gains = el('gainBank');
  title(gains, tx('Perfis', 'Profiles'));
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
  const saveRoom = btn(roomActions, tx('Guardar o que está ligado', 'Save what is active'), () => {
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
      'Guarda modo, ganhos dos dois lados e EQ. Aparece no widget e nas notificações.',
      'Keeps mode, gains for both sides and EQ. It appears in the widget and in notifications.',
    ),
  );
  title(gains, tx('Histórico de ganhos', 'Gain history'));
  const comparison = label(gains, '');
  const history = row(gains);
  history.id = 'gainHistory';
  const print = (p) => (pair(p) ? p.map(db).join(' / ') + ' dB' : '—');
  const printSides = (p) => (p[0] === p[1] ? db(p[0]) : p.map(db).join(' | ')) + ' dB';
  function showGains() {
    readFilters.disabled = !usable();
    cycleChips.forEach((b) => {
      const at = data.cycle.indexOf(b.dataset.cycle);
      b.textContent = (at < 0 ? '' : at + 1 + '. ') + modeName[b.dataset.cycle];
      b.classList.toggle('gold', at >= 0);
      b.setAttribute('aria-pressed', String(at >= 0));
    });
    cycleGo.textContent = tx('Ir para ', 'Go to ') + modeName[nextMode()];
    cycleGo.disabled = !usable();
    roomButtons.forEach((b, i) => b.classList.toggle('gold', i === room));
    comparison.textContent =
      tx('No fone: ', 'On earbuds: ') + print([state.gains.anc, state.gains.trans]) + tx('. A aplicar: ', '. To apply: ') + print(pending());
    const r = data.rooms[room];
    roomInfo.textContent = r
      ? [
          r.mode ? modeName[r.mode] : tx('Modo atual', 'Current mode'),
          'ANC ' + printSides(r.gains.anc),
          'Transp. ' + printSides(r.gains.trans),
          r.eq ? 'EQ ' + r.eq.l.length + tx(' bandas', ' bands') : tx('EQ desligado', 'EQ off'),
        ].join(', ')
      : tx('Perfil vazio. Ajuste o fone e guarde.', 'Empty profile. Adjust the earbuds and save.');
    saveRoom.disabled = !usable() || !currentRoom();
    useRoom.disabled = !usable() || !r;
    history.replaceChildren();
    data.history.forEach((p, i) => {
      btn(history, '#' + (i + 1) + '  ' + print(p), () => stagePair(p)).disabled = !usable();
    });
    showSides();
    showFinder();
    payOwed();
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

  // Each side on its own, inside the area of its mode.
  const sideFields = [];
  const sideButtons = [
    ['anc', 3, 'ancSides'],
    ['trans', 0, 'transSides'],
  ].map(([kind, max, id]) => {
    const box = el(id);
    title(box, tx('Ganho por lado', 'Gain per side'));
    const line = row(box);
    const own = [tx('Esquerdo', 'Left'), tx('Direito', 'Right')].map((side, i) => {
      const input = field(line, side, -30, max);
      input.placeholder = side;
      input.oninput = () => {
        input.dataset.edited = '1';
      };
      return { field: input, kind, i };
    });
    sideFields.push(...own);
    const go = btn(line, tx('Aplicar', 'Apply'), () => {
      const value = own.map(({ field: f }) => (f.value ? f.valueAsNumber : NaN));
      if (!value.every((v) => number(v, -30, max))) return message(t.gain);
      if (!window.keepGains()) return;
      for (const { field: f } of own) delete f.dataset.edited;
      dispatch('apply', { [kind]: value });
    });
    go.dataset.sides = kind;
    label(box, tx('Aceita até 5 casas decimais. Confirme no ouvido qual lado muda.', 'Up to 5 decimal places. Confirm by ear which side changes.'));
    return go;
  });
  function showSides() {
    for (const b of sideButtons) b.disabled = !usable();
    for (const { field: f, kind, i } of sideFields) {
      f.disabled = !usable();
      if (!state.connected) delete f.dataset.edited;
      if (!f.dataset.edited) f.value = state.sides?.[kind]?.[i] ?? '';
    }
  }

  // Sweeps the ANC gain while the user listens for the best point.
  const finder = el('finder');
  title(finder, tx('Achar o melhor ganho (experimental)', 'Find the best gain (experimental)'));
  label(
    finder,
    tx(
      'Fique perto do ruído, como um ventilador. O ganho anda sozinho. Toque em Parar aqui quando o ruído sumir mais.',
      'Stay near the noise, such as a fan. The gain moves on its own. Tap Stop here when the noise fades most.',
    ),
  );
  const finderRow = row(finder);
  const sweep = [
    [tx('De', 'From'), -24, -30, 3],
    [tx('Até', 'To'), -12, -30, 3],
    [tx('Passo', 'Step'), 0.5, 0.00001, 6],
  ].map(([name, value, min, max]) => {
    const box = make('label', finderRow, name, 'small-field');
    const f = field(box, name, min, max);
    f.value = value;
    return f;
  });
  const finderValue = make('output', finder, '', 'big-value');
  const finderActions = row(finder);
  let found = null,
    finderHome = null,
    finderTimer = null,
    owed = null;
  const sendTemporary = (v) => dispatch('apply', { anc: v, temp: true });
  // Gain on the earbuds before a test, one value when both sides are equal.
  const ancNow = () => {
    const [l, r] = state.sides?.anc ?? [];
    return l === undefined ? null : l === r ? l : [l, r];
  };
  // Puts the gain back at once, or as soon as the earbuds and the screen are free.
  function giveBack(v) {
    owed = v;
    payOwed();
  }
  function payOwed() {
    if (!state.connected) owed = null;
    if (owed === null || !usable() || document.hidden) return;
    const v = owed;
    owed = null;
    sendTemporary(v);
  }
  function sweepStep() {
    const [from, to, by] = sweep.map((f) => f.valueAsNumber);
    if (!usable()) return;
    const next = Number((found === null ? from : found + (to > from ? by : -by)).toFixed(5));
    if (to > from ? next > to : next < to) return endSweep(true);
    found = next;
    sendTemporary(found);
    showFinder();
  }
  function endSweep(keep) {
    clearInterval(finderTimer);
    finderTimer = null;
    if (!keep) {
      if (finderHome !== null) giveBack(finderHome);
      found = finderHome = null;
    }
    showFinder();
  }
  const finderGo = btn(finderActions, '', () => {
    if (finderTimer) return endSweep(true);
    const [from, to, by] = sweep.map((f) => f.valueAsNumber);
    if (!number(from, -30, 3) || !number(to, -30, 3) || from === to || !(by > 0)) return message(t.gain);
    if (!window.keepGains()) return;
    finderHome ??= ancNow();
    found = null;
    finderTimer = setInterval(sweepStep, 1800);
    sweepStep();
  });
  finderGo.id = 'finderGo';
  const nudge = (way) => {
    if (found === null || !usable()) return;
    if (!(sweep[2].valueAsNumber > 0)) return message(t.gain);
    found = Math.max(-30, Math.min(3, Number((found + way * sweep[2].valueAsNumber).toFixed(5))));
    sendTemporary(found);
    showFinder();
  };
  const finderLess = stepper(finderActions, '−', tx('Menos ganho', 'Less gain'), () => nudge(-1));
  const finderMore = stepper(finderActions, '+', tx('Mais ganho', 'More gain'), () => nudge(1));
  const finderKeep = btn(finderActions, tx('Ficar com este', 'Keep this one'), () => {
    dispatch('apply', { anc: found });
    found = finderHome = null;
    showFinder();
  });
  const finderCancel = btn(finderActions, tx('Cancelar', 'Cancel'), () => endSweep(false));
  function showFinder() {
    const running = Boolean(finderTimer);
    if (!state.connected && (running || found !== null)) return endSweep(false);
    for (const f of sweep) f.disabled = running;
    finderGo.textContent = running ? tx('Parar aqui', 'Stop here') : tx('Começar', 'Start');
    finderGo.classList.toggle('gold', running);
    finderGo.disabled = !running && !usable();
    finderLess.disabled = finderMore.disabled = finderKeep.disabled = running || found === null || !usable();
    finderCancel.disabled = !running && found === null;
    finderValue.textContent = found === null ? '' : db(found) + ' dB';
  }

  // Automatic profiles: by kind of sound or by app. The gain profile and the EQ are separate choices.
  const autoBox = el('autoProfile');
  title(autoBox, tx('Perfil automático', 'Automatic profile'));
  label(
    autoBox,
    tx(
      'Quando o som começar, o app troca o perfil de ganhos, o EQ ou os dois. Quando parar, volta ao que estava.',
      'When the sound starts, the app switches the gain profile, the EQ, or both. When it stops, the previous setup returns.',
    ),
  );
  const ruleList = make('div', autoBox);
  ruleList.id = 'autoRules';
  const appRow = row(autoBox);
  let apps = null;
  const appPick = choice(appRow, tx('Aplicativo', 'App'), [['', tx('Escolher aplicativo', 'Choose app')]], (app) => {
    const found = apps.find((a) => a.app === app);
    appPick.value = '';
    if (!found || data.auto.length >= 23 || data.auto.some((r) => r.app === app)) return;
    data.auto.push({ app, name: found.name.slice(0, 40), room: null, eq: '' });
    save();
    showRules();
  });
  appPick.id = 'appPick';
  appPick.onpointerdown = appPick.onfocus = () => {
    if (apps) return;
    try {
      apps = JSON.parse(window.KubaNative?.apps?.() || '[]');
    } catch {
      apps = [];
    }
    for (const a of apps) make('option', appPick, a.name).value = a.app;
  };
  const accessBox = make('div', autoBox);
  label(
    accessBox,
    tx(
      'Para saber qual aplicativo está tocando, o Android pede o acesso a notificações. O app não lê nenhuma. Se o Android bloquear, abra as informações do Kuba Audio e permita configurações restritas.',
      'To know which app is playing, Android asks for notification access. This app reads none. If Android blocks it, open Kuba Audio app info and allow restricted settings.',
    ),
  );
  btn(accessBox, tx('Permitir acesso', 'Allow access'), () => dispatch('media-access')).id = 'mediaAccess';
  function showRules() {
    ruleList.replaceChildren();
    const kindName = { call: tx('Chamada', 'Call'), game: tx('Jogo', 'Game'), media: tx('Música e vídeo', 'Music and video') };
    for (const rule of data.auto) {
      const name = rule.kind ? kindName[rule.kind] : rule.name;
      const box = make('div', ruleList, null, 'rule');
      box.dataset.rule = rule.kind || rule.app;
      make('b', box, name);
      const line = row(box);
      const changed = () => {
        if (!save()) return;
        if (rule.eq && !live) dispatch('eq-apply', data.curve);
        dispatch('auto');
      };
      const rooms = [['', tx('Ganhos: não trocar', 'Gains: keep')], ...roomNames.map((n, i) => [String(i), n])];
      choice(line, name + tx(', ganhos', ', gains'), rooms, (v) => {
        rule.room = v === '' ? null : +v;
        changed();
      }).value = rule.room ?? '';
      const eqs = [['', tx('EQ: não trocar', 'EQ: keep')], ...allPresets().map((k) => [k, 'EQ ' + presetName(k)])];
      choice(line, name + ', EQ', eqs, (v) => {
        rule.eq = v;
        changed();
      }).value = rule.eq;
      if (rule.app)
        btn(line, tx('Tirar', 'Remove'), () => {
          data.auto = data.auto.filter((r) => r !== rule);
          save();
          dispatch('auto');
          showRules();
        });
    }
  }

  const experimental = el('experimental');
  el('experimentalButton').textContent = 'Experimental';
  experimental.ontoggle = () => plot();
  const filters = el('ancBank');
  title(filters, tx('Curvas de ANC no fone (em testes)', 'Earbud ANC curves (in testing)'));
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
  delta.setAttribute('aria-label', tx('Mudança em dB', 'Change in dB'));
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
    if (!curves || !experimental.open) return;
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
    rangeFill(delta);
    select.value = String(point);
    const base = original[point * 50];
    detail.textContent =
      'f/Fs ' +
      (1e-6 * Math.pow(500000, point / 10)).toFixed(7) +
      ' · ' +
      base.toFixed(2) +
      ' → ' +
      (base + values[point]).toFixed(2) +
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
  title(eq, tx('Equalizador musical', 'Music EQ'));
  const power = btn(eq, '', () => {
    if (live) dispatch('eq-off');
    else dispatch('eq-apply', data.curve);
  });
  power.id = 'eqPower';
  const status = label(eq, '');
  status.id = 'eqStatus';
  const presetRow = row(eq);
  presetRow.id = 'eqPresets';
  const twoPlaces = (v) => Math.max(-12, Math.min(12, Math.round(v * 100) / 100)) + 0;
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
      : layouts[n].map((hz) => twoPlaces(interpolate(layouts[values.length], values, hz)));
  const resizeCurve = (c, n) => ({ l: resize(c.l, n), r: resize(c.r, n), bal: c.bal });
  let ear = 'both',
    band = 5,
    pointer = null,
    live = false,
    sent = '',
    unlocked = false,
    full = false,
    dismissed = false;
  const undo = [],
    redo = [];
  const shown = (c) => (ear === 'r' ? c.r : c.l);
  function activeCurve() {
    return live ? copyCurve(data.curve) : null;
  }
  function mark() {
    undo.push([data.preset, copyCurve(data.curve)]);
    if (undo.length > 100) undo.shift();
    redo.length = 0;
  }
  // A slider sends many values. [sliding] keeps them in one undo step until it is released.
  let sliding = false;
  const release = () => {
    sliding = false;
  };
  function replace(c, slide = false) {
    if (!good(c) || same(c, data.curve)) return;
    if (!slide || !sliding) mark();
    sliding = slide;
    data.curve = copyCurve(c);
    save();
    draw();
  }
  // Changes only the selected side.
  function edit(change) {
    const c = copyCurve(data.curve);
    if (ear !== 'r') c.l = change(c.l).map(twoPlaces);
    if (ear !== 'l') c.r = change(c.r).map(twoPlaces);
    return c;
  }
  const setBand = (v, slide) => replace(edit((b) => b.map((x, i) => (i === band ? v : x))), slide);
  const addToBand = (by) => replace(edit((b) => b.map((x, i) => (i === band ? x + by : x))));
  function move(from, to) {
    if (!from.length) return;
    to.push([data.preset, copyCurve(data.curve)]);
    [data.preset, data.curve] = from.pop();
    save();
    draw();
  }
  function choosePreset(key, curve = presetCurve(key)) {
    // The originals follow the number of bands in use. A curve made by the user keeps its own.
    const c = key[0] === 'f' && !data.custom[key] ? resizeCurve(curve, data.curve.l.length) : curve;
    const next = ear === 'both' ? c : edit((b) => resize(ear === 'r' ? c.r : c.l, b.length));
    mark();
    data.preset = key;
    data.curve = copyCurve(next);
    save();
    draw();
  }
  const presetButtons = presets.map((_, i) => btn(presetRow, presetNames[i], () => choosePreset('f' + i)));
  const shape = row(eq);
  const count = choice(
    shape,
    tx('Quantidade de bandas', 'Number of bands'),
    Object.keys(layouts).map((n) => [n, n + tx(' bandas', ' bands')]),
    (n) => replace(resizeCurve(data.curve, +n)),
  );
  count.id = 'eqBands';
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

  // Chart and band controls stay together, so the same block fills the screen in landscape.
  const stage = make('div', eq);
  stage.id = 'eqStage';
  const stageTop = row(stage);
  const lock = check(stageTop, tx('Desenhar com o dedo', 'Draw with a finger'), (on) => {
    unlocked = on;
    draw();
  });
  lock.id = 'eqUnlock';
  const fullButton = btn(stageTop, '', () => setFull(!full, true));
  fullButton.id = 'eqFull';
  const graph = make('canvas', stage);
  graph.id = 'musicChart';
  graph.setAttribute('aria-label', tx('Curva do equalizador em dB', 'Equalizer curve in dB'));
  const freqName = (hz) =>
    hz >= 1000 ? +(hz / 1000).toFixed(2) + 'k' : String(hz === 31.25 ? 31 : hz === 62.5 ? 62 : hz);
  const controlsBox = make('div', stage, null, 'eqControls');
  const goBand = (by) => {
    band = Math.max(0, Math.min(data.curve.l.length - 1, band + by));
    draw();
  };
  const bandRow = make('div', controlsBox, null, 'stepRow');
  stepper(bandRow, '‹', tx('Frequência anterior', 'Previous frequency'), () => goBand(-1)).id = 'bandBack';
  const pick = choice(bandRow, tx('Frequência', 'Frequency'), [], (v) => {
    band = +v;
    draw();
  });
  pick.id = 'eqBand';
  stepper(bandRow, '›', tx('Próxima frequência', 'Next frequency'), () => goBand(1)).id = 'bandNext';
  const valueRow = make('div', controlsBox, null, 'stepRow');
  let jump = 0.5;
  stepper(valueRow, '−', tx('Menos dB', 'Less dB'), () => addToBand(-jump)).id = 'gainLess';
  const exact = field(valueRow, 'dB', -12, 12);
  exact.id = 'eqValue';
  exact.onchange = () => {
    if (number(exact.valueAsNumber, -12, 12)) setBand(exact.valueAsNumber);
    draw();
  };
  stepper(valueRow, '+', tx('Mais dB', 'More dB'), () => addToBand(jump)).id = 'gainMore';
  const slider = make('input', controlsBox);
  slider.id = 'eqSlider';
  Object.assign(slider, { type: 'range', min: -12, max: 12, step: 0.1 });
  slider.setAttribute('aria-label', 'dB');
  slider.oninput = () => setBand(slider.valueAsNumber, true);
  slider.onchange = release;
  const wideRow = make('div', controlsBox, null, 'mixRow');
  choice(
    wideRow,
    tx('Tamanho do passo', 'Step size'),
    [0.01, 0.1, 0.5, 1].map((n) => [n, tx('Passo ', 'Step ') + n.toLocaleString(document.documentElement.lang) + ' dB']),
    (v) => {
      jump = +v;
    },
  ).value = '0.5';
  stepper(wideRow, tx('Tudo −', 'All −'), tx('Baixar todas as bandas', 'Lower every band'), () =>
    replace(edit((b) => b.map((x) => x - jump))),
  ).id = 'allLess';
  stepper(wideRow, tx('Tudo +', 'All +'), tx('Subir todas as bandas', 'Raise every band'), () =>
    replace(edit((b) => b.map((x) => x + jump))),
  ).id = 'allMore';

  const steps = row(eq);
  const back = btn(steps, tx('Desfazer', 'Undo'), () => move(undo, redo));
  const forward = btn(steps, tx('Refazer', 'Redo'), () => move(redo, undo));
  const keep = btn(steps, '', () => {
    const name = presetName(data.preset);
    if (data.preset[0] === 'f') data.custom[data.preset] = copyCurve(data.curve);
    else data.saved.find((p) => 's:' + p.name === data.preset).curve = copyCurve(data.curve);
    if (save()) message(tx('Gravado em ', 'Saved to ') + name + '.');
    dispatch('auto');
    draw();
  });
  keep.id = 'eqKeep';
  const factory = btn(steps, '', () => {
    const key = data.preset;
    delete data.custom[key];
    choosePreset(key, original(key));
    dispatch('auto');
  });
  factory.id = 'eqFactory';

  const balanceRow = make('div', eq, null, 'stepRow balance');
  const setBalance = (v, slide) => replace({ ...copyCurve(data.curve), bal: twoPlaces(v) }, slide);
  make('span', balanceRow, tx('Balanço', 'Balance'));
  stepper(balanceRow, tx('E', 'L'), tx('Mais para a esquerda', 'More to the left'), () => setBalance(data.curve.bal - 0.5));
  const balance = make('input', balanceRow);
  Object.assign(balance, { id: 'eqBalance', type: 'range', min: -12, max: 12, step: 0.5 });
  balance.setAttribute('aria-label', tx('Balanço', 'Balance'));
  balance.oninput = () => setBalance(balance.valueAsNumber, true);
  balance.onchange = release;
  stepper(balanceRow, tx('D', 'R'), tx('Mais para a direita', 'More to the right'), () => setBalance(data.curve.bal + 0.5));
  const balanceInfo = make('output', balanceRow);

  const rangeFill = (input) => {
    const at = ((input.valueAsNumber - input.min) * 100) / (input.max - input.min);
    input.style.setProperty('--at', at + '%');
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
  function sync() {
    const curve = JSON.stringify(data.curve);
    if (!live || curve === sent) return;
    sent = curve;
    dispatch('eq-apply', data.curve);
  }
  const baseAt = (hz) => (data.base ? interpolate(layouts[31], data.base, hz) : 0);
  function draw() {
    sync();
    const slot = data.curve,
      n = slot.l.length,
      hz = layouts[n],
      b = shown(slot);
    if (pick.options.length !== n) {
      pick.replaceChildren();
      hz.forEach((f, i) => {
        make('option', pick, freqName(f) + ' Hz').value = i;
      });
    }
    band = Math.min(band, n - 1);
    ears.forEach((v) => v.classList.toggle('gold', v.dataset.ear === ear));
    presetButtons.forEach((v, i) => {
      v.classList.toggle('gold', data.preset === 'f' + i);
      v.textContent = presetNames[i] + (data.custom['f' + i] ? ' *' : '');
    });
    count.value = String(n);
    back.disabled = !undo.length;
    forward.disabled = !redo.length;
    const name = presetName(data.preset);
    keep.textContent = tx('Gravar em ', 'Save to ') + name;
    keep.disabled = same(presetCurve(data.preset), slot);
    factory.textContent =
      data.preset[0] === 'f' ? tx('Padrão de ', 'Original ') + name : tx('Voltar ao salvo', 'Back to saved');
    pick.value = String(band);
    slider.value = b[band];
    rangeFill(slider);
    if (document.activeElement !== exact) exact.value = b[band];
    balance.value = slot.bal;
    rangeFill(balance);
    balanceInfo.textContent = slot.bal
      ? (slot.bal > 0 ? tx('D +', 'R +') : tx('E +', 'L +')) + Math.abs(slot.bal) + ' dB'
      : tx('Centro', 'Centre');
    graph.style.touchAction = unlocked ? 'none' : 'pan-y';
    fullButton.textContent = full ? tx('Fechar', 'Close') : tx('Virar e ampliar', 'Rotate and enlarge');
    listPresets();
    if (tab !== 'eq') return;
    const { c, w, h } = canvas(graph);
    const x = (i) => 27 + ((w - 46) * i) / (n - 1),
      y = (v) => 15 + ((12 - Math.max(-12, Math.min(12, v))) * (h - 44)) / 24;
    for (const g of [-12, -6, 0, 6, 12]) {
      c.fillStyle = '#aaa493';
      c.fillText(g, 11, y(g) + 3);
      c.strokeStyle = g ? '#39342b' : '#716951';
      c.lineWidth = 1;
      c.beginPath();
      c.moveTo(26, y(g));
      c.lineTo(w - 12, y(g));
      c.stroke();
    }
    c.strokeStyle = '#4a4433';
    c.beginPath();
    c.moveTo(x(band), y(12));
    c.lineTo(x(band), y(-12));
    c.stroke();
    const base = hz.map(baseAt);
    const lines = [[base, '#aaa493', [5, 4]]];
    if (ear !== 'both') lines.push([(ear === 'l' ? slot.r : slot.l).map((g, i) => g + base[i]), '#6f684f', []]);
    lines.push([b.map((g, i) => g + base[i]), '#f1c84b', []]);
    for (const [values, colour, dash] of lines) {
      c.strokeStyle = colour;
      c.lineWidth = 2;
      c.setLineDash(dash);
      c.beginPath();
      values.forEach((g, i) => c.lineTo(x(i), y(g)));
      c.stroke();
    }
    c.setLineDash([]);
    const every = n === 31 ? (w < 600 ? 3 : w < 1000 ? 2 : 1) : n === 15 && w < 600 ? 2 : 1,
      first = every === 3 ? 2 : 0;
    b.forEach((g, i) => {
      c.fillStyle = i === band ? 'white' : '#f1c84b';
      c.beginPath();
      c.arc(x(i), y(g + base[i]), i === band ? 6 : n === 31 ? 2.4 : 3.4, 0, Math.PI * 2);
      c.fill();
      if (i % every === first) c.fillText(freqName(hz[i]), x(i), h - 9);
    });
  }
  graph.onpointerdown = (e) => {
    if (pointer !== null) return;
    const r = graph.getBoundingClientRect(),
      lastBand = data.curve.l.length - 1;
    band = Math.min(lastBand, Math.max(0, Math.round(((e.clientX - r.left - 27) * lastBand) / (r.width - 46))));
    // Locked: a touch only selects the frequency, so scrolling the page never changes the sound.
    if (!unlocked) return draw();
    pointer = e.pointerId;
    graph.setPointerCapture(pointer);
    mark();
    graph.onpointermove(e);
  };
  graph.onpointermove = (e) => {
    if (pointer !== e.pointerId) return;
    const r = graph.getBoundingClientRect();
    const v = 12 - ((e.clientY - r.top - 15) * 24) / (r.height - 44) - baseAt(layouts[data.curve.l.length][band]);
    data.curve = edit((b) => b.map((g, i) => (i === band ? Math.round(v * 10) / 10 : g)));
    draw();
  };
  graph.onlostpointercapture = () => {
    pointer = null;
    save();
  };
  function setFull(on, asked) {
    full = on;
    if (asked) {
      dismissed = !on;
      dispatch('landscape', on);
    }
    document.body.classList.toggle('eqFull', on);
    draw();
  }
  window.kubaBack = () => setFull(false, true);
  // Turning the phone by hand opens the large chart too.
  window.addEventListener('resize', () => {
    const wide = window.innerWidth > window.innerHeight && window.innerHeight <= 520;
    if (!wide) dismissed = false;
    if (tab === 'eq' && wide && !full && !dismissed) setFull(true, false);
    else draw();
  });
  window.matchMedia('(orientation: portrait)').addEventListener('change', (e) => {
    if (e.matches && full) setFull(false, true);
  });
  function leaveEq() {
    if (full) setFull(false, true);
    endTest();
  }
  function showCurve(c) {
    if (good(c)) replace(c);
  }
  label(
    eq,
    tx(
      'Tracejado: som original do Mali 2. Amarelo: como fica com a sua curva.',
      'Dashed: original Mali 2 sound. Gold: the result with your curve.',
    ),
  );

  title(eq, tx('Meus perfis de EQ', 'My EQ profiles'));
  const bank = row(eq),
    name = make('input', bank);
  bank.id = 'eqBank';
  name.placeholder = tx('Nome do perfil', 'Profile name');
  name.maxLength = 32;
  const store = btn(bank, tx('Salvar como novo', 'Save as new'), () => {
    const key = name.value.trim();
    if (!key) return;
    const rest = data.saved.filter((p) => p.name !== key);
    if (rest.length >= 32) return message(tx('Limite de 32 perfis', '32 profile limit'));
    data.saved = [...rest, { name: key, curve: copyCurve(data.curve) }];
    data.preset = 's:' + key;
    name.value = '';
    save();
    showRules();
    draw();
  });
  name.oninput = () => {
    store.disabled = !name.value.trim();
  };
  store.disabled = true;
  const transfer = row(eq),
    json = make('input', transfer);
  transfer.id = 'eqTransfer';
  json.placeholder = tx('Curva em JSON', 'Curve as JSON');
  json.maxLength = 2048;
  btn(transfer, tx('Exportar', 'Export'), () => {
    const c = data.curve;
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
  const note = label(eq, '');
  const savedList = make('div', eq);
  savedList.id = 'eqSaved';
  let listed = null;
  function listPresets() {
    const now = JSON.stringify([data.preset, data.saved.map((p) => p.name)]);
    if (now === listed) return;
    listed = now;
    savedList.replaceChildren();
    for (const p of data.saved) {
      const line = make('div', savedList, null, 'savedRow');
      const use = btn(line, p.name, () => choosePreset('s:' + p.name));
      use.classList.toggle('gold', data.preset === 's:' + p.name);
      btn(line, tx('Excluir', 'Delete'), () => {
        data.saved = data.saved.filter((x) => x !== p);
        if (data.preset === 's:' + p.name) data.preset = 'f0';
        for (const r of data.auto) if (r.eq === 's:' + p.name) r.eq = '';
        undo.length = redo.length = 0;
        save();
        dispatch('auto');
        showRules();
        draw();
      });
    }
  }

  const baseBox = fold(eq, 'eqBase', tx('Curva medida do Mali 2', 'Measured Mali 2 curve'));
  label(
    baseBox,
    tx(
      'Ainda não há medição publicada do Mali 2, então a base é o som original em 0 dB. Quando tiver a medição da Kuba, cole aqui: uma linha por ponto, frequência e dB.',
      'No Mali 2 measurement has been published, so the base is the original sound at 0 dB. When you have the Kuba measurement, paste it here: one point per line, frequency and dB.',
    ),
  );
  const baseText = make('textarea', baseBox);
  baseText.rows = 4;
  baseText.placeholder = '20 3.1\n1000 0\n20000 -8';
  baseText.setAttribute('aria-label', tx('Medição', 'Measurement'));
  const baseRow = row(baseBox);
  btn(baseRow, tx('Usar como base', 'Use as base'), () => {
    const points = baseText.value
      .split('\n')
      .map((line) => line.trim().split(/[\s;,]+/).map(Number))
      .filter((p) => p.length >= 2 && p[0] >= 10 && p[0] <= 24000 && Number.isFinite(p[1]))
      .sort((a, b) => a[0] - b[0]);
    if (points.length < 10 || points[0][0] > 100 || points.at(-1)[0] < 8000)
      return message(tx('Cole pelo menos 10 pontos, de 100 Hz ou menos até 8 kHz ou mais.', 'Paste at least 10 points, from 100 Hz or lower to 8 kHz or higher.'));
    const at = (hz) => interpolate(points.map((p) => p[0]), points.map((p) => p[1]), hz);
    data.base = layouts[31].map((hz) => Math.round((at(hz) - at(1000)) * 100) / 100);
    save();
    draw();
  });
  btn(baseRow, tx('Voltar a 0 dB', 'Back to 0 dB'), () => {
    data.base = null;
    save();
    draw();
  });

  // Hearing test. Reference: ISO 226 free-field threshold, relative to 1 kHz. Half of the difference is applied.
  const testHz = [125, 250, 500, 1000, 2000, 4000, 8000];
  const threshold = [22.1, 11.4, 4.4, 2.4, -1.3, -5.4, 12.6];
  const fromHearing = (heard, n) => {
    const base = (heard[0][3] + heard[1][3]) / 2;
    const [l, r] = heard.map((levels) => {
      const fix = levels.map((v, i) => Math.max(-6, Math.min(6, (v - base - (threshold[i] - threshold[3])) / 2)));
      return layouts[n].map((hz) => twoPlaces(Math.round(interpolate(testHz, fix, hz) * 2) / 2));
    });
    return { l, r, bal: 0 };
  };
  const hearing = fold(eq, 'hearing', tx('Criar curva pelo ouvido', 'Create a curve by ear'));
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
      replace(fromHearing(heard, data.curve.l.length));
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
    power.textContent = live ? tx('Desligar EQ', 'Turn EQ off') : tx('Ligar EQ', 'Turn EQ on');
    power.setAttribute('aria-pressed', String(live));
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
  const mic = el('micTest');
  title(mic, tx('Microfone (experimental)', 'Microphone (experimental)'));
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
    if (d.state === 'level') return followRoom(d.rms);
    if (d.state === 'error' || d.state === 'denied') endRoom(false);
    last = d;
    const taken = d.state === 'recording' || d.state === 'ambient';
    auto.disabled = record.disabled = taken || roomHome !== null;
    play.disabled = ref.disabled = d.state !== 'ready';
    clear.disabled = d.state === 'idle';
    clear.textContent = taken ? tx('Cancelar', 'Cancel') : tx('Apagar', 'Discard');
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
        ? tx(' · diferença ', ' · difference ') + (d.rms - reference.rms).toFixed(1) + ' dB'
        : '');
  };
  window.addEventListener('resize', () => window.kubaMic(last));

  // Adaptive gain: the phone's microphone hears the room and the ANC gain follows it.
  title(mic, tx('Ganho pelo ambiente (experimental)', 'Gain from the room (experimental)'));
  label(
    mic,
    tx(
      'O microfone do celular mede o ambiente e o app ajusta o ganho do ANC entre os dois limites. Deixe o celular fora do bolso e a tela aberta. O som de dentro do ouvido não é medido: o fone não entrega esse microfone.',
      'The phone microphone measures the room and the app moves the ANC gain between the two limits. Keep the phone out of your pocket and the screen open. Sound inside the ear is not measured: the earbuds do not provide that microphone.',
    ),
  );
  const roomLimits = row(mic);
  const [quietGain, loudGain] = [
    [tx('Ambiente quieto', 'Quiet room'), -24],
    [tx('Ambiente alto', 'Loud room'), -15],
  ].map(([name, value]) => {
    const box = make('label', roomLimits, name, 'small-field');
    const f = field(box, name + ' dB', -30, 3);
    f.value = value;
    return f;
  });
  let roomLevel = null,
    roomHome = null,
    roomGain = null,
    roomAt = 0;
  const roomGo = btn(row(mic), '', () => {
    if (roomHome !== null) return endRoom();
    if (![quietGain, loudGain].every((f) => number(f.valueAsNumber, -30, 3))) return message(t.gain);
    if (!usable() || ancNow() === null || !window.keepGains()) return;
    roomHome = ancNow();
    roomGain = state.gains.anc;
    roomLevel = null;
    dispatch('mic-level');
    showRoom();
  });
  roomGo.id = 'roomGo';
  const roomInfoLine = label(mic, '');
  function endRoom(listening = true) {
    if (roomHome === null) return;
    const back = roomHome;
    roomHome = null;
    if (listening) dispatch('mic-clear');
    giveBack(back);
    showRoom();
  }
  function showRoom() {
    roomGo.textContent = roomHome === null ? tx('Ajustar pelo ambiente', 'Follow the room') : tx('Parar', 'Stop');
    roomGo.classList.toggle('gold', roomHome !== null);
    auto.disabled = record.disabled = roomHome !== null || last?.state === 'recording' || last?.state === 'ambient';
    if (roomHome === null) roomInfoLine.textContent = '';
    else if (roomLevel === null) roomInfoLine.textContent = tx('Ouvindo…', 'Listening…');
    else roomInfoLine.textContent = tx('Ambiente ', 'Room ') + roomLevel.toFixed(0) + ' dBFS. ANC ' + db(roomGain) + ' dB';
  }
  function followRoom(rms) {
    if (roomHome === null) return;
    if (!state.connected) return endRoom();
    if (!Number.isFinite(rms)) return;
    roomLevel = roomLevel === null ? rms : roomLevel * 0.7 + rms * 0.3;
    const at = Math.max(0, Math.min(1, (roomLevel + 60) / 35));
    const next = Math.round((quietGain.valueAsNumber + (loudGain.valueAsNumber - quietGain.valueAsNumber) * at) * 2) / 2;
    if (Math.abs(next - roomGain) >= 1 && usable() && Date.now() - roomAt >= 3000) {
      roomAt = Date.now();
      roomGain = next;
      sendTemporary(next);
    }
    showRoom();
  }
  showRoom();
  window.kubaMic({ state: 'idle' });
  document.addEventListener('visibilitychange', () => {
    if (!document.hidden) return payOwed();
    if (finderTimer) endSweep(true);
    endRoom(false);
  });

  const fullCheck = el('fullCheck');
  label(
    fullCheck,
    tx(
      'Confere celular, conexão, ganhos, filtros e modos, e compara com a unidade de referência. Leva alguns segundos e troca de modo durante o teste.',
      'Checks phone, connection, gains, filters and modes, and compares them with the reference unit. It takes a few seconds and switches modes during the test.',
    ),
  );
  const checkRow = row(fullCheck);
  const runCheck = btn(checkRow, tx('Diagnóstico completo', 'Full diagnostics'), () => {
    runCheck.disabled = true;
    setTimeout(() => {
      runCheck.disabled = false;
    }, 4000);
    dispatch('diagnose');
  });
  runCheck.id = 'runCheck';
  let report = null;
  const issue = (kind, heading) => {
    const setup = { mode: state.mode, gains: state.sides, eq: data.curve.l.some(Boolean) || data.curve.r.some(Boolean) ? data.curve : null };
    const body = [
      tx('Escreva aqui o que aconteceu ou o que esta configuração melhora:', 'Describe what happened or what this setup improves:'),
      '',
      '',
      ...(report && kind === 'report' ? ['```', report.text, '```'] : []),
      '```json',
      JSON.stringify(setup),
      '```',
    ].join('\n');
    dispatch('issue', { title: heading, body });
  };
  const sendReport = btn(checkRow, tx('Enviar como problema', 'Send as a problem'), () =>
    issue('report', tx('[Problema] ', '[Problem] ') + 'Mali 2'),
  );
  sendReport.id = 'sendReport';
  sendReport.disabled = true;
  btn(checkRow, tx('Compartilhar minha configuração', 'Share my setup'), () =>
    issue('setup', tx('[Configuração] ', '[Setup] ') + presetName(data.preset)),
  ).id = 'shareSetup';
  label(fullCheck, tx('Abre o GitHub já preenchido. Nada é enviado antes de você revisar e confirmar lá.', 'Opens GitHub already filled in. Nothing is sent before you review and confirm there.'));
  const reportBox = make('pre', fullCheck, '', 'device-result');
  reportBox.hidden = true;
  window.kubaReport = (r) => {
    report = r;
    runCheck.disabled = false;
    sendReport.disabled = false;
    reportBox.hidden = false;
    const summary =
      r.odd || r.failed
        ? tx('Diferenças: ', 'Differences: ') + r.odd + tx('. Falhas: ', '. Failures: ') + r.failed + tx('. Vale enviar.', '. Worth sending.')
        : tx('Tudo igual à referência.', 'Everything matches the reference.');
    reportBox.textContent = summary + '\n\n' + r.text;
  };

  const panelBox = el('panelOptions');
  title(panelBox, tx('Widget e notificações', 'Widget and notifications'));
  const sendPanel = () => dispatch('panel', { show: showPanel.checked, hideIcon: hideIcon.checked });
  const showPanel = check(panelBox, tx('Mostrar controles nas notificações', 'Show controls in notifications'), sendPanel);
  showPanel.id = 'showPanel';
  const hideIcon = check(panelBox, tx('Esconder o ícone no topo da tela', 'Hide the icon at the top of the screen'), sendPanel);
  hideIcon.id = 'hideIcon';
  const panelRow = row(panelBox);
  btn(panelRow, tx('Pôr widget na tela inicial', 'Add home screen widget'), () => dispatch('add-widget')).id = 'addWidget';
  btn(panelRow, tx('Botão das configurações rápidas', 'Quick Settings button'), () => dispatch('add-tile'));
  window.kubaPanel = (p) => {
    showPanel.checked = p.show;
    hideIcon.checked = p.hideIcon;
    accessBox.hidden = p.access;
  };

  const voices = el('voices');
  title(voices, tx('Vozes do fone', 'Earbud voices'));
  label(
    voices,
    tx(
      'Trocar o modo pelo app, widget ou notificação não toca voz. A voz do toque no fone e o volume dela ficam gravados no firmware, e o Mali 2 atual não aceita mudar isso pelo celular.',
      'Switching modes in the app, widget or notification plays no voice. The voice for touches on the earbuds and its volume are stored in the firmware, and the current Mali 2 does not accept changes from the phone.',
    ),
  );

  showRules();
  window.kubaEq({ state: 'off' });
  openTab('anc');
})();
