const SVG_NS = 'http://www.w3.org/2000/svg';

export const KIND = {
  light: { label: '灯', icon: 'light', accent: 'amber', blurb: '照明设备' },
  'climate-sensor': { label: '温湿度计', icon: 'thermometer', accent: 'teal', blurb: '环境监测' },
  'air-conditioner': { label: '空调', icon: 'snowflake', accent: 'sky', blurb: '温度控制' },
  plug: { label: '插座', icon: 'plug', accent: 'green', blurb: '电源开关' },
  switch: { label: '开关', icon: 'toggle', accent: 'violet', blurb: '墙面开关' },
  hood: { label: '油烟机', icon: 'fan', accent: 'orange', blurb: '厨房排烟' },
  'air-fryer': { label: '空气炸锅', icon: 'fryer', accent: 'red', blurb: '厨房电器' },
  scale: { label: '体脂秤', icon: 'scale', accent: 'indigo', blurb: '健康测量' },
  speaker: { label: '音箱', icon: 'speaker', accent: 'pink', blurb: '语音助手' },
  tv: { label: '电视', icon: 'tv', accent: 'slate', blurb: '影音设备' },
  doorbell: { label: '门铃', icon: 'bell', accent: 'blue', blurb: '安防设备' },
  generic: { label: '设备', icon: 'chip', accent: 'gray', blurb: '通用设备' },
};

const UNITS = {
  temperature: '°C',
  'target-temperature': '°C',
  'relative-humidity': '%',
  brightness: '%',
  volume: '%',
  'battery-level': '%',
  'fan-percent': '%',
  'target-humidity': '%',
  'electric-power': 'W',
  voltage: 'V',
  'electric-current': 'mA',
  'power-consumption': 'kWh',
  electricity: 'kWh',
  'weight-result': 'kg',
  'target-time': '分',
  'left-time': '分',
  'off-delay-time': '分',
  'on-duration': '分',
  'off-duration': '分',
  countdown: '分',
  delay: '分',
  'delay-switch': '秒',
  'indoor-pipe-temp': '°C',
  'outdoor-temp': '°C',
  'outdoor-pipe-temp': '°C',
  'outdoor-exhaust-temp': '°C',
  'compressor-frequency': 'Hz',
  'temperature-humidity': '°C',
  'iot-temp': '°C',
};

const ITEM_LABELS = {
  Off: '关',
  OFF: '关',
  On: '开',
  ON: '开',
  Auto: '自动',
  Low: '低',
  High: '高',
  Medium: '中',
  'Stir-fry': '爆炒',
  Cool: '制冷',
  Dry: '除湿',
  Fan: '送风',
  Heat: '制热',
  Idle: '空闲',
  Busy: '忙碌',
  Playing: '播放中',
  Pause: '暂停',
  Standby: '待机',
  Shutdown: '关机',
  Preheat: '预热中',
  Cooking: '烹饪中',
  Appointment: '预约中',
  Control: '控制',
  Decontrol: '解除控制',
  'Single Cycle': '单曲循环',
  'Single cycle': '单曲循环',
  'All Cycle': '列表循环',
  'All cycle': '列表循环',
  Random: '随机播放',
  None: '无',
};

const FRYER_STATUS = [
  '关机',
  '待机',
  '暂停',
  '预约中',
  '烹饪中',
  '预热中',
  '烹饪完成',
  '预热完成',
  '预热暂停',
  '抽锅暂停',
];

