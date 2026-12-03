import {
  $,
  $$,
  KIND,
  actionLabel,
  api,
  coerce,
  el,
  icon,
  labelOfItem,
  paintValue,
  propsOf,
  readMany,
  readProp,
  runAction,
  runScene,
  seedValues,
  setBrandSub,
  state,
  summaryFor,
  syncStatuses,
  unitFor,
  updateSyncButton,
  valuesOf,
  writable,
  readable,
  writeChoice,
  writePropValue,
  zhLabel,
} from './core.js';
import { HEROES, makeHeroCtx } from './heroes.js';

/* `goHome` lives here because it needs the home renderer; it is re-exported. */
export function goHome(push = true) {
  state.selected = null;
  state.info = null;
  state.heroUsed = null;
  state.heroRefresh = null;
  state.actions = new Map();
  if (push) history.pushState({}, '', location.pathname + location.search);
  renderHome();
}

export function renderHome() {
  state.gen++;
  state.selected = null;
  state.info = null;
  state.heroUsed = null;
  state.heroRefresh = null;
  state.actions = new Map();
  state.cards.clear();
  setBrandSub(homeNameSafe());

  const devices = state.devices;
  const online = devices.filter((device) => device.online !== false).length;
  const rooms = new Map();
  for (const device of devices) {
    const room = device.room || '未分组';
    if (!rooms.has(room)) rooms.set(room, []);
    rooms.get(room).push(device);
  }

  const view = $('#view');
  const head = el(
    'section',
    { class: 'home-head' },
    el(
      'div',
      {},
      el('h1', { class: 'home-title' }, homeNameSafe()),
      el('p', { class: 'home-sub' }, `${devices.length} 台设备 · ${online} 台在线`),
    ),
    el('span', { class: 'home-pill' }, icon('sparkles'), `${state.scenes.length} 个场景`),
  );
  view.replaceChildren(head);

  if (!devices.length) {
    view.append(emptyState('没有找到设备', '请确认 auth.json 已登录，并且账号下有设备。'));
    updateSyncButton();
    return;
  }

  if (state.scenes.length) {
    view.append(
      el(
        'section',
        { class: 'scene-section' },
        el(
          'div',
          { class: 'section-head' },
          el('h2', { class: 'section-title' }, '快捷场景'),
          el('span', { class: 'section-note' }, '一键执行'),
        ),
        renderScenes(),
      ),
    );
  }

  const search = el(
    'label',
    { class: 'search' },
    icon('search'),
    el('input', {
      type: 'search',
      placeholder: '搜索设备、型号或房间',
      autocomplete: 'off',
      value: state.query || '',
      oninput: (event) => {
        state.query = event.target.value;
        applyFilter();
      },
    }),
  );
  view.append(search);

  const roomsBox = el('div');
  for (const [room, items] of rooms) {
    items.sort((a, b) =>
      String(a.name || '').localeCompare(String(b.name || ''), 'zh-CN'),
    );
    const section = el(
      'section',
      { class: 'room' },
      el(
        'div',
        { class: 'room-head' },
        el('h2', { class: 'room-title' }, room),
        el('span', { class: 'room-count' }, `${items.length} 台`),
      ),
    );
    const grid = el('div', { class: 'grid' });
    for (const device of items) grid.append(deviceCard(device));
    section.append(grid);
    roomsBox.append(section);
  }
  view.append(roomsBox);

  applyFilter();
  updateSyncButton();
  syncStatuses();
}

