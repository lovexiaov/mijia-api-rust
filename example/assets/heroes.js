import {
  KIND,
  adjustProp,
  el,
  findPower,
  formatValue,
  getVal,
  icon,
  isTruthy,
  labelOfItem,
  readProp,
  runAction,
  state,
  toast,
  toggleProp,
  unitFor,
  writeChoice,
  writable,
  writeMany,
  writePropValue,
  zhLabel,
} from './core.js';

export function makeHeroCtx(info) {
  const map = new Map((info.properties || []).map((prop) => [prop.name, prop]));
  const ctx = {
    used: new Set(),
    usedActions: new Set(),
    prop: (name) => map.get(name) || null,
    use: (...names) => {
      for (const name of names) {
        if (name && map.has(name)) ctx.used.add(name);
      }
    },
  };
  return ctx;
}

/** Hide alias actions that the hero's power control already performs. */
function markToggleActions(ctx, info) {
  for (const action of info.actions || []) {
    if (['toggle', 'toggle-on', 'toggle-off'].includes(action.name)) {
      ctx.usedActions.add(action.name);
    }
  }
}

function powerHead(device, prop, options = {}) {
  const orb = prop
    ? el(
        'button',
        {
          class: 'orb',
          type: 'button',
          title: '开关',
          dataset: { paintPower: prop.name },
          onclick: () => toggleProp(device, prop.name),
        },
        icon('power'),
      )
    : el('span', { class: 'orb' }, icon(options.iconName || 'power'));

  const status = prop
    ? el(
        'div',
        {
          class: 'hero-state',
          dataset: {
            boolLabel: prop.name,
            on: options.on || '已开启',
            off: options.off || '已关闭',
          },
        },
        '—',
      )
    : el('div', { class: 'hero-state' }, options.title || '');

  const hint = el('div', { class: 'hero-hint' }, options.hint || '');
  return el('div', { class: 'hero-power' }, orb, el('div', { class: 'orb-text' }, status, hint));
}

function controlRow(label, content) {
  const row = el('div', { class: 'control-row' });
  if (label) row.append(el('span', { class: 'control-label' }, label));
  row.append(content);
  return row;
}

function metricBlock(name, prop, label, unit) {
  return el(
    'div',
    { class: 'metric' },
    el(
      'div',
      { class: 'metric-value' },
      el('span', { dataset: { value: name } }, '—'),
      unit ? el('span', { class: 'unit' }, unit) : null,
    ),
    el('div', { class: 'metric-label' }, label || zhLabel(prop)),
  );
}

function statBlock(name, prop, label, unit) {
  const suffix = unit ?? unitFor(name);
  return el(
    'div',
    { class: 'stat' },
    el(
      'div',
      { class: 'stat-value' },
      el('span', { dataset: { value: name } }, '—'),
      suffix ? el('span', { class: 'unit' }, suffix) : null,
    ),
    el('div', { class: 'stat-label' }, label || zhLabel(prop)),
  );
}

