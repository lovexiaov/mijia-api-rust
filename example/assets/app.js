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

function renderFatal(error) {
  $('#view').replaceChildren(
    el(
      'div',
      { class: 'empty' },
      el('div', { class: 'empty-icon' }, icon('info')),
      el('h2', {}, '无法加载设备'),
      el('p', {}, error.message || String(error)),
    ),
  );
  toast('无法连接 mijia-web', true);
}

function route() {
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
    node.textContent = `mijia-core ${info.version} · ABI v${info.abi}`;
    if (!info.available) node.textContent += ' · 凭证不可用';
  } catch {
    node.textContent = 'mijia-core · 服务不可用';
  }
}

async function loadData() {
  renderLoading();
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
  $('#brand').addEventListener('click', (event) => {
    event.preventDefault();
    goHome(true);
  });

  $('#sync').addEventListener('click', async () => {
    if (state.selected) {
      const names = [...(state.heroUsed || [])];
      if (!names.length) return;
      toast('正在刷新设备状态…');
      await readMany(state.selected, names);
      toast('已刷新');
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