export async function openDevice(device, push = true) {
  if (push) {
    history.pushState(
      { did: device.did },
      '',
      `#device=${encodeURIComponent(device.did)}`,
    );
  }
  const gen = ++state.gen;
  state.selected = device;
  state.info = null;
  state.heroUsed = null;
  state.heroRefresh = null;
  state.actions = new Map();
  setBrandSub(
    [device.room, device.home].filter(Boolean).join(' · ') ||
      (KIND[device.kind] || KIND.generic).label,
  );
  setSyncLabel('刷新');
  renderDetailLoading(device);

  try {
    const info = await api(`/api/devices/${encodeURIComponent(device.did)}`);
    if (gen !== state.gen) return;
    state.info = info;
    state.kind = device.kind || info.kind || 'generic';
    state.props.set(
      device.did,
      new Map((info.properties || []).map((prop) => [prop.name, prop])),
    );
    state.actions = new Map(
      (info.actions || []).map((action) => [action.name, action]),
    );
    seedValues(device.did, info.values);
    renderDetail(device, info, state.kind);

    // Hero properties first so the template comes alive quickly, then the
    // remaining visible (non-advanced) properties to fill the state list.
    const hero = [...(state.heroUsed || [])];
    const rest = (info.properties || [])
      .filter(
        (prop) =>
          readable(prop) && !state.heroUsed.has(prop.name) && !isAdvanced(prop),
      )
      .map((prop) => prop.name)
      .slice(0, 16);
    const stats = await readMany(device, [...hero, ...rest]);
    if (gen !== state.gen) return;
    showRefreshMeta(stats);
  } catch (error) {
    if (gen !== state.gen) return;
    renderDetailError(device, error);
  }
}

function setSyncLabel(text) {
  const label = $('#sync-label');
  if (label) label.textContent = text;
  const button = $('#sync');
  if (button) {
    button.title = text === '刷新' ? '刷新当前设备状态' : '刷新设备状态';
  }
}

function showRefreshMeta(stats) {
  const node = $('#refresh-meta');
  if (!node || !stats) return;
  const parts = [];
  if (stats.requests) parts.push(`${stats.requests} 次请求`);
  if (stats.ms != null) parts.push(`${stats.ms} ms`);
  if (stats.updated < stats.total) parts.push(`更新 ${stats.updated}/${stats.total}`);
  node.textContent = parts.length ? `本次刷新 · ${parts.join(' · ')}` : '';
}

function homeNameSafe() {
  const device = state.devices.find((item) => item.home);
  return (device && device.home) || '我的家';
}

function emptyState(title, text) {
  return el(
    'div',
    { class: 'empty' },
    el('div', { class: 'empty-icon' }, icon('info')),
    el('h2', {}, title),
    el('p', {}, text),
  );
}

function renderScenes() {
  const list = el('div', { class: 'scene-list' });
  for (const scene of state.scenes) {
    list.append(
      el(
        'button',
        { class: 'scene-card', type: 'button', onclick: () => runScene(scene) },
        el('span', { class: 'scene-icon' }, icon('play')),
        el(
          'span',
          {},
          el('span', { class: 'scene-name' }, scene.name || scene.scene_id),
          el('span', { class: 'scene-home' }, '一键执行'),
        ),
      ),
    );
  }
  return list;
}

function deviceCard(device) {
  const meta = KIND[device.kind] || KIND.generic;
  const card = el(
    'button',
    {
      class: `card a-${meta.accent}`,
      type: 'button',
      onclick: () => openDevice(device),
    },
    el('span', { class: 'card-icon' }, icon(meta.icon)),
    el(
      'span',
      { class: 'card-body' },
      el('span', { class: 'card-name' }, device.name || device.did),
      el(
        'span',
        { class: 'card-meta' },
        [device.room, device.online === false ? '离线' : '在线']
          .filter(Boolean)
          .join(' · '),
      ),
      el(
        'span',
        { class: 'card-status', dataset: { cardStatus: '' } },
        summaryFor(device) || meta.blurb,
      ),
    ),
    el('span', {
      class: `card-dot${device.online === false ? '' : ' on'}`,
    }),
  );
  state.cards.set(device.did, card);
  return card;
}