/** Chinese labels for properties whose MIoT description is English or cryptic. */const PROP_LABELS = {
  on: '开关',
  'on-2': '开关',
  'on-3': '开关 3',
  'on-4': '开关 4',
  'on-5': '开关 5',
  'on-6': '开关 6',
  onoff: '开关',
  'on-off': '开关状态',
  mode: '模式',
  'target-temperature': '目标温度',
  'target-time': '烹饪时长',
  'fan-level': '风速',
  'fan-percent': '风速',
  'vertical-angle': '上下摆风角度',
  'vertical-swing': '扫风',
  'horizontal-swing': '左右扫风',
  eco: '节能',
  'sleep-mode': '睡眠',
  heater: '辅热',
  dryer: '干燥',
  alarm: '提示音',
  electricity: '耗电量',
  'power-consumption': '耗电量',
  'electric-power': '功率',
  voltage: '电压',
  'electric-current': '电流',
  'input-control': '输入源',
  'input-source': '输入源',
  brightness: '亮度',
  'color-temperature': '色温',
  'color-temp': '色温',
  rgb: '颜色',
  color: '颜色',
  saturation: '饱和度',
  delay: '延时关闭',
  'delay-switch': '延时开关',
  countdown: '倒计时',
  'off-delay-time': '延时关机',
  'left-time': '剩余时间',
  'work-time': '工作时长',
  'work-temp': '工作温度',
  'appoint-time': '预约时间',
  'appoint-time-left': '预约剩余',
  'food-quanty': '食物份量',
  'preheat-switch': '预热',
  'keep-warm': '保温',
  'turn-pot': '翻锅',
  fault: '故障',
  error: '故障',
  'weight-result': '体重',
  'battery-level': '电量',
  'battery-status': '电量',
  'relative-humidity': '湿度',
  temperature: '温度',
  humidity: '湿度',
  'target-humidity': '目标湿度',
  'indicator-light': '指示灯',
  'motion-detection': '移动侦测',
  'night-shot': '夜视',
  'state-playing': '播放状态',
  'playing-state': '播放状态',
  'current-time': '当前时间',
  unit: '单位',
  volume: '音量',
  mute: '静音',
  'mute-2': '静音',
  'mute-4': '静音',
  'play-loop-mode': '播放循环',
  ringtone: '铃声',
  status: '状态',
  'screen-brightness': '屏幕亮度',
  'child-lock': '童锁',
  buzzer: '提示音',
  'filter-life-level': '滤芯寿命',
  'filter-used-time': '滤芯已用',
  'water-level': '水位',
  'pm2.5': 'PM2.5',
  co2: 'CO₂',
  tvoc: 'TVOC',
  aqi: '空气质量',
  'default-power-on-state': '默认上电状态',
  'flex-switch': '灵动开关',
  'interactive-switch': '解控',
  'pilot-switch': '辅助开关',
  'switch-toggle': '开关自动翻转',
  'brightness-add': '亮度 +',
  'brightness-dec': '亮度 −',
  'brightness-switch': '亮度切换',
  'colortemperature-add': '色温 +',
  'colortemperature-dec': '色温 −',
  'colortemperature-sw': '色温切换',
};

/** Chinese labels for actions whose MIoT description is English or a raw id. */
const ACTION_LABELS = {
  'turn-on': '开机',
  'turn-off': '关机',
  toggle: '开关切换',
  'toggle-on': '打开',
  'toggle-off': '关闭',
  play: '播放',
  pause: '暂停',
  stop: '停止播放',
  post: '发送指令',
  previous: '上一首',
  next: '下一首',
  seek: '播放进度',
  'wake-up': '唤醒',
  'play-radio': '播放电台',
  'play-text': '播放文本',
  'execute-text-directive': '执行文本指令',
  'play-music': '播放音乐',
  'stop-alarm': '停止闹钟',
  'press-up': '上',
  'press-down': '下',
  'press-left': '左',
  'press-right': '右',
  'press-ok': '确定',
  'press-home': '主页',
  'press-menu': '菜单',
  'press-back': '返回',
  'press-settings': '设置',
  'press-volume-up': '音量 +',
  'press-volume-down': '音量 −',
  'press-play': '播放',
  'press-pause': '暂停',
  'press-play-pause': '播放 / 暂停',
  'start-cook': '开始烹饪',
  'start-cook-2': '开始烹饪',
  'start-cook-3': '开始烹饪',
  'cancel-cooking': '停止烹饪',
  'resume-cook': '继续烹饪',
  'add-user': '添加用户',
  'delete-user': '删除用户',
  'switch-user': '切换用户',
  'update-weight': '更新体重',
  'request-offline-data': '请求离线数据',
  'confirm-offline-data': '确认离线数据',
};


/** Device categories synced from the device list. */
export const PRIMARY = {
  light: ['on'],
  switch: ['on'],
  plug: ['on', 'on-2'],
  'climate-sensor': ['temperature'],
  'air-conditioner': ['on-2', 'on'],
  hood: ['on-2', 'on-4'],
  'air-fryer': ['status'],
  scale: ['weight-result', 'status'],
  speaker: ['volume', 'playing-state'],
  tv: ['state-playing'],
  doorbell: ['motion-detection', 'night-shot'],
};