function segmented(device, prop) {
  const row = el('div', { class: 'segmented' });
  for (const item of prop.value_list || []) {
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

function toggleChip(device, prop, label, iconName, labels = {}) {
  const content = labels.on
    ? el(
        'span',
        { dataset: { boolLabel: prop.name, on: labels.on, off: labels.off || label } },
        label,
      )
    : label;
  return el(
    'button',
    {
      class: 'chip-toggle',
      type: 'button',
      dataset: { activeFor: prop.name },
      onclick: () => toggleProp(device, prop.name),
    },
    iconName ? icon(iconName) : null,
    content,
  );
}

function valueStepper(device, prop, step, unit) {
  return el(
    'div',
    { class: 'stepper' },
    el(
      'button',
      { class: 'stepper-btn', type: 'button', title: '减少', onclick: () => adjustProp(device, prop.name, -step) },
      icon('minus'),
    ),
    el(
      'div',
      { class: 'stepper-value' },
      el('span', { dataset: { value: prop.name } }, '—'),
      el('span', { class: 'unit' }, unit),
    ),
    el(
      'button',
      { class: 'stepper-btn', type: 'button', title: '增加', onclick: () => adjustProp(device, prop.name, step) },
      icon('plus'),
    ),
  );
}

function rangeBlock(device, prop, options = {}) {
  const range = prop.range || [];
  const min = range[0] ?? 0;
  const max = range[1] ?? 100;
  const step = range[2] ?? 1;
  const unit = options.unit || '';
  const current = getVal(device.did, prop.name);

  const value = el(
    'span',
    { class: 'value', dataset: { value: prop.name } },
    current === undefined ? '—' : formatValue(prop.name, current, prop),
  );
  const input = el('input', {
    type: 'range',
    class: `range ${options.cls || ''}`.trim(),
    min,
    max,
    step,
    dataset: { sync: prop.name },
  });
  input.value =
    current === undefined
      ? Math.round((min + max) / 2 / step) * step
      : current;

  input.addEventListener('input', () => {
    value.textContent = formatValue(prop.name, Number(input.value), prop);
  });
  input.addEventListener('change', () => writePropValue(device, prop.name, Number(input.value)));

  const block = el(
    'div',
    { class: 'slider-block' },
    el(
      'div',
      { class: 'slider-head' },
      el('span', {}, options.label || zhLabel(prop)),
      el('span', {}, value, unit ? el('span', { class: 'unit' }, unit) : null),
    ),
    input,
    el(
      'div',
      { class: 'slider-scale' },
      el('span', {}, `${min}${unit}`),
      el('span', {}, `${max}${unit}`),
    ),
  );

  if (options.presets) {
    const presets = el('div', { class: 'presets' });
    for (const [presetValue, label] of options.presets) {
      if (presetValue < min || presetValue > max) continue;
      presets.append(
        el(
          'button',
          {
            class: 'preset',
            type: 'button',
            onclick: () => writePropValue(device, prop.name, presetValue),
          },
          label,
        ),
      );
    }
    block.append(presets);
  }

  return block;
}

function heroAction(device, def, label, iconName, refresh = [], cls = '', before = null) {
  return el(
    'button',
    {
      class: `action-btn ${cls}`.trim(),
      type: 'button',
      onclick: async () => {
        if (before) await before();
        return runAction(device, def.name, { refresh });
      },
    },
    icon(iconName),
    label,
  );
}

function updateComfort(device) {
  const node = document.querySelector('[data-comfort]');
  if (!node) return;
  const temp = Number(getVal(device.did, 'temperature'));
  const humidity = Number(getVal(device.did, 'relative-humidity'));
  if (!Number.isFinite(temp) && !Number.isFinite(humidity)) {
    node.textContent = '体感 · 等待数据';
    return;
  }
  let label = '舒适';
  if (Number.isFinite(humidity) && humidity < 35) label = '偏干';
  else if (Number.isFinite(humidity) && humidity > 70) label = '偏湿';
  else if (Number.isFinite(temp) && temp < 18) label = '偏凉';
  else if (Number.isFinite(temp) && temp > 28) label = '偏热';
  node.textContent = `体感 · ${label}`;
}

export function heroLight(device, info, ctx) {
  const on = ctx.prop('on') || findPower(info);
  const brightness = ctx.prop('brightness');
  const colorTemp = ctx.prop('color-temperature');
  ctx.use(on && on.name, 'brightness', 'color-temperature');
  markToggleActions(ctx, info);

  const hint = brightness
    ? el(
        'span',
        {},
        '亮度 ',
        el('span', { dataset: { value: 'brightness' } }, '—'),
        el('span', { class: 'unit' }, '%'),
      )
    : '轻触开关';

  const hero = el('section', {
    class: 'hero hero-light',
    dataset: on ? { powerHero: on.name } : {},
  });
  hero.append(
    powerHead(device, on, { on: '已开启', off: '已关闭', hint, iconName: 'light' }),
  );
  if (brightness) {
    hero.append(rangeBlock(device, brightness, { label: '亮度', unit: '%' }));
  }
  if (colorTemp) {
    hero.append(
      rangeBlock(device, colorTemp, {
        label: '色温',
        unit: 'K',
        cls: 'ct',
        presets: [
          [3000, '暖光'],
          [4000, '自然'],
          [6000, '白光'],
        ],
      }),
    );
  }
  return hero;
}

export function heroSensor(device, info, ctx) {
  const temp = ctx.prop('temperature');
  const humidity = ctx.prop('relative-humidity');
  const battery = ctx.prop('battery-level');
  ctx.use('temperature', 'relative-humidity', 'battery-level');
  state.heroRefresh = () => updateComfort(device);

  const hero = el('section', { class: 'hero hero-sensor' });
  const grid = el('div', { class: 'metric-grid' });
  if (temp) grid.append(metricBlock('temperature', temp, '温度', '°C'));
  if (humidity) grid.append(metricBlock('relative-humidity', humidity, '湿度', '%'));
  hero.append(grid);

  const extra = el('div', { class: 'hero-extra' });
  if (battery) {
    extra.append(
      el(
        'span',
        { class: 'chip' },
        icon('battery'),
        '电量 ',
        el('b', { dataset: { value: 'battery-level' } }, '—'),
        el('span', { class: 'unit' }, '%'),
      ),
    );
  }
  extra.append(el('span', { class: 'chip', dataset: { comfort: '' } }, '体感 · —'));
  hero.append(extra);
  return hero;
}

function acChoice(prop, ...labels) {
  const wanted = labels.map((label) => String(label).toLowerCase());
  return ((prop && prop.value_list) || []).find((item) =>
    [item.description, item.desc_zh_cn]
      .filter(Boolean)
      .some((label) => wanted.includes(String(label).toLowerCase())),
  );
}

/** One-tap AC presets; each one is a single batched write. */
function acPresets({ power, mode, target, fan, sleep }) {
  if (!power || !mode || !target) return [];
  const cool = acChoice(mode, 'Cool', '制冷');
  const dry = acChoice(mode, 'Dry', '除湿');
  const auto = acChoice(fan, 'Auto', '自动');
  const level1 = acChoice(fan, 'Level1', '一档');
  const range = Array.isArray(target.range) ? target.range : null;
  const clamp = (value) =>
    range ? Math.min(range[1], Math.max(range[0], value)) : value;
  const preset = (label, modeItem, temperature, fanItem, sleepOn = false) => {
    const entries = [[power.name, true]];
    if (modeItem) entries.push([mode.name, modeItem.value]);
    entries.push([target.name, clamp(temperature)]);
    if (fan && fanItem) entries.push([fan.name, fanItem.value]);
    if (sleep && sleepOn) entries.push([sleep.name, true]);
    return { label, entries };
  };
  return [
    cool && preset('制冷 26°', cool, 26, auto),
    dry && preset('除湿 24°', dry, 24, auto),
    cool && sleep && preset('睡眠 27°', cool, 27, level1, true),
  ].filter(Boolean);
}

export function heroAirConditioner(device, info, ctx) {
  const power = findPower(info);
  const mode = ctx.prop('mode');
  const target = ctx.prop('target-temperature');
  const targetHumidity = ctx.prop('target-humidity');
  const fan = ctx.prop('fan-level');
  const swing = ctx.prop('vertical-swing');
  const angle = ctx.prop('vertical-angle');
  const eco = ctx.prop('eco');
  const sleep = ctx.prop('sleep-mode');
  const heater = ctx.prop('heater');
  const dryer = ctx.prop('dryer');
  const alarm = ctx.prop('alarm');
  const indicator =
    ctx.prop('on-6') ||
    (info.properties || []).find(
      (prop) => prop.service === 'indicator-light' && prop.type === 'bool',
    ) ||
    null;
  const aiTemp = ctx.prop('temp-ctrl');
  const aiSleep = ctx.prop('smart-sleep-ctrl');
  const ambientTemp = ctx.prop('temperature');
  const ambientHumidity = ctx.prop('relative-humidity');
  const outdoorTemp = ctx.prop('outdoor-temp');
  const electricity = ctx.prop('electricity');

  ctx.use(
    power && power.name,
    'mode',
    'target-temperature',
    'target-humidity',
    'fan-level',
    'vertical-swing',
    'vertical-angle',
    'eco',
    'sleep-mode',
    'heater',
    'dryer',
    indicator && indicator.name,
    'alarm',
    'temp-ctrl',
    'smart-sleep-ctrl',
    'temperature',
    'relative-humidity',
    'outdoor-temp',
    'electricity',
  );

  const hint = el(
    'span',
    {},
    el('span', { dataset: { value: 'mode' } }, '—'),
    ' · 目标 ',
    el('span', { dataset: { value: 'target-temperature' } }, '—'),
    el('span', { class: 'unit' }, '°C'),
  );

  const hero = el('section', {
    class: 'hero hero-air-conditioner',
    dataset: power ? { powerHero: power.name } : {},
  });
  hero.append(powerHead(device, power, { on: '运行中', off: '已关闭', hint, iconName: 'snowflake' }));

  if (target) {
    const step = (target.range && target.range[2]) || 0.5;
    hero.append(valueStepper(device, target, step, '°C'));
  }
  if (mode && mode.value_list) hero.append(controlRow('模式', segmented(device, mode)));
  if (fan && fan.value_list) hero.append(controlRow('风速', segmented(device, fan)));
  if (angle && angle.value_list) hero.append(controlRow('摆风角度', segmented(device, angle)));

  const presets = acPresets({ power, mode, target, fan, sleep });
  if (presets.length) {
    const actions = el('div', { class: 'actions' });
    for (const preset of presets) {
      actions.append(
        el(
          'button',
          {
            class: 'action-btn',
            type: 'button',
            onclick: () => writeMany(device, preset.entries),
          },
          icon('bolt'),
          preset.label,
        ),
      );
    }
    hero.append(controlRow('快捷', actions));
  }

  const toggles = el('div', { class: 'control-row' });
  if (swing) toggles.append(toggleChip(device, swing, '扫风', 'fan'));
  if (eco) toggles.append(toggleChip(device, eco, '节能', 'bolt'));
  if (sleep) toggles.append(toggleChip(device, sleep, '睡眠', 'moon'));
  if (heater) toggles.append(toggleChip(device, heater, '辅热', 'bolt'));
  if (dryer) toggles.append(toggleChip(device, dryer, '干燥', 'drop'));
  if (aiTemp) toggles.append(toggleChip(device, aiTemp, 'AI 控温', 'sparkles'));
  if (aiSleep) toggles.append(toggleChip(device, aiSleep, 'AI 睡眠', 'sparkles'));
  if (indicator) toggles.append(toggleChip(device, indicator, '屏显', 'light'));
  if (alarm) toggles.append(toggleChip(device, alarm, '提示音', 'bell'));
  if (toggles.childElementCount) hero.append(toggles);

  if (targetHumidity) {
    hero.append(
      rangeBlock(device, targetHumidity, {
        label: '目标湿度',
        unit: '%',
        presets: [
          [40, '40%'],
          [50, '50%'],
          [60, '60%'],
          [70, '70%'],
        ],
      }),
    );
  }

  const stats = el('div', { class: 'stats' });
  if (ambientTemp) stats.append(statBlock('temperature', ambientTemp, '室内温度', '°C'));
  if (ambientHumidity) stats.append(statBlock('relative-humidity', ambientHumidity, '室内湿度', '%'));
  if (outdoorTemp) stats.append(statBlock('outdoor-temp', outdoorTemp, '室外温度', '°C'));
  if (electricity) stats.append(statBlock('electricity', electricity, '累计耗电', 'kWh'));
  if (stats.childElementCount) hero.append(stats);
  return hero;
}

export function heroPlug(device, info, ctx) {
  const power = findPower(info);
  const names = ['electric-power', 'voltage', 'electric-current', 'temperature', 'power-consumption'];
  const statsProps = names.map((name) => ctx.prop(name)).filter(Boolean);
  ctx.use(power && power.name, ...statsProps.map((prop) => prop.name));
  markToggleActions(ctx, info);

  const hero = el('section', {
    class: 'hero hero-plug',
    dataset: power ? { powerHero: power.name } : {},
  });
  hero.append(
    powerHead(device, power, {
      on: '通电中',
      off: '已断电',
      hint: '电源通断与用电统计',
      iconName: 'plug',
    }),
  );

  const stats = el('div', { class: 'stats' });
  for (const prop of statsProps) {
    stats.append(statBlock(prop.name, prop, zhLabel(prop), unitFor(prop.name)));
  }
  if (stats.childElementCount) hero.append(stats);
  return hero;
}

export function heroSwitch(device, info, ctx) {
  const power = findPower(info);
  const indicator = ctx.prop('indicator-light');
  ctx.use(power && power.name, 'indicator-light');
  markToggleActions(ctx, info);

  const hero = el('section', {
    class: 'hero hero-switch',
    dataset: power ? { powerHero: power.name } : {},
  });
  hero.append(
    powerHead(device, power, {
      on: '已开启',
      off: '已关闭',
      hint: '墙面开关 · 轻触切换',
      iconName: 'toggle',
    }),
  );
  if (indicator && indicator.value_list) {
    hero.append(controlRow('指示灯', segmented(device, indicator)));
  }
  return hero;
}

export function heroHood(device, info, ctx) {
  const power = ctx.prop('on-2') || findPower(info);
  const fan = ctx.prop('fan-level');
  const delay = ctx.prop('off-delay-time');
  const light =
    ctx.prop('on-4') ||
    (info.properties || []).find(
      (prop) => prop.service === 'light' && prop.type === 'bool' && writable(prop),
    ) ||
    null;
  ctx.use(power && power.name, 'fan-level', 'off-delay-time', light && light.name);
  markToggleActions(ctx, info);

  const hero = el('section', {
    class: 'hero hero-hood',
    dataset: power ? { powerHero: power.name } : {},
  });
  hero.append(
    powerHead(device, power, {
      on: '运行中',
      off: '已关闭',
      hint: '厨房排烟',
      iconName: 'fan',
    }),
  );
  if (fan && fan.value_list) hero.append(controlRow('风速', segmented(device, fan)));
  if (light) {
    hero.append(controlRow('', toggleChip(device, light, '照明', 'light', { on: '照明已开', off: '照明已关' })));
  }
  if (delay) {
    hero.append(
      rangeBlock(device, delay, {
        label: '延时关机',
        unit: '分',
        presets: [
          [0, '立即'],
          [3, '3 分'],
          [5, '5 分'],
          [9, '9 分'],
        ],
      }),
    );
  }
  return hero;
}

export function heroAirFryer(device, info, ctx) {
  const status = ctx.prop('status');
  const targetTemp = ctx.prop('target-temperature');
  const targetTime = ctx.prop('target-time');
  const leftTime = ctx.prop('left-time');
  const fault = ctx.prop('fault');
  ctx.use('status', 'target-temperature', 'target-time', 'left-time', 'fault');

  const hero = el('section', { class: 'hero hero-air-fryer' });
  const orb = el('span', { class: 'orb' }, icon('fryer'));
  const hintNode = el(
    'div',
    { class: 'hero-hint' },
    leftTime ? '烹饪进行中' : '设置温度与时间后开始',
  );
  hero.append(
    el(
      'div',
      { class: 'hero-power' },
      orb,
      el(
        'div',
        { class: 'orb-text' },
        status
          ? el('div', { class: 'hero-state', dataset: { value: 'status' } }, '—')
          : el('div', { class: 'hero-state' }, '空气炸锅'),
        hintNode,
      ),
    ),
  );

  if (targetTemp) hero.append(valueStepper(device, targetTemp, 5, '°C'));
  if (targetTime) hero.append(valueStepper(device, targetTime, 5, '分'));

  const actions = el('div', { class: 'control-row' });
  const allActions = info.actions || [];
  for (const action of allActions) {
    if (action.name.startsWith('start-cook')) ctx.usedActions.add(action.name);
  }
  const start = allActions.find((action) => action.name.startsWith('start-cook'));
  let startBtn = null;
  if (start) {
    startBtn = heroAction(device, start, '开始烹饪', 'play', ['status', 'left-time']);
    actions.append(startBtn);
  }
  const pause = allActions.find((action) => action.name === 'pause');
  let pauseBtn = null;
  if (pause) {
    ctx.usedActions.add(pause.name);
    pauseBtn = heroAction(device, pause, '暂停', 'pause', ['status']);
    actions.append(pauseBtn);
  }
  const resume = allActions.find((action) => action.name === 'resume-cook');
  let resumeBtn = null;
  if (resume) {
    ctx.usedActions.add(resume.name);
    resumeBtn = heroAction(device, resume, '继续', 'play', ['status']);
    actions.append(resumeBtn);
  }
  const cancel = allActions.find((action) => action.name === 'cancel-cooking');
  let cancelBtn = null;
  if (cancel) {
    ctx.usedActions.add(cancel.name);
    cancelBtn = heroAction(device, cancel, '取消', 'power', ['status', 'left-time'], 'warn');
    actions.append(cancelBtn);
  }
  if (actions.childElementCount) hero.append(actions);

  // 0 关机 / 1 待机 / 2 暂停 / 3 预约中 / 4 烹饪中 / 5 预热中
  const syncActions = () => {
    const raw = getVal(device.did, 'status');
    const value = raw === undefined ? 1 : Number(raw);
    const idle = value === 0 || value === 1;
    const paused = value === 2;
    orb.classList.toggle('on', value >= 2);
    if (idle) {
      hintNode.textContent = '设置温度与时间后开始';
    } else {
      const left = getVal(device.did, 'left-time');
      hintNode.textContent =
        left === undefined
          ? '烹饪进行中'
          : `剩余 ${formatValue('left-time', left, leftTime)} 分`;
    }
    if (startBtn) startBtn.hidden = !idle;
    if (pauseBtn) pauseBtn.hidden = idle || paused;
    if (resumeBtn) resumeBtn.hidden = !paused;
    if (cancelBtn) cancelBtn.hidden = idle;
  };
  syncActions();
  state.heroRefresh = syncActions;

  if (fault) {
    hero.append(
      el(
        'div',
        { class: 'hero-extra' },
        el('span', { class: 'chip' }, '故障 ', el('b', { dataset: { value: 'fault' } }, '—')),
      ),
    );
  }
  return hero;
}

export function heroScale(device, info, ctx) {
  const weight = ctx.prop('weight-result');
  const status = ctx.prop('status');
  const battery = ctx.prop('battery-status');
  ctx.use('weight-result', 'status', 'battery-status');

  const hero = el('section', { class: 'hero hero-scale' });
  const stateNode = el('div', { class: 'hero-state' }, '等待称重');
  hero.append(
    el(
      'div',
      { class: 'hero-power' },
      el('span', { class: 'orb on' }, icon('scale')),
      el(
        'div',
        { class: 'orb-text' },
        stateNode,
        el('div', { class: 'hero-hint' }, '赤脚上秤，数据需在米家 App 中绑定'),
      ),
    ),
  );

  let metricGrid = null;
  if (weight) {
    metricGrid = el(
      'div',
      { class: 'metric-grid' },
      el(
        'div',
        { class: 'metric' },
        el(
          'div',
          { class: 'metric-value' },
          el('span', { dataset: { value: 'weight-result' } }, '—'),
          el('span', { class: 'unit' }, 'kg'),
        ),
        el('div', { class: 'metric-label' }, '体重'),
      ),
    );
    hero.append(metricGrid);
  }

  const stats = el('div', { class: 'stats' });
  const statusStat = status ? statBlock('status', status, '状态', '') : null;
  const batteryStat = battery ? statBlock('battery-status', battery, '电量', '') : null;
  if (statusStat) stats.append(statusStat);
  if (batteryStat) stats.append(batteryStat);
  if (stats.childElementCount) hero.append(stats);

  // Keep the placeholder honest: a readable property may still return no value.
  const syncScale = () => {
    const value = getVal(device.did, 'weight-result');
    const waiting = value === undefined || value === null;
    stateNode.textContent = waiting ? '等待称重' : '称重结果';
    if (metricGrid) metricGrid.hidden = waiting;
    if (statusStat) statusStat.hidden = getVal(device.did, 'status') === undefined;
    if (batteryStat) batteryStat.hidden = getVal(device.did, 'battery-status') === undefined;
    stats.hidden = stats.children.length > 0 && [...stats.children].every((node) => node.hidden);
  };
  state.heroRefresh = syncScale;
  syncScale();
  return hero;
}

export function heroSpeaker(device, info, ctx) {
  const props = info.properties || [];
  const actions = info.actions || [];
  const findProp = (name, service) =>
    props.find((prop) => prop.name === name && (!service || prop.service === service)) ||
    props.find((prop) => prop.name === name) ||
    null;

  const volume = findProp('volume', 'speaker');
  const playing = findProp('playing-state', 'play-control');
  const status = props.find((prop) => prop.name === 'status' && prop.service !== 'clock') || null;
  const wake = actions.find((action) => action.name === 'wake-up') || null;
  // `on` usually belongs to the clock service on Xiaomi speakers, so only fall
  // back to it when the model has no wake-up action.
  const power = wake ? null : findPower(info);

  const speakerMutes = props.filter(
    (prop) => /^mute/.test(prop.name) && prop.service === 'speaker' && writable(prop),
  );
  const micMutes = props.filter(
    (prop) => /^mute/.test(prop.name) && prop.service === 'microphone' && writable(prop),
  );
  const mutes = [...speakerMutes, ...micMutes];
  // Models differ: some expose `mute-2` on the speaker service, others just
  // `mute`. Keep one reference for the "unmute before playing" helper.
  const speakerMute =
    speakerMutes[0] ||
    props.find((prop) => prop.name === 'mute' && writable(prop)) ||
    null;
  if (speakerMute && !mutes.includes(speakerMute)) mutes.unshift(speakerMute);

  const ensureAudible = async () => {
    if (!speakerMute) return;
    if (!isTruthy(getVal(device.did, speakerMute.name))) return;
    toast('正在取消音箱静音', false, 1400);
    // The speaker often ignores a mute write while it is idle/asleep; waking
    // it first makes the following write take effect on L05C-class models.
    if (wake) await runAction(device, wake.name, { quiet: true });
    const ok = await writePropValue(device, speakerMute.name, false, { quiet: true });
    if (ok) toast('已取消音箱静音', false, 1400);
  };

  ctx.use(
    volume && volume.name,
    playing && playing.name,
    status && status.name,
    power && power.name,
    ...mutes.map((prop) => prop.name),
  );
  // Clock-service properties (`on` / `status` / `fault`) are not speaker power.
  for (const prop of props) {
    if (prop.service === 'clock' && ['on', 'status', 'fault'].includes(prop.name)) {
      ctx.use(prop.name);
    }
  }
  if (wake) ctx.usedActions.add(wake.name);

  const hero = el('section', {
    class: 'hero hero-speaker',
    dataset: power ? { powerHero: power.name } : {},
  });

  let orbOnClick = null;
  let orbTitle = '小爱音箱';
  if (wake) {
    orbTitle = wake.description || '唤醒';
    orbOnClick = () => runAction(device, wake.name, { refresh: ['playing-state'] });
  } else if (power) {
    orbTitle = '开关';
    orbOnClick = () => toggleProp(device, power.name);
  }
  const orb = orbOnClick
    ? el(
        'button',
        {
          class: 'orb',
          type: 'button',
          title: orbTitle,
          dataset: power ? { paintPower: power.name } : {},
          onclick: orbOnClick,
        },
        icon('speaker'),
      )
    : el('span', { class: 'orb' }, icon('speaker'));

  const stateNode = el('div', { class: 'hero-state' }, '小爱音箱');
  const hintNode = el('div', { class: 'hero-hint' }, wake ? '语音助手 · 轻触唤醒' : '语音助手');
  hero.append(
    el('div', { class: 'hero-power' }, orb, el('div', { class: 'orb-text' }, stateNode, hintNode)),
  );

  const muteNote = el(
    'div',
    { class: 'mute-note', hidden: true },
    icon('volume'),
    el('span', {}, '音箱已静音，播放不会有声音'),
  );
  hero.append(muteNote);

  // Readable state differs by model: `playing-state` is often unavailable,
  // while volume and mute keep working, so fall back to those.
  const syncSpeaker = () => {
    const playingValue = getVal(device.did, playing ? playing.name : 'playing-state');
    const volumeValue = getVal(device.did, volume ? volume.name : 'volume');
    const powerValue = power ? getVal(device.did, power.name) : undefined;
    const volumeHint =
      volumeValue === undefined ? '语音助手' : `语音助手 · 音量 ${volumeValue}%`;
    const muted = speakerMute ? isTruthy(getVal(device.did, speakerMute.name)) : false;

    muteNote.hidden = !muted;
    orb.classList.toggle('muted', muted);
    if (muted) {
      stateNode.textContent = '已静音';
      hintNode.textContent = '点按下方「已静音」恢复声音';
      orb.classList.remove('on');
    } else if (isTruthy(playingValue)) {
      stateNode.textContent = '播放中';
      hintNode.textContent = '语音助手 · 正在播放';
      orb.classList.add('on');
    } else if (playingValue !== undefined) {
      stateNode.textContent = '待机';
      hintNode.textContent = volumeHint;
      orb.classList.remove('on');
    } else if (powerValue !== undefined) {
      stateNode.textContent = isTruthy(powerValue) ? '已开启' : '待机';
      hintNode.textContent = volumeHint;
      orb.classList.toggle('on', isTruthy(powerValue));
    } else {
      stateNode.textContent = '小爱音箱';
      hintNode.textContent = volumeHint === '语音助手' && wake ? '语音助手 · 轻触唤醒' : volumeHint;
      orb.classList.remove('on');
    }
  };
  state.heroRefresh = syncSpeaker;
  syncSpeaker();

  if (volume) hero.append(rangeBlock(device, volume, { label: '音量', unit: '%', cls: 'vol' }));

  if (mutes.length) {
    hero.append(
      controlRow(
        '',
        el(
          'div',
          { class: 'actions' },
          ...mutes.map((prop) => {
            const isMic = prop.service === 'microphone';
            const label = isMic
              ? '麦克风静音'
              : mutes.length > 1
                ? '扬声器静音'
                : '静音';
            return toggleChip(device, prop, label, isMic ? 'mic' : 'volume', {
              on: isMic ? '麦克风已静音' : mutes.length > 1 ? '扬声器已静音' : '已静音',
            });
          }),
        ),
      ),
    );
  }

  const playMusic = actions.find((action) => action.name === 'play-music') || null;
  const pauseAction = actions.find((action) => action.name === 'pause') || null;
  let paused = false;
  const transportRefresh = ['playing-state', 'status'];
  const startPlayback = async () => {
    await ensureAudible();
    paused = false;
  };

  const transport = el('div', { class: 'transport' });
  for (const [name, iconName, primary] of [
    ['previous', 'prev', false],
    ['play', 'play', true],
    ['pause', 'pause', false],
    ['stop', 'stop', false],
    ['next', 'next', false],
  ]) {
    const def = actions.find((action) => action.name === name);
    if (!def) continue;
    ctx.usedActions.add(name);

    let title = def.description || def.name;
    let onClick = () => runAction(device, def.name, { refresh: transportRefresh });
    if (name === 'play') {
      title = playMusic ? '播放 / 继续' : def.description || '播放';
      onClick = async () => {
        const wasPaused = paused;
        await startPlayback();
        const playingValue = playing ? getVal(device.did, playing.name) : undefined;
        // L05C cannot report playing-state and its `play` action only resumes
        // an existing session; start the default music source instead when we
        // have no evidence that something is already playing.
        const startMusic = playMusic && !wasPaused && !isTruthy(playingValue);
        paused = false;
        await runAction(device, startMusic ? playMusic.name : def.name, {
          refresh: transportRefresh,
        });
      };
    } else if (name === 'pause') {
      onClick = async () => {
        paused = true;
        await runAction(device, def.name, { refresh: transportRefresh });
      };
    } else if (name === 'stop') {
      onClick = async () => {
        const ok = await runAction(device, def.name, {
          quiet: true,
          quietError: true,
          refresh: transportRefresh,
        });
        if (ok) {
          paused = false;
          toast('已结束播放');
          return;
        }
        // Several Xiaomi speakers reject `stop` with -704220008; pausing is
        // the documented fallback and still silences playback.
        paused = true;
        const pausedOk = pauseAction
          ? await runAction(device, pauseAction.name, { quiet: true })
          : false;
        toast(pausedOk ? '该型号不支持结束播放，已暂停' : '结束播放失败', !pausedOk);
      };
    }

    transport.append(
      el(
        'button',
        {
          class: `round-btn ${primary ? 'primary' : ''}`.trim(),
          type: 'button',
          title,
          onclick: onClick,
        },
        icon(iconName),
      ),
    );
  }
  if (transport.childElementCount) hero.append(transport);

  const content = [];
  for (const [name, label, iconName] of [
    ['play-radio', '电台', 'radio'],
    ['play-music', '音乐', 'music'],
  ]) {
    const def = actions.find((action) => action.name === name);
    if (!def) continue;
    ctx.usedActions.add(name);
    content.push(heroAction(device, def, label, iconName, ['playing-state'], '', startPlayback));
  }
  if (content.length) {
    hero.append(controlRow('内容', el('div', { class: 'actions' }, ...content)));
  }

  const voice = voicePanel(device, info, ctx, startPlayback);
  if (voice) hero.append(voice);
  return hero;
}

/** Text input for Xiaomi speakers that expose `play-text` / `execute-text-directive`. */
function voicePanel(device, info, ctx, beforeSend = null) {
  const actions = info.actions || [];
  const acceptsText = (action) =>
    !Array.isArray(action.in) || action.in.length === 0 || action.in.includes('text-content');
  const playText = actions.find((action) => action.name === 'play-text' && acceptsText(action));
  const directive = actions.find(
    (action) => action.name === 'execute-text-directive' && acceptsText(action),
  );
  if (!playText && !directive) return null;
  for (const action of [playText, directive]) {
    if (action) ctx.usedActions.add(action.name);
  }

  const input = el('input', {
    class: 'voice-input',
    type: 'text',
    maxlength: '120',
    placeholder: '输入要让小爱播报的文字，或一条语音指令',
    'aria-label': '语音文字',
  });

  const send = async (action, values) => {
    const text = input.value.trim();
    if (!text) {
      input.focus();
      return;
    }
    if (beforeSend) await beforeSend();
    const ok = await runAction(device, action.name, {
      // Xiaomi actions take positional `value` arrays; the spec only names
      // the parameters for display.
      params: values(text),
      refresh: ['playing-state', 'status'],
    });
    if (ok) {
      input.value = '';
      input.focus();
    }
  };

  const buttons = el('div', { class: 'voice-actions' });
  if (playText) {
    buttons.append(
      el(
        'button',
        {
          class: 'action-btn',
          type: 'button',
          title: playText.description || '播报',
          onclick: () => send(playText, (text) => [text]),
        },
        icon('volume'),
        '播报',
      ),
    );
  }
  if (directive) {
    buttons.append(
      el(
        'button',
        {
          class: 'action-btn',
          type: 'button',
          title: directive.description || '执行指令',
          onclick: () => send(directive, (text) => [text, 0]),
        },
        icon('sparkles'),
        '执行指令',
      ),
    );
  }

  input.addEventListener('keydown', (event) => {
    if (event.key !== 'Enter') return;
    event.preventDefault();
    if (playText) send(playText, (text) => [text]);
    else if (directive) send(directive, (text) => [text, 0]);
  });

  return el(
    'div',
    { class: 'voice-block' },
    el(
      'div',
      { class: 'voice-head' },
      el('span', {}, '语音'),
      el('span', { class: 'voice-hint' }, '文字播报 / 自然语言指令'),
    ),
    el('div', { class: 'voice-form' }, input, buttons),
  );
}

export function heroTv(device, info, ctx) {
  const actions = info.actions || [];
  const findAction = (name) => actions.find((action) => action.name === name) || null;

  const volume = ctx.prop('volume');
  const mute = ctx.prop('mute');
  const playing = ctx.prop('state-playing');
  const input = ctx.prop('input-control');
  const sleep = ctx.prop('sleep-mode');
  ctx.use('state-playing', 'volume', 'mute', 'input-control', 'sleep-mode');
  for (const name of ['turn-on', 'turn-off']) {
    if (findAction(name)) ctx.usedActions.add(name);
  }

  // `state-playing` is a bool on some models and a 0/1/2 enum on others
  // (0 = playing, 1 = paused, 2 = stopped).
  const playingState = () => {
    const value = getVal(device.did, playing ? playing.name : 'state-playing');
    if (value === undefined) return 'unknown';
    if (playing && playing.type !== 'bool') {
      const hit = (playing.value_list || []).find((item) => String(item.value) === String(value));
      const label = hit ? labelOfItem(hit) : String(value);
      if (/播放|playing/i.test(label)) return 'playing';
      if (/暂停|pause/i.test(label)) return 'paused';
      if (/停止|stop/i.test(label)) return 'stopped';
      return 'unknown';
    }
    return isTruthy(value) ? 'playing' : 'stopped';
  };

  const hero = el('section', { class: 'hero hero-tv', dataset: { powerHero: 'state-playing' } });
  const stateNode = el('div', { class: 'hero-state' }, '—');
  const power = el(
    'button',
    {
      class: 'orb',
      type: 'button',
      title: '开机 / 关机',
      dataset: { paintPower: 'state-playing' },
      onclick: async () => {
        // A paused TV is still on, so only a known stopped/unknown state maps
        // to `turn-on`.
        const current = playingState();
        const name = current === 'playing' || current === 'paused' ? 'turn-off' : 'turn-on';
        ctx.usedActions.add('turn-on');
        ctx.usedActions.add('turn-off');
        await runAction(device, name, { refresh: ['state-playing', 'input-control'] });
      },
    },
    icon('power'),
  );
  hero.append(
    el(
      'div',
      { class: 'hero-power' },
      power,
      el(
        'div',
        { class: 'orb-text' },
        stateNode,
        el('div', { class: 'hero-hint' }, playing ? '电视遥控' : '电视遥控 · 点击开机'),
      ),
    ),
  );

  const syncTv = () => {
    switch (playingState()) {
      case 'playing':
        stateNode.textContent = '播放中';
        break;
      case 'paused':
        stateNode.textContent = '已暂停';
        break;
      case 'stopped':
        stateNode.textContent = playing && playing.type !== 'bool' ? '已停止' : '待机';
        break;
      default:
        stateNode.textContent = '—';
    }
  };
  state.heroRefresh = syncTv;
  syncTv();

  if (input && input.value_list) {
    hero.append(controlRow('信号源', segmented(device, input)));
  }
  if (volume) {
    // TVs report volume as 0–50 (model dependent), so the raw number reads
    // better than a percentage here.
    hero.append(rangeBlock(device, volume, { label: '音量', unit: '', cls: 'vol' }));
  }

  const volumeButtons = el('div', { class: 'actions' });
  for (const [name, label, iconName] of [
    ['press-volume-down', '音量 −', 'minus'],
    ['press-volume-up', '音量 +', 'plus'],
  ]) {
    const def = findAction(name);
    if (!def) continue;
    ctx.usedActions.add(name);
    volumeButtons.append(heroAction(device, def, label, iconName, ['volume']));
  }
  if (volumeButtons.childElementCount) {
    hero.append(controlRow('音量', volumeButtons));
  }

  const toggles = el('div', { class: 'control-row' });
  if (mute) toggles.append(toggleChip(device, mute, '静音', 'volume'));
  if (sleep) toggles.append(toggleChip(device, sleep, '睡眠模式', 'moon'));
  if (toggles.childElementCount) hero.append(toggles);

  // Prefer the play-control service; fall back to the remote-control keys on
  // models that only expose `press-*` actions.
  const play = findAction('play');
  const pause = findAction('pause');
  const playPause = findAction('press-play-pause');
  const pressPlay = findAction('press-play');
  const pressPause = findAction('press-pause');
  for (const name of ['play', 'pause', 'press-play', 'press-pause', 'press-play-pause']) {
    if (findAction(name)) ctx.usedActions.add(name);
  }
  const transport = el('div', { class: 'transport' });
  const transportBtn = (def, label, iconName, primary = false) =>
    el(
      'button',
      {
        class: `round-btn ${primary ? 'primary' : ''}`.trim(),
        type: 'button',
        title: def.description || label,
        onclick: () => runAction(device, def.name, { refresh: ['state-playing'] }),
      },
      icon(iconName),
    );
  if (play || pause) {
    if (play) transport.append(transportBtn(play, '播放', 'play', true));
    if (pause) transport.append(transportBtn(pause, '暂停', 'pause'));
  } else if (playPause) {
    transport.append(transportBtn(playPause, '播放 / 暂停', 'play', true));
  } else {
    if (pressPlay) transport.append(transportBtn(pressPlay, '播放', 'play', true));
    if (pressPause) transport.append(transportBtn(pressPause, '暂停', 'pause'));
  }
  if (transport.childElementCount) hero.append(transport);

  const pad = el('div', { class: 'remote-pad' });
  for (const [name, iconName, area] of [
    ['press-up', 'up', 'up'],
    ['press-left', 'left', 'left'],
    ['press-ok', 'ok', 'ok'],
    ['press-right', 'right', 'right'],
    ['press-down', 'down', 'down'],
  ]) {
    const def = findAction(name);
    if (!def) continue;
    ctx.usedActions.add(name);
    pad.append(
      el(
        'button',
        {
          class: `remote-btn ${area}`,
          type: 'button',
          title: def.description || name,
          onclick: () => runAction(device, name, { refresh: ['state-playing'] }),
        },
        icon(iconName),
      ),
    );
  }

  const side = el('div', { class: 'remote-side' });
  for (const [name, label, iconName] of [
    ['press-home', '主页', 'home'],
    ['press-menu', '菜单', 'menu'],
    ['press-settings', '设置', 'settings'],
    ['press-back', '返回', 'back'],
  ]) {
    const def = findAction(name);
    if (!def) continue;
    ctx.usedActions.add(name);
    side.append(heroAction(device, def, label, iconName, ['state-playing']));
  }

  if (pad.childElementCount || side.childElementCount) {
    hero.append(el('div', { class: 'remote' }, pad, side));
  }

  const command = tvCommandPanel(device, info, ctx);
  if (command) hero.append(command);
  return hero;
}

/** `message-router post` accepts a raw text request (e.g. 播放《…》/ 熄屏). */
function tvCommandPanel(device, info, ctx) {
  const post = (info.actions || []).find((action) => action.name === 'post');
  if (!post) return null;
  ctx.usedActions.add(post.name);
  const param = Array.isArray(post.in) && post.in.length ? post.in[0] : 'request';

  const input = el('input', {
    class: 'voice-input',
    type: 'text',
    maxlength: '200',
    placeholder: '例如：播放《庆余年》 / 熄屏 / 打开爱奇艺',
    'aria-label': `文字指令（${param}）`,
  });
  const response = el('div', { class: 'command-response', hidden: true, 'aria-live': 'polite' });

  const send = async () => {
    const text = input.value.trim();
    if (!text) {
      input.focus();
      return;
    }
    const result = await runAction(device, post.name, {
      params: [text],
      quiet: true,
      refresh: ['state-playing'],
    });
    response.hidden = false;
    if (!result) {
      response.textContent = '发送失败';
      return;
    }
    const out = result.out;
    let textOut = '';
    if (Array.isArray(out)) textOut = out.map((item) => String(item)).join(' · ');
    else if (out !== undefined && out !== null) textOut = String(out);
    response.textContent = textOut || '指令已发送';
    input.value = '';
    input.focus();
  };

  input.addEventListener('keydown', (event) => {
    if (event.key !== 'Enter') return;
    event.preventDefault();
    send();
  });

  return el(
    'div',
    { class: 'voice-block' },
    el(
      'div',
      { class: 'voice-head' },
      el('span', {}, '文字指令'),
      el('span', { class: 'voice-hint' }, 'message-router 原样发送'),
    ),
    el(
      'div',
      { class: 'voice-form' },
      input,
      el(
        'div',
        { class: 'voice-actions' },
        el(
          'button',
          { class: 'action-btn', type: 'button', title: post.description || '发送', onclick: send },
          icon('sparkles'),
          '发送',
        ),
      ),
    ),
    response,
  );
}

export function heroDoorbell(device, info, ctx) {
  const motion = ctx.prop('motion-detection');
  const night = ctx.prop('night-shot');
  const eco = ctx.prop('eco');
  ctx.use('motion-detection', 'night-shot', 'eco');

  const hero = el('section', { class: 'hero hero-doorbell' });
  const stateNode = el('div', { class: 'hero-state' }, '门口监控');
  hero.append(
    el(
      'div',
      { class: 'hero-power' },
      el('span', { class: 'orb on' }, icon('bell')),
      el(
        'div',
        { class: 'orb-text' },
        stateNode,
        el('div', { class: 'hero-hint' }, '移动侦测与夜视状态'),
      ),
    ),
  );

  const stats = el('div', { class: 'stats' });
  let motionStat = null;
  if (motion) {
    motionStat = el(
      'div',
      { class: 'stat' },
      el(
        'div',
        { class: 'stat-value', dataset: { boolLabel: 'motion-detection', on: '有人', off: '无人' } },
        '—',
      ),
      el('div', { class: 'stat-label' }, '移动侦测'),
    );
    stats.append(motionStat);
  }
  const nightStat = night ? statBlock('night-shot', night, '夜视模式', '') : null;
  const ecoStat = eco ? statBlock('eco', eco, '省电模式', '') : null;
  if (nightStat) stats.append(nightStat);
  if (ecoStat) stats.append(ecoStat);
  if (stats.childElementCount) hero.append(stats);

  // Many accounts never report these properties, so keep the rows (and a
  // manual refresh) instead of leaving the card almost empty.
  const refreshNames = ['motion-detection', 'night-shot', 'eco'];
  const refreshText = el('span', {}, '刷新状态');
  const refresh = el(
    'button',
    {
      class: 'action-btn',
      type: 'button',
      onclick: async () => {
        if (refresh.disabled) return;
        refresh.disabled = true;
        refreshText.textContent = '刷新中…';
        try {
          let updated = 0;
          for (const name of refreshNames) {
            if (!state.selected || state.selected.did !== device.did) return;
            const value = await readProp(device, name);
            if (value !== undefined) updated += 1;
          }
          if (updated === refreshNames.length) {
            toast('门铃状态已更新', false, 1600);
            return;
          }
          // Battery cameras sleep; a failed read usually still wakes them, so
          // ask the user to tap again rather than blocking for a slow retry.
          toast(
            `已更新 ${updated}/${refreshNames.length} 项，设备休眠时可能超时，可稍后再试`,
            true,
            3200,
          );
        } finally {
          refresh.disabled = false;
          refreshText.textContent = '刷新状态';
        }
      },
    },
    icon('refresh'),
    refreshText,
  );
  hero.append(controlRow('', el('div', { class: 'actions' }, refresh)));

  const syncDoorbell = () => {
    const motionValue = getVal(device.did, 'motion-detection');
    if (motionValue === undefined) {
      stateNode.textContent = '门口监控';
    } else {
      stateNode.textContent = isTruthy(motionValue) ? '检测到移动' : '守候中';
    }
  };
  state.heroRefresh = syncDoorbell;
  syncDoorbell();
  return hero;
}

export function heroGeneric(device, info, ctx) {
  const meta = KIND[device.kind] || KIND.generic;
  return el(
    'section',
    { class: 'hero hero-generic' },
    el(
      'div',
      { class: 'hero-power' },
      el('span', { class: 'orb on' }, icon(meta.icon)),
      el(
        'div',
        { class: 'orb-text' },
        el('div', { class: 'hero-state' }, device.name || device.did),
        el('div', { class: 'hero-hint' }, `${meta.blurb} · 暂无专用模板`),
      ),
    ),
  );
}

export const HEROES = {
  light: heroLight,
  'climate-sensor': heroSensor,
  'air-conditioner': heroAirConditioner,
  plug: heroPlug,
  switch: heroSwitch,
  hood: heroHood,
  'air-fryer': heroAirFryer,
  scale: heroScale,
  speaker: heroSpeaker,
  tv: heroTv,
  doorbell: heroDoorbell,
  generic: heroGeneric,
};