function applyFilter() {
  const query = (state.query || '').trim().toLowerCase();
  let shown = 0;
  for (const device of state.devices) {
    const card = state.cards.get(device.did);
    if (!card) continue;
    const meta = KIND[device.kind] || KIND.generic;
    const hay = [device.name, device.model, device.room, device.home, meta.label]
      .filter(Boolean)
      .join(' ')
      .toLowerCase();
    const match = !query || hay.includes(query);
    card.hidden = !match;
    if (match) shown++;
  }
  for (const section of $$('.room')) {
    section.hidden = ![...section.querySelectorAll('.card')].some((card) => !card.hidden);
  }
  const sub = $('.home-sub');
  if (sub) {
    const online = state.devices.filter((device) => device.online !== false).length;
    sub.textContent = query
      ? `${shown} / ${state.devices.length} 台匹配`
      : `${state.devices.length} 台设备 · ${online} 台在线`;
  }
}

function detailTop(device) {
  const badge =
    device.online === false
      ? el('span', { class: 'badge off' }, '离线')
      : el('span', { class: 'badge' }, '在线');
  return el(
    'div',
    { class: 'detail-top' },
    el(
      'button',
      { class: 'back-btn', type: 'button', title: '返回', onclick: () => goHome() },
      icon('back'),
    ),
    el(
      'div',
      { class: 'detail-title' },
      el('h1', {}, device.name || device.did),
      el(
        'div',
        { class: 'detail-sub' },
        [device.room, device.model].filter(Boolean).join(' · ') ||
          (KIND[device.kind] || KIND.generic).label,
      ),
    ),
    badge,
  );
}

function renderDetailLoading(device) {
  $('#view').replaceChildren(
    el(
      'div',
      { class: 'detail' },
      detailTop(device),
      el(
        'div',
        { class: 'loading' },
        el('div', { class: 'sk tall' }),
        el('div', { class: 'sk' }),
        el('div', { class: 'sk' }),
      ),
    ),
  );
}

function renderDetailError(device, error) {
  $('#view').replaceChildren(
    el(
      'div',
      { class: 'detail' },
      detailTop(device),
      emptyState('读取设备失败', error.message),
    ),
  );
}

function renderDetail(device, info, kind) {
  const ctx = makeHeroCtx(info);
  const hero = (HEROES[kind] || HEROES.generic)(device, info, ctx);
  state.heroUsed = ctx.used;

  const view = $('#view');
  const container = el('div', { class: 'detail' });
  container.append(
    detailTop(device),
    hero,
    el('div', { class: 'refresh-meta', id: 'refresh-meta' }, '正在读取设备状态…'),
  );

  const sections = buildPropertySections(device, info, ctx);
  for (const section of sections) container.append(section);

  const actions = buildActions(device, info, ctx.usedActions);
  if (actions) container.append(actions);

  view.replaceChildren(container);

  for (const [name, value] of valuesOf(device.did)) {
    if (propsOf(device.did).has(name)) paintValue(device.did, name, value);
  }
  if (typeof state.heroRefresh === 'function') state.heroRefresh();
}

function sectionBlock(title, note, content) {
  return el(
    'section',
    { class: 'section' },
    el(
      'div',
      { class: 'section-head' },
      el('h2', { class: 'section-title' }, title),
      note ? el('span', { class: 'section-note' }, note) : null,
    ),
    content,
  );
}

const ADVANCED_PREFIXES = [
  'remote-',
  'customized-',
  'recipe-',
  'offline-',
  'json-',
  'idx-',
  'user-',
  'rec-',
  'set-parameter-',
  'on-or-',
];

/** Command-style properties such as `brightness-add` are not state controls. */
const ADVANCED_SUFFIXES = ['-add', '-dec', '-switch', '-sw', '-toggle'];