/** Stable room order so the home page does not reshuffle between reloads. */
const ROOM_ORDER = [
  '客厅',
  '主卧',
  '次卧',
  '儿童房',
  '书房',
  '厨房',
  '餐厅',
  '卫生间',
  '浴室',
  '阳台',
  '玄关',
  '门口',
  '未知',
  '未分组',
];

export function roomRank(room) {
  const index = ROOM_ORDER.indexOf(room);
  return index === -1 ? ROOM_ORDER.length + 1 : index;
}

export function sortDevices(devices) {
  return [...devices].sort((a, b) => {
    const room = roomRank(a.room) - roomRank(b.room) ||
      String(a.room || '').localeCompare(String(b.room || ''), 'zh-CN');
    if (room) return room;
    return String(a.name || '').localeCompare(String(b.name || ''), 'zh-CN');
  });
}

export const state = {
  devices: [],
  deviceByDid: new Map(),
  scenes: [],
  selected: null,
  info: null,
  kind: 'generic',
  props: new Map(),
  values: new Map(),
  cards: new Map(),
  actions: new Map(),
  query: '',
  gen: 0,
  heroUsed: null,
  heroRefresh: null,
  authAvailable: true,
  dryRun: false,
  sync: { running: false, done: false },
};

const synced = new Set();
const attempted = new Set();

export const $ = (selector, root = document) => root.querySelector(selector);
export const $$ = (selector, root = document) => [...root.querySelectorAll(selector)];

export function el(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(props || {})) {
    if (value === undefined || value === null || value === false) continue;
    if (key === 'class') node.className = value;
    else if (key === 'dataset') Object.assign(node.dataset, value);
    else if (key === 'style' && typeof value === 'object') Object.assign(node.style, value);
    else if (key.startsWith('on') && typeof value === 'function') {
      node.addEventListener(key.slice(2).toLowerCase(), value);
    } else if (value === true) node.setAttribute(key, '');
    else node.setAttribute(key, value);
  }
  for (const child of children.flat(Infinity)) {
    if (child === undefined || child === null || child === false) continue;
    node.append(child instanceof Node ? child : document.createTextNode(String(child)));
  }
  return node;
}

export function icon(name, cls = 'icon') {
  const svg = document.createElementNS(SVG_NS, 'svg');
  svg.setAttribute('class', cls);
  svg.setAttribute('aria-hidden', 'true');
  const use = document.createElementNS(SVG_NS, 'use');
  use.setAttribute('href', `#i-${name}`);
  svg.append(use);
  return svg;
}

export async function api(path, options = {}) {
  const res = await fetch(path, {
    ...options,
    headers: { 'content-type': 'application/json', ...(options.headers || {}) },
  });
  const text = await res.text();
  let data = null;
  try {
    data = text ? JSON.parse(text) : null;
  } catch {
    data = { error: text };
  }
  if (!res.ok) throw new Error((data && data.error) || `${res.status} ${res.statusText}`);
  return data;
}

let toastTimer;
export function toast(message, error = false, ms = 2600) {
  const box = $('#toast');
  if (!box) return;
  box.textContent = message;
  box.classList.toggle('error', !!error);
  box.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    box.hidden = true;
  }, ms);
}

export function humanize(name) {
  return String(name || '')
    .replace(/[-_]+/g, ' ')
    .replace(/\b\w/g, (c) => c.toUpperCase());
}

export function splitLabel(text) {
  const parts = String(text || '')
    .split('/')
    .map((s) => s.trim())
    .filter(Boolean);
  if (!parts.length) return '';
  const last = parts[parts.length - 1];
  if (/[\u4e00-\u9fff]/.test(last)) return last;
  if (parts.length > 1 && /[\u4e00-\u9fff]/.test(parts[0])) return parts[0];
  return last;
}

export function labelOfItem(item) {
  if (!item) return '';
  const zh = String(item.desc_zh_cn || '').trim();
  if (zh && /[\u4e00-\u9fff]/.test(zh)) return zh;
  const desc = String(item.description || zh || '').trim();
  if (ITEM_LABELS[desc]) return ITEM_LABELS[desc];
  const key = Object.keys(ITEM_LABELS).find(
    (name) => name.toLowerCase() === desc.toLowerCase(),
  );
  if (key) return ITEM_LABELS[key];
  return desc || String(item.value);
}

