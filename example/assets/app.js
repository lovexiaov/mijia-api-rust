import {
  $,
  api,
  el,
  icon,
  readMany,
  seedValues,
  sortDevices,
  state,
  syncStatuses,
  toast,
  updateSyncButton,
} from './core.js';
import { goHome, openDevice, renderHome } from './views.js';
import { openLogin } from './login.js';
import {
  closeAssistant,
  openAssistant,
} from './assistant.js';

function renderLoading() {
  $('#view').replaceChildren(
    el(
      'div',
      { class: 'loading' },
      el('div', { class: 'sk tall' }),
      el('div', { class: 'sk' }),
      el('div', { class: 'sk' }),
    ),
  );
}

let fatalError = null;

function renderFatal(error, notify = true) {
  fatalError = error;
  const actions = [];
  if (!state.authAvailable) {
    actions.push(
      el(
        'button',
        {
          class: 'action-btn',
          type: 'button',
          onclick: () => openLogin({ onSuccess: refreshSession }),
        },
        icon('qr'),
        '扫码登录',
      ),
    );
  }
  $('#view').replaceChildren(
    el(
      'div',
      { class: 'empty' },
      el('div', { class: 'empty-icon' }, icon('info')),
      el('h2', {}, '无法加载设备'),
      el('p', {}, error.message || String(error)),
      actions.length ? el('div', { class: 'empty-actions' }, ...actions) : null,
    ),
  );
  if (notify) toast('无法连接 mijia-web', true);
}

function route() {
  if (location.hash === '#assistant') {
    openAssistant();
    return;
  }
  closeAssistant();
  const match = location.hash.match(/^#device=(.+)$/);
  if (match) {
    let key = match[1];
    try {
      key = decodeURIComponent(key);
    } catch {
      /* keep raw */
    }
    const device = state.devices.find(
      (item) => item.did === key || item.name === key,
    );
    if (device) {
      openDevice(device, false);
      return;
    }
    toast('设备不存在', true);
  }
  renderHome();
}

async function loadHealth() {
  const node = $('#health');
  if (!node) return;
  try {
    const info = await api('/api/health');
    state.authAvailable = info.available === true;
    state.dryRun = info.dry_run === true;
    node.textContent = `mijia-core ${info.version} · ABI v${info.abi}`;
    if (state.dryRun) node.textContent += ' · 试运行';
    if (!state.authAvailable) node.textContent += ' · 凭证不可用';
    const login = $('#login');
    if (login) login.hidden = state.authAvailable;
    // `/api/health` and `/api/devices` race at boot: the device error may be
    // painted before we know the credential is missing. Re-render it with the
    // login action once the health check confirms it.
    if (!state.authAvailable && fatalError) renderFatal(fatalError, false);
  } catch {
    node.textContent = 'mijia-core · 服务不可用';
  }
}

async function refreshSession() {
  await loadHealth();
  await loadData();
}

async function loadData() {
  renderLoading();
  fatalError = null;
  try {
    const [devices, scenes] = await Promise.all([
      api('/api/devices'),
      api('/api/scenes').catch(() => []),
    ]);
    state.devices = sortDevices(Array.isArray(devices) ? devices : []);
    for (const device of state.devices) seedValues(device.did, device.state);
    state.deviceByDid = new Map(state.devices.map((device) => [device.did, device]));
    state.scenes = Array.isArray(scenes) ? scenes : [];
    route();
  } catch (error) {
    renderFatal(error);
  }
}

function boot() {
  $('#ai-entry').addEventListener('click', () => openAssistant());

  $('#brand').addEventListener('click', (event) => {
    event.preventDefault();
    goHome(true);
  });

  const login = $('#login');
  if (login) {
    login.addEventListener('click', () => openLogin({ onSuccess: refreshSession }));
  }

  $('#sync').addEventListener('click', async () => {
    if (state.selected) {
      const names = [...(state.heroUsed || [])];
      if (!names.length) return;
      toast('正在刷新设备状态…');
      const stats = await readMany(state.selected, names);
      toast(`已刷新 · ${stats.requests} 次请求 · ${stats.ms} ms`, false, 1800);
      return;
    }
    await syncStatuses(true);
    updateSyncButton();
  });

  window.addEventListener('popstate', route);

  loadHealth();
  loadData();
}

if (document.readyState === 'loading') {
  document.addEventListener('DOMContentLoaded', boot);
} else {
  boot();
}