const ADVANCED_NAMES = new Set([
  'sn',
  'mac',
  'miid',
  'data-num',
  'button-type',
  'fault-value',
  'longitude-latitude',
  'indoor-pipe-temp',
  'indoor-fan-speed',
  'outdoor-temp',
  'outdoor-pipe-temp',
  'outdoor-exhaust-temp',
  'outdoor-fan-lever',
  'outdoor--current',
  'outdoor-m-voltage',
  'compressor-frequency',
  'fourway-valve-switch',
  'expansion-valve',
  'real-heater-switch',
  'realindoor-fan-lever',
  'elec-count',
  'running-duration',
  'timer',
  'clean',
  'examine',
  'error',
  'iot-temp',
  'temp-ctrl',
  'smart-sleep-ctrl',
  'humidity-range',
  'temperature-humidity',
  'on-duration',
  'off-duration',
  'working-time',
  'surge-power',
  'over-power',
  'power-enable',
  'task-switch',
  'countdown-info',
  'switch-event',
  'appoint-time',
  'appoint-time-left',
  'turn-pot',
  'turn-pot-cfg',
  'food-quanty',
  'preheat-switch',
  'left-time',
  'work-time',
  'work-temp',
  'work-mode',
  'work-status',
  'work-data',
  'disable',
  'time',
  'time-zone',
  'default',
  'light-save',
  'dimming',
  'inteligent-switch',
  'night-switch',
  'remote-switch',
  'fan-percent',
  'target-humidity',
  'switch',
  'on-3',
  'on-4',
  'on-6',
  'status',
  'weight-result',
  'offline-data',
  'json-string',
  'offline-msg-cnt',
  'firmware-version',
  'battery-status',
  'share-user-list',
  'current-time',
  'unit',
  'default-power-on-state',
  'flex-switch',
  'interactive-switch',
  'pilot-switch',
  'switch-toggle',
  'ringtone',
  'on-off',
  'brightness-add',
  'brightness-dec',
  'brightness-switch',
  'colortemperature-add',
  'colortemperature-dec',
  'colortemperature-sw',
]);

const PROP_ORDER = [
  'on',
  'on-2',
  'mode',
  'target-temperature',
  'fan-level',
  'brightness',
  'color-temperature',
  'volume',
  'mute',
  'eco',
  'heater',
  'dryer',
  'sleep-mode',
  'vertical-swing',
  'vertical-angle',
  'indicator-light',
  'delay',
  'off-delay-time',
  'countdown',
  'temperature',
  'relative-humidity',
  'electric-power',
  'power-consumption',
  'voltage',
  'electric-current',
  'fault',
];

function isAdvanced(prop) {
  const name = prop.name;
  if (ADVANCED_PREFIXES.some((prefix) => name.startsWith(prefix))) return true;
  if (ADVANCED_SUFFIXES.some((suffix) => name.endsWith(suffix))) return true;
  if (ADVANCED_NAMES.has(name)) return true;
  if (name === 'mode' && (prop.value_list || []).length > 4) return true;
  return false;
}

function sortProps(list) {
  list.sort((a, b) => {
    const ia = PROP_ORDER.indexOf(a.name);
    const ib = PROP_ORDER.indexOf(b.name);
    if (ia !== ib) return (ia < 0 ? 999 : ia) - (ib < 0 ? 999 : ib);
    return a.name.localeCompare(b.name);
  });
}

function buildPropertySections(device, info, ctx) {
  const groups = { control: [], status: [], advanced: [] };
  for (const prop of info.properties || []) {
    if (ctx.used.has(prop.name)) continue;
    if (isAdvanced(prop)) groups.advanced.push(prop);
    else if (writable(prop)) groups.control.push(prop);
    else if (readable(prop)) groups.status.push(prop);
    else groups.advanced.push(prop);
  }
  sortProps(groups.control);
  sortProps(groups.status);
  sortProps(groups.advanced);

  const sections = [];
  if (groups.control.length) {
    sections.push(
      sectionBlock('控制', `${groups.control.length} 项`, propList(device, groups.control)),
    );
  }
  if (groups.status.length) {
    sections.push(
      sectionBlock('状态', `${groups.status.length} 项`, propList(device, groups.status)),
    );
  }
  const history = buildHistory(device, info);
  if (history) sections.push(history);
  if (groups.advanced.length) {
    sections.push(advancedBlock(device, groups.advanced));
  }
  return sections;
}