export function zhLabel(prop) {
  if (!prop) return '';
  if (PROP_LABELS[prop.name]) return PROP_LABELS[prop.name];
  const last = splitLabel(prop.description);
  if (/[\u4e00-\u9fff]/.test(last)) return last;
  return humanize(prop.name);
}

export function unitFor(name) {
  return UNITS[name] || '';
}

export function formatValue(name, value, prop) {
  if (value === undefined || value === null) return '—';
  if (typeof value === 'boolean') return value ? '开' : '关';
  const list = prop && prop.value_list;
  if (Array.isArray(list)) {
    const hit = list.find((item) => String(item.value) === String(value));
    if (hit) return labelOfItem(hit);
  }
  if (typeof value === 'number') {
    if (!Number.isFinite(value)) return String(value);
    if (Number.isInteger(value)) return String(value);
    return String(Math.round(value * 100) / 100);
  }
  if (typeof value === 'object') return JSON.stringify(value);
  return String(value);
}

export function isTruthy(value) {
  return value === true || value === 1 || value === '1' || value === 'true';
}

export function writable(prop) {
  return !!(prop && String(prop.rw || '').includes('w'));
}

export function readable(prop) {
  return !!(prop && String(prop.rw || '').includes('r'));
}

export function deviceOf(did) {
  return state.deviceByDid.get(did) || null;
}

export function valuesOf(did) {
  let map = state.values.get(did);
  if (!map) {
    map = new Map();
    state.values.set(did, map);
  }
  return map;
}

/** Fill values from a cached snapshot without clobbering newer optimistic writes. */
export function seedValues(did, values) {
  if (!values || typeof values !== 'object') return;
  const map = valuesOf(did);
  for (const [name, value] of Object.entries(values)) {
    if (!map.has(name)) map.set(name, value);
  }
}

export function propsOf(did) {
  let map = state.props.get(did);
  if (!map) {
    map = new Map();
    state.props.set(did, map);
  }
  return map;
}

export function propOf(did, name) {
  return propsOf(did).get(name) || null;
}

export function getVal(did, name) {
  return valuesOf(did).get(name);
}

const cssEsc = (value) =>
  window.CSS && CSS.escape
    ? CSS.escape(String(value))
    : String(value).replace(/[^a-zA-Z0-9_-]/g, '\\$&');

export function paintValue(did, name, value) {
  if (!state.selected || state.selected.did !== did) return;
  const prop = propOf(did, name);
  const nameSel = cssEsc(name);

  for (const node of $$(`[data-value="${nameSel}"]`)) {
    node.textContent = formatValue(name, value, prop);
  }
  for (const node of $$(`[data-bool-label="${nameSel}"]`)) {
    node.textContent = isTruthy(value)
      ? node.dataset.on || '已开启'
      : node.dataset.off || '已关闭';
  }
  for (const node of $$(`[data-paint-power="${nameSel}"]`)) {
    node.classList.toggle('on', isTruthy(value));
  }
  for (const node of $$(`[data-active-for="${nameSel}"]`)) {
    node.classList.toggle('active', isTruthy(value));
  }
  for (const node of $$(`[data-power-hero="${nameSel}"]`)) {
    node.classList.toggle('is-on', isTruthy(value));
  }
  for (const node of $$(`[data-sync="${nameSel}"]`)) {
    if (node.type === 'checkbox') {
      node.checked = isTruthy(value);
    } else if (node.tagName === 'SELECT') {
      node.value = String(value);
    } else if (node.tagName === 'INPUT' && document.activeElement !== node) {
      node.value = value ?? '';
    }
  }
  for (const node of $$(`[data-choice-for="${nameSel}"]`)) {
    node.classList.toggle('active', String(node.dataset.choiceValue) === String(value));
  }

  if (typeof state.heroRefresh === 'function') state.heroRefresh();
}

export function setValue(did, name, value) {
  valuesOf(did).set(name, value);
  if (state.selected && state.selected.did === did) paintValue(did, name, value);
  updateCard(did);
}

export function isOn(did) {
  const values = valuesOf(did);
  return ['on', 'on-2', 'state-playing', 'playing-state'].some((name) =>
    isTruthy(values.get(name)),
  );
}