function historyProps(info) {
  return (info.properties || [])
    .filter((prop) => readable(prop) && !isAdvanced(prop) && isHistoryNumeric(prop))
    .sort((a, b) => {
      const rank = historyRank(a.name) - historyRank(b.name);
      return rank !== 0 ? rank : a.name.localeCompare(b.name);
    });
}

function isHistoryNumeric(prop) {
  const type = String(prop.type || '').toLowerCase();
  if (!['uint', 'int', 'float', 'double'].includes(type)) return false;
  return !(prop.value_list && prop.value_list.length);
}

const HISTORY_ORDER = [
  'power-consumption',
  'electricity',
  'elec-count',
  'electric-power',
  'voltage',
  'electric-current',
  'temperature',
  'relative-humidity',
  'battery-level',
  'weight-result',
  'brightness',
  'color-temperature',
  'volume',
  'running-duration',
  'work-time',
  'left-time',
];

function historyRank(name) {
  const index = HISTORY_ORDER.indexOf(name);
  return index < 0 ? HISTORY_ORDER.length : index;
}

const HISTORY_RANGES = [
  { key: '24h', label: '24 小时', days: 1 },
  { key: '7d', label: '7 天', days: 7 },
  { key: '30d', label: '30 天', days: 30 },
  { key: '90d', label: '90 天', days: 90 },
];

const SVG_NS = 'http://www.w3.org/2000/svg';

function svgEl(tag, attrs = {}) {
  const node = document.createElementNS(SVG_NS, tag);
  for (const [key, value] of Object.entries(attrs)) {
    node.setAttribute(key, String(value));
  }
  return node;
}

function historyTime(timestamp, range) {
  const date = new Date(Number(timestamp) * 1000);
  if (range.key === '24h') {
    const hh = String(date.getHours()).padStart(2, '0');
    const mm = String(date.getMinutes()).padStart(2, '0');
    return `${date.getMonth() + 1}/${date.getDate()} ${hh}:${mm}`;
  }
  return `${date.getMonth() + 1}/${date.getDate()}`;
}

function historyNumber(value) {
  const abs = Math.abs(value);
  if (abs >= 1000) return Math.round(value).toLocaleString('zh-CN');
  if (abs >= 100) return String(Math.round(value));
  if (abs >= 1) return String(Math.round(value * 10) / 10);
  return String(Math.round(value * 100) / 100);
}

function renderHistoryChart(box, points, prop, range) {
  const numeric = (points || [])
    .map((point) => ({ time: Number(point.time), value: Number(point.value) }))
    .filter((point) => Number.isFinite(point.time) && Number.isFinite(point.value))
    .sort((a, b) => a.time - b.time);

  if (!numeric.length) {
    box.replaceChildren(el('div', { class: 'history-empty' }, '该时间段没有数据'));
    return;
  }

  const width = Math.max(320, Math.round(box.clientWidth || 680));
  const height = 220;
  const pad = { top: 18, right: 16, bottom: 30, left: 52 };
  const values = numeric.map((point) => point.value);
  let min = Math.min(...values);
  let max = Math.max(...values);
  if (min === max) {
    const delta = Math.abs(min) * 0.1 || 1;
    min -= delta;
    max += delta;
    if (numeric.every((point) => point.value >= 0)) min = Math.max(0, min);
  } else {
    const delta = (max - min) * 0.1;
    min -= delta;
    max += delta;
  }
  if (numeric.every((point) => point.value >= 0)) min = Math.max(0, min);

  const t0 = numeric[0].time;
  const t1 = numeric[numeric.length - 1].time;
  const plotW = width - pad.left - pad.right;
  const plotH = height - pad.top - pad.bottom;
  const baseY = pad.top + plotH;
  const xFor = (time) =>
    t1 === t0 ? pad.left + plotW / 2 : pad.left + ((time - t0) / (t1 - t0)) * plotW;
  const yFor = (value) => pad.top + ((max - value) / (max - min)) * plotH;
  const unit = unitFor(prop.name);
  const valueText = (value) => `${historyNumber(value)}${unit ? ` ${unit}` : ''}`;
  const coords = numeric.map((point) => [xFor(point.time), yFor(point.value)]);

  const svg = svgEl('svg', {
    class: 'history-svg',
    viewBox: `0 0 ${width} ${height}`,
    role: 'img',
    'aria-label': `${zhLabel(prop)}历史趋势`,
  });

  const defs = svgEl('defs');
  const gradient = svgEl('linearGradient', {
    id: 'history-fill',
    x1: '0',
    y1: '0',
    x2: '0',
    y2: '1',
  });
  gradient.append(
    svgEl('stop', { offset: '0%', 'stop-color': '#1677ff', 'stop-opacity': '0.24' }),
    svgEl('stop', { offset: '100%', 'stop-color': '#1677ff', 'stop-opacity': '0' }),
  );
  defs.append(gradient);
  svg.append(defs);

  for (let i = 0; i < 3; i += 1) {
    const value = max - ((max - min) * i) / 2;
    const y = yFor(value);
    svg.append(
      svgEl('line', {
        class: 'history-grid',
        x1: pad.left,
        y1: y,
        x2: width - pad.right,
        y2: y,
      }),
    );
    const label = svgEl('text', {
      class: 'history-axis',
      x: pad.left - 8,
      y,
      'text-anchor': 'end',
      'dominant-baseline': 'middle',
    });
    label.textContent = valueText(value);
    svg.append(label);
  }

  if (coords.length > 1) {
    const area = [
      `M${coords[0][0].toFixed(2)} ${baseY.toFixed(2)}`,
      ...coords.map(([x, y]) => `L${x.toFixed(2)} ${y.toFixed(2)}`),
      `L${coords[coords.length - 1][0].toFixed(2)} ${baseY.toFixed(2)}`,
      'Z',
    ].join(' ');
    svg.append(svgEl('path', { class: 'history-area', d: area, fill: 'url(#history-fill)' }));
  }

  const line = coords
    .map(([x, y], index) => `${index ? 'L' : 'M'}${x.toFixed(2)} ${y.toFixed(2)}`)
    .join(' ');
  svg.append(svgEl('path', { class: 'history-line', d: line }));

  if (coords.length <= 48) {
    for (const [x, y] of coords) {
      svg.append(svgEl('circle', { class: 'history-dot', cx: x, cy: y, r: 3 }));
    }
  }

  const tickIndexes = [...new Set([0, Math.floor((numeric.length - 1) / 2), numeric.length - 1])];
  for (const index of tickIndexes) {
    const point = numeric[index];
    const x = xFor(point.time);
    const text = svgEl('text', {
      class: 'history-axis',
      x,
      y: height - 8,
      'text-anchor': index === 0 ? 'start' : index === numeric.length - 1 ? 'end' : 'middle',
    });
    text.textContent = historyTime(point.time, range);
    svg.append(text);
  }

  box.replaceChildren(svg);
}