export function summaryFor(device) {
  const did = device.did;
  const values = valuesOf(did);
  const fmt = (name) => {
    const value = values.get(name);
    return value === undefined ? null : formatValue(name, value, propOf(did, name));
  };
  const withUnit = (name) => {
    const text = fmt(name);
    return text === null ? null : `${text}${unitFor(name)}`;
  };

  switch (device.kind) {
    case 'light': {
      const on = values.get('on');
      if (on === undefined) return '点击查看';
      if (!isTruthy(on)) return '已关';
      const brightness = withUnit('brightness');
      return brightness ? `已开 · ${brightness}` : '已开';
    }
    case 'climate-sensor': {
      const parts = [];
      const temp = withUnit('temperature');
      const humidity = withUnit('relative-humidity');
      if (temp) parts.push(temp);
      if (humidity) parts.push(humidity);
      return parts.length ? parts.join(' · ') : '点击查看';
    }
    case 'air-conditioner': {
      const on = values.get('on-2') ?? values.get('on');
      if (on === undefined) return '点击查看';
      if (!isTruthy(on)) return '已关';
      const target = withUnit('target-temperature');
      const mode = propOf(did, 'mode') ? fmt('mode') : null;
      return [target, mode].filter(Boolean).join(' · ') || '运行中';
    }
    case 'plug': {
      const on = values.get('on') ?? values.get('on-2');
      if (on === undefined) return '点击查看';
      if (!isTruthy(on)) return '已断电';
      const power = withUnit('electric-power');
      return power ? `通电 · ${power}` : '通电中';
    }
    case 'switch': {
      const on = values.get('on');
      if (on === undefined) return '点击查看';
      return isTruthy(on) ? '已开' : '已关';
    }
    case 'hood': {
      const on = values.get('on-2') ?? values.get('on');
      if (on === undefined) return '点击查看';
      if (!isTruthy(on)) return '已关';
      const fan = propOf(did, 'fan-level') ? fmt('fan-level') : null;
      return fan ? `风速 · ${fan}` : '运行中';
    }
    case 'air-fryer': {
      const raw = values.get('status');
      const status = raw === undefined ? null : FRYER_STATUS[Number(raw)] ?? fmt('status');
      if (status === null) return '点击查看';
      const left = fmt('left-time');
      return left && left !== '0' ? `${status} · 剩 ${left}${unitFor('left-time')}` : status;
    }
    case 'scale': {
      const weight = withUnit('weight-result');
      if (weight) return weight;
      const status = fmt('status');
      return status || '待称重';
    }
    case 'speaker': {
      const muted =
        isTruthy(values.get('mute-2')) ||
        isTruthy(values.get('mute'));
      const volume = withUnit('volume');
      if (muted) return volume ? `已静音 · ${volume}` : '已静音';
      const playing = values.get('playing-state');
      if (playing !== undefined) return isTruthy(playing) ? '播放中' : '待机';
      if (volume) return `音量 ${volume}`;
      const status = fmt('status');
      return status || '语音助手';
    }
    case 'tv': {
      const playing = values.get('state-playing');
      if (playing === undefined) return '点击查看';
      return isTruthy(playing) ? '播放中' : '待机';
    }
    case 'doorbell': {
      const motion = values.get('motion-detection');
      if (motion !== undefined) {
        return isTruthy(motion) ? '检测到移动' : '守候中';
      }
      const night = fmt('night-shot');
      return night ? `夜视 ${night}` : '点击查看';
    }
    default:
      return '点击查看';
  }
}

export function updateCard(did) {
  const device = deviceOf(did);
  const card = state.cards.get(did);
  if (!device || !card) return;
  const status = card.querySelector('[data-card-status]');
  if (status) {
    status.textContent = summaryFor(device) || (KIND[device.kind] || KIND.generic).blurb;
  }
  card.classList.toggle('is-on', isOn(did));
}

export function findPower(info) {
  for (const name of ['on', 'on-2', 'on-3', 'on-4', 'on-6', 'switch', 'power-enable']) {
    const prop = (info.properties || []).find((item) => item.name === name);
    if (prop && writable(prop) && prop.type === 'bool') return prop;
  }
  return null;
}

export async function readProp(device, name, { quiet = true } = {}) {
  try {
    const result = await api(
      `/api/devices/${encodeURIComponent(device.did)}/props/${encodeURIComponent(name)}`,
    );
    const value = result ? result.value : undefined;
    if (value !== undefined) setValue(device.did, name, value);
    return value;
  } catch (error) {
    if (!quiet) toast(`${device.name || device.did} · ${name}: ${error.message}`, true);
    return undefined;
  }
}

export async function readMany(device, names) {
  const list = [...new Set((names || []).filter(Boolean))];
  const stats = { requests: 0, updated: 0, total: list.length, ms: 0 };
  if (!list.length) return stats;
  if (!state.selected || state.selected.did !== device.did) return stats;

  const started = performance.now();
  try {
    stats.requests += 1;
    const params = new URLSearchParams({ names: list.join(',') });
    const result = await api(
      `/api/devices/${encodeURIComponent(device.did)}/props?${params}`,
    );
    for (const [name, value] of Object.entries((result && result.values) || {})) {
      if (value !== undefined) {
        setValue(device.did, name, value);
        stats.updated += 1;
      }
    }
  } catch {
    // Older core or a rejected batch: fall back to one request per property.
    for (const name of list) {
      if (!state.selected || state.selected.did !== device.did) break;
      stats.requests += 1;
      const value = await readProp(device, name);
      if (value !== undefined) stats.updated += 1;
    }
  }
  stats.ms = Math.round(performance.now() - started);
  return stats;
}

export async function writePropValue(device, name, value, options = {}) {
  const prop = propOf(device.did, name);
  const label = prop ? zhLabel(prop) : humanize(name);
  try {
    const result = await api(
      `/api/devices/${encodeURIComponent(device.did)}/props/${encodeURIComponent(name)}`,
      { method: 'PUT', body: JSON.stringify({ value }) },
    );
    setValue(device.did, name, value);
    const code = result && result.code;
    if (!options.quiet) {
      if (result && result.dry_run) {
        toast(`${label} · ${formatValue(name, value, prop)} · 试运行（未下发）`, false, 1800);
      } else {
        toast(
          `${label} · ${formatValue(name, value, prop)}${code === 1 ? ' 已发送' : ` · code=${code ?? '?'}`}`,
          false,
          1800,
        );
      }
    }
    return true;
  } catch (error) {
    toast(`${label}: ${error.message}`, true);
    return false;
  }
}

export async function toggleProp(device, name) {
  const current = getVal(device.did, name);
  await writePropValue(device, name, !isTruthy(current));
}

/** Apply several properties (e.g. mode + temperature + fan) in one request. */
export async function writeMany(device, entries, { quiet = false } = {}) {
  const pairs = (entries || []).filter(([, value]) => value !== undefined);
  if (!pairs.length) return true;
  const payload = Object.fromEntries(pairs);

  try {
    const result = await api(
      `/api/devices/${encodeURIComponent(device.did)}/props`,
      { method: 'PUT', body: JSON.stringify({ values: payload }) },
    );
    const applied = (result && result.values) || {};
    for (const [name, value] of Object.entries(applied)) setValue(device.did, name, value);

    const failed = Object.entries((result && result.errors) || {});
    if (failed.length) {
      const [name, message] = failed[0];
      const prop = propOf(device.did, name);
      toast(`${prop ? zhLabel(prop) : humanize(name)}: ${message}`, true, 3600);
      return false;
    }
    if (!quiet) {
      const count = Object.keys(applied).length;
      toast(
        result && result.dry_run
          ? `${device.name || '设备'} · 试运行，已模拟应用 ${count} 项`
          : `${device.name || '设备'} · 已应用 ${count} 项`,
        false,
        1800,
      );
    }
    return true;
  } catch (error) {
    toast(`${device.name || device.did}: ${error.message}`, true);
    return false;
  }
}

export async function adjustProp(device, name, delta) {
  const prop = propOf(device.did, name);
  const range = (prop && prop.range) || [];
  const min = range[0] ?? -Infinity;
  const max = range[1] ?? Infinity;
  const step = range[2] ?? Math.abs(delta) ?? 1;
  const current = Number(getVal(device.did, name));
  const base = Number.isFinite(current) ? current : Number.isFinite(min) ? min : 0;
  let next = Math.min(max, Math.max(min, base + delta));
  next = Math.round(next / step) * step;
  next = Math.round(next * 1000) / 1000;
  await writePropValue(device, name, next);
}

export function coerce(prop, raw) {
  if (!prop) return raw;
  if (prop.type === 'bool') return raw === true || raw === 'true';
  if (['uint', 'int', 'float'].includes(prop.type)) {
    const value = Number(raw);
    return Number.isFinite(value) ? value : raw;
  }
  return raw;
}