function buildHistory(device, info) {
  const candidates = historyProps(info);
  if (!candidates.length) return null;

  let range = HISTORY_RANGES[1];
  let loaded = false;
  let request = 0;
  const gen = state.gen;

  const summaryNote = el('span', { class: 'summary-count' }, '原始记录 / 日统计');
  const select = el(
    'select',
    { class: 'mini-select history-select', 'aria-label': '历史数据属性' },
    candidates.map((prop) =>
      el(
        'option',
        { value: prop.name },
        `${zhLabel(prop)}${unitFor(prop.name) ? ` (${unitFor(prop.name)})` : ''}`,
      ),
    ),
  );

  const rangeBox = el('div', { class: 'history-ranges' });
  const rangeButtons = new Map();
  const setRange = (next) => {
    range = next;
    for (const [key, button] of rangeButtons) {
      button.classList.toggle('active', key === range.key);
    }
    loaded = true;
    load();
  };
  for (const item of HISTORY_RANGES) {
    const button = el(
      'button',
      {
        class: `seg${item.key === range.key ? ' active' : ''}`,
        type: 'button',
        onclick: () => setRange(item),
      },
      item.label,
    );
    rangeButtons.set(item.key, button);
    rangeBox.append(button);
  }

  const toolbar = el(
    'div',
    { class: 'history-toolbar' },
    el('label', { class: 'history-field' }, el('span', {}, '属性'), select),
    rangeBox,
  );
  const chart = el('div', { class: 'history-chart' });
  const note = el(
    'div',
    { class: 'history-note' },
    '数据来自米家云端；离线设备与未上报的属性可能没有记录。',
  );
  const body = el('div', { class: 'history-body' }, toolbar, chart, note);
  const details = el(
    'details',
    { class: 'history' },
    el(
      'summary',
      {},
      icon('chart'),
      '历史数据',
      summaryNote,
    ),
    body,
  );

  async function load() {
    const seq = ++request;
    const prop = candidates.find((item) => item.name === select.value) || candidates[0];
    const params = new URLSearchParams({
      prop: prop.name,
      days: String(range.days),
    });
    if (prop.method) {
      params.set('key', `${prop.method.siid}.${prop.method.piid}`);
    }

    chart.replaceChildren(el('div', { class: 'history-empty' }, '加载中…'));
    try {
      const data = await api(
        `/api/devices/${encodeURIComponent(device.did)}/history?${params.toString()}`,
      );
      if (seq !== request || gen !== state.gen) return;
      renderHistoryChart(chart, data.points || [], prop, range);
      const modeLabel = data.mode === 'stats' ? '日统计' : '原始记录';
      summaryNote.textContent = `${range.label} · ${data.count ?? 0} 个数据点`;
      const hints = [];
      if (data.truncated) hints.push('数据较多，仅显示最近部分');
      if ((data.count ?? 0) === 0) hints.push('可切换其他属性');
      if ((data.count ?? 0) === 1) hints.push('该时间段数据较少');
      note.textContent = `键 ${data.key} · ${modeLabel}${hints.length ? ` · ${hints.join(' · ')}` : ''}`;
    } catch (error) {
      if (seq !== request || gen !== state.gen) return;
      chart.replaceChildren(
        el('div', { class: 'history-empty error' }, '读取历史数据失败'),
      );
      summaryNote.textContent = `${range.label} · 不可用`;
      note.textContent = error.message;
    }
  }

  select.addEventListener('change', () => {
    loaded = true;
    load();
  });
  details.addEventListener('toggle', () => {
    if (details.open && !loaded) {
      loaded = true;
      load();
    }
  });
  return details;
}

function propList(device, list) {
  const box = el('div', { class: 'prop-list' });
  for (const prop of list) box.append(propertyRow(device, prop));
  return box;
}

function advancedBlock(device, list) {
  const details = el('details', { class: 'advanced' });
  details.append(
    el(
      'summary',
      {},
      icon('chevron'),
      '高级 / 调试属性',
      el('span', { class: 'summary-count' }, `${list.length} 项`),
    ),
  );
  details.append(propList(device, list));
  return details;
}

function readButton(device, prop) {
  return el(
    'button',
    {
      class: 'read-btn',
      type: 'button',
      title: '读取',
      onclick: () => readProp(device, prop.name, { quiet: false }),
    },
    icon('refresh'),
  );
}

function propertyRow(device, prop) {
  const actions = el('div', { class: 'prop-actions' });
  const isBool = prop.type === 'bool';
  const choices = Array.isArray(prop.value_list) && prop.value_list.length > 0;

  if (writable(prop) && isBool) {
    if (readable(prop)) actions.append(readButton(device, prop));
    const input = el('input', { type: 'checkbox', dataset: { sync: prop.name } });
    input.addEventListener('change', () =>
      writePropValue(device, prop.name, input.checked),
    );
    actions.append(
      el(
        'label',
        { class: 'switch' },
        input,
        el('span', { class: 'track', 'aria-hidden': 'true' }),
      ),
    );
  } else {
    // For enums the active choice already shows the current value; a separate
    // "—" placeholder just adds noise.
    if (!choices) {
      actions.append(
        el('span', { class: 'prop-value', dataset: { value: prop.name } }, '—'),
      );
    }
    if (readable(prop)) actions.append(readButton(device, prop));
    if (writable(prop)) actions.append(writeControl(device, prop));
  }

  return el(
    'div',
    { class: `prop-row${choices ? ' wide' : ''}` },
    el(
      'div',
      { class: 'prop-info' },
      el('div', { class: 'prop-label' }, zhLabel(prop)),
      el('div', { class: 'prop-key' }, prop.name),
    ),
    actions,
  );
}

function writeControl(device, prop) {
  if (Array.isArray(prop.value_list) && prop.value_list.length) {
    if (prop.value_list.length <= 4) {
      return segmentedControl(device, prop);
    }
    const select = el('select', { class: 'mini-select', dataset: { sync: prop.name } });
    for (const item of prop.value_list) {
      select.append(el('option', { value: String(item.value) }, labelOfItem(item)));
    }
    select.addEventListener('change', () =>
      writeChoice(device, prop.name, coerce(prop, select.value)),
    );
    return select;
  }

  if (['uint', 'int', 'float'].includes(prop.type)) {
    const range = prop.range || [];
    const input = el('input', {
      class: 'mini-input',
      type: 'number',
      min: range[0] ?? undefined,
      max: range[1] ?? undefined,
      step: range[2] ?? 1,
      dataset: { sync: prop.name },
    });
    const button = el(
      'button',
      {
        class: 'mini-btn',
        type: 'button',
        onclick: () => writePropValue(device, prop.name, Number(input.value)),
      },
      '设置',
    );
    return el('span', {}, input, button);
  }

  const input = el('input', {
    class: 'mini-input',
    type: 'text',
    dataset: { sync: prop.name },
  });
  const button = el(
    'button',
    {
      class: 'mini-btn',
      type: 'button',
      onclick: () => writePropValue(device, prop.name, input.value),
    },
    '设置',
  );
  return el('span', {}, input, button);
}

function segmentedControl(device, prop) {
  const row = el('div', { class: 'segmented' });
  for (const item of prop.value_list) {
    row.append(
      el(
        'button',
        {
          class: 'seg',
          type: 'button',
          dataset: { choiceFor: prop.name, choiceValue: String(item.value) },
          onclick: () => writeChoice(device, prop.name, item.value),
        },
        labelOfItem(item),
      ),
    );
  }
  return row;
}

/**
 * Actions that need arguments the console cannot collect yet. Calling them
 * without params only produces a cloud error, so keep them out of the UI.
 */
const PARAM_ACTIONS = new Set([
  'seek',
  'play-radio',
  'play-text',
  'execute-text-directive',
  'play-music',
  'post',
  'add-user',
  'update-user',
  'delete-user',
  'del-user',
  'switch-user',
  'switch-current-user',
  'update-weight',
  'request-offline-data',
  'confirm-offline-data',
  'comfirm-offline-data',
  'sync',
  'del-share-users',
]);

function buildActions(device, info, usedActions) {
  const actions = (info.actions || []).filter(
    (action) => !usedActions.has(action.name) && !PARAM_ACTIONS.has(action.name),
  );
  if (!actions.length) return null;
  const row = el('div', { class: 'actions' });
  for (const action of actions) row.append(actionButton(device, action));
  return sectionBlock('设备动作', `${actions.length} 个`, row);
}

function actionButton(device, action) {
  const warn = /cancel|stop|off|reset|delete|del|factory/i.test(action.name);
  return el(
    'button',
    {
      class: `action-btn${warn ? ' warn' : ''}`,
      type: 'button',
      title: action.description || action.name,
      onclick: () => runAction(device, action.name),
    },
    icon(actionIcon(action.name, warn)),
    actionLabel(action),
  );
}

function actionIcon(name, warn) {
  if (warn) return 'power';
  if (/pause/.test(name)) return 'pause';
  if (/next/.test(name)) return 'next';
  if (/prev/.test(name)) return 'prev';
  return 'play';
}