export function writeChoice(device, name, value) {
  return writePropValue(device, name, value);
}

export function actionLabel(action) {
  if (!action) return '';
  if (ACTION_LABELS[action.name]) return ACTION_LABELS[action.name];
  const desc = splitLabel(action.description);
  if (desc && /[\u4e00-\u9fff]/.test(desc)) return desc;
  return humanize(action.name.replace(/-\d+$/, ''));
}

export async function runAction(device, name, options = {}) {
  const def = state.actions.get(name);
  const label = def ? actionLabel(def) : humanize(name);
  try {
    const result = await api(
      `/api/devices/${encodeURIComponent(device.did)}/actions/${encodeURIComponent(name)}`,
      { method: 'POST', body: JSON.stringify(options.params ? { params: options.params } : {}) },
    );
    if (!options.quiet) {
      toast(
        result && result.dry_run
          ? `${label} 已模拟执行（试运行）`
          : `${label} 已执行`,
      );
    }
    const refresh = options.refresh || [];
    if (refresh.length) {
      setTimeout(() => {
        if (!state.selected || state.selected.did !== device.did) return;
        for (const prop of refresh) readProp(device, prop);
      }, 900);
    }
    // Actions such as `message-router post` / `play-text` return their result
    // in `out`; keep it so callers can display the response.
    return result && typeof result === 'object' ? result : true;
  } catch (error) {
    if (!options.quietError) toast(`${label}: ${error.message}`, true);
    return false;
  }
}

export async function runScene(scene) {
  try {
    const result = await api(`/api/scenes/${encodeURIComponent(scene.scene_id)}/run`, {
      method: 'POST',
    });
    const name = scene.name || scene.scene_id;
    if (result && result.dry_run) {
      toast(`场景「${name}」已模拟执行（试运行）`);
      return;
    }
    toast(`场景「${name}」已执行`);
    setTimeout(() => {
      if (!state.selected) syncStatuses(true);
    }, 1200);
  } catch (error) {
    toast(`场景执行失败: ${error.message}`, true);
  }
}

export function homeName() {
  const device = state.devices.find((item) => item.home);
  return (device && device.home) || '我的家';
}

export function setBrandSub(text) {
  const node = $('#brand-sub');
  if (node) node.textContent = text;
}

export function updateSyncButton() {
  const button = $('#sync');
  const label = $('#sync-label');
  if (!button || !label) return;
  if (state.selected) {
    button.classList.remove('busy');
    button.disabled = false;
    label.textContent = '刷新';
    button.title = '刷新当前设备状态';
    return;
  }
  const total = state.devices.filter((device) => (PRIMARY[device.kind] || []).length).length;
  if (state.sync.running) {
    button.classList.add('busy');
    button.disabled = true;
    label.textContent = `同步中 ${attempted.size}/${total}`;
  } else {
    button.classList.remove('busy');
    button.disabled = false;
    const complete = state.sync.done && synced.size >= total;
    label.textContent = state.sync.done ? (complete ? '已同步' : '同步完成') : '同步状态';
    button.title =
      state.sync.done && !complete
        ? `${total - synced.size} 台设备未返回状态，可再次同步`
        : '刷新设备状态';
  }
}

export async function syncStatuses(force = false) {
  if (state.sync.running || state.selected) return;
  if (force) {
    synced.clear();
    attempted.clear();
    state.sync.done = false;
    updateSyncButton();
  }
  const todo = state.devices.filter((device) => {
    const names = PRIMARY[device.kind] || [];
    return names.length && !attempted.has(device.did);
  });
  if (!todo.length) {
    state.sync.done = true;
    updateSyncButton();
    return;
  }

  state.sync.running = true;
  updateSyncButton();
  try {
    for (const device of todo) {
      if (state.selected) break;
      let ok = false;
      attempted.add(device.did);
      for (const name of PRIMARY[device.kind] || []) {
        if (state.selected) break;
        const value = await readProp(device, name);
        if (value !== undefined) {
          ok = true;
          break;
        }
      }
      if (ok) synced.add(device.did);
      updateSyncButton();
    }
    if (!state.selected) state.sync.done = true;
  } finally {
    state.sync.running = false;
    updateSyncButton();
  }
}
