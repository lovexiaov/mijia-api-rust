import { $, api, el, icon, state, toast } from './core.js';

const STORAGE_KEY = 'mijia-ai-conversation';
const EXAMPLES = [
  '列出我家的所有设备',
  '现在各个插座的开关状态？',
  '把书房插座关掉',
  '有哪些可以运行的场景？',
];

let open = false;
let busy = false;
let messages = [];
let display = [];
let pending = [];
let panel = null;
let config = null;
let presets = [];

function loadHistory() {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    const data = raw ? JSON.parse(raw) : {};
    messages = Array.isArray(data.messages) ? data.messages.slice(-60) : [];
    display = Array.isArray(data.display) ? data.display.slice(-80) : [];
    pending = Array.isArray(data.pending) ? data.pending : [];
  } catch {
    messages = [];
    display = [];
    pending = [];
  }
}

function saveHistory() {
  try {
    localStorage.setItem(
      STORAGE_KEY,
      JSON.stringify({ messages: messages.slice(-60), display: display.slice(-80), pending }),
    );
  } catch {
    /* private mode / storage full: history is best-effort */
  }
}

function scrollToEnd() {
  const log = panel && panel.querySelector('.ai-log');
  if (log) log.scrollTop = log.scrollHeight;
}

function renderEmpty(log) {
  const box = el('div', { class: 'ai-empty' });
  box.append(icon('sparkles'));
  box.append(el('h3', {}, '你好，我是米家助手'));
  box.append(el('p', {}, '试着问我：'));
  for (const example of EXAMPLES) {
    box.append(
      el('button', {
        type: 'button',
        onclick: () => {
          panel.querySelector('.ai-input').value = example;
          send();
        },
      }, example),
    );
  }
  log.append(box);
}

function toolCard(entry) {
  const status = entry.status || 'ok';
  const label = { ok: '成功', error: '失败', simulated: '模拟', pending: '待确认' }[status] || status;
  const details = el('details', { class: 'ai-tool' });
  const summary = el('summary');
  summary.append(icon('bolt'));
  summary.append(el('span', { class: 'name' }, entry.summary || entry.name));
  summary.append(el('span', { class: `status ${status}` }, label));
  details.append(summary);
  details.append(el('pre', {}, JSON.stringify(entry.result ?? {}, null, 2)));
  return details;
}

function confirmCard(actions) {
  const box = el('div', { class: 'ai-confirm' });
  box.append(el('strong', {}, `以下 ${actions.length} 项操作需要确认`));
  const list = el('ul');
  for (const action of actions) list.append(el('li', {}, action.summary || action.name));
  box.append(list);
  const row = el('div', { class: 'actions' });
  row.append(el('button', { type: 'button', onclick: () => confirmPending(true) }, '确认执行'));
  row.append(el('button', { type: 'button', onclick: () => confirmPending(false) }, '取消'));
  box.append(row);
  return box;
}

function renderItem(item) {
  if (item.kind === 'tools') return toolCard(item.entries);
  if (item.kind === 'confirm') return confirmCard(item.actions);
  if (item.kind === 'confirm-cancel') {
    return el('div', { class: 'ai-msg assistant' }, '已取消，未执行任何操作。');
  }
  const cls = item.kind === 'error' ? 'error' : item.kind === 'user' ? 'user' : 'assistant';
  return el('div', { class: `ai-msg ${cls}` }, item.content);
}

function renderHistory() {
  const log = panel.querySelector('.ai-log');
  log.replaceChildren();
  if (!display.length) {
    renderEmpty(log);
    return;
  }
  for (const item of display) log.append(renderItem(item));
  scrollToEnd();
}

function setBusy(value) {
  busy = value;
  panel.querySelector('.ai-send').disabled = value;
  panel.querySelector('.ai-input').disabled = value;
}

function thinking(on) {
  const log = panel.querySelector('.ai-log');
  const old = log.querySelector('.ai-thinking');
  if (old) old.remove();
  if (!on) return;
  const node = el('div', { class: 'ai-thinking' });
  node.append(el('span', { class: 'dots' }, el('i'), el('i'), el('i')), el('span', {}, '正在理解…'));
  log.append(node);
  scrollToEnd();
}

function renderResponse(data) {
  messages = data.messages || messages;
  if (data.tool_calls && data.tool_calls.length) {
    display.push({ kind: 'tools', entries: data.tool_calls });
  }
  if (data.reply) display.push({ kind: 'assistant', content: data.reply });
  pending = data.pending || [];
  if (pending.length) display.push({ kind: 'confirm', actions: pending });
  saveHistory();
  renderHistory();
}

async function send() {
  if (busy) return;
  const input = panel.querySelector('.ai-input');
  const text = input.value.trim();
  if (!text) return;
  input.value = '';
  messages.push({ role: 'user', content: text });
  display.push({ kind: 'user', content: text });
  saveHistory();
  renderHistory();
  setBusy(true);
  thinking(true);
  try {
    const data = await api('/api/chat', {
      method: 'POST',
      body: JSON.stringify({ messages }),
    });
    renderResponse(data);
  } catch (error) {
    display.push({ kind: 'error', content: error.message || String(error) });
    messages.pop();
    saveHistory();
    renderHistory();
  } finally {
    thinking(false);
    setBusy(false);
    scrollToEnd();
  }
}

async function confirmPending(approved) {
  if (busy || !pending.length) return;
  const actions = pending;
  if (!approved) {
    pending = [];
    display = display.filter((item) => item.kind !== 'confirm');
    display.push({ kind: 'confirm-cancel' });
    const lastUser = [...messages].reverse().find((m) => m.role === 'user');
    if (lastUser) messages.push({ role: 'user', content: '取消刚才的操作' });
    setBusy(true);
    thinking(true);
    try {
      const data = await api('/api/chat', {
        method: 'POST',
        body: JSON.stringify({ messages, cancel: true }),
      });
      display = display.filter((item) => item.kind !== 'confirm-cancel');
      renderResponse(data);
    } catch {
      /* the local cancellation note stays visible */
    } finally {
      thinking(false);
      setBusy(false);
    }
    saveHistory();
    renderHistory();
    return;
  }
  setBusy(true);
  thinking(true);
  try {
    const data = await api('/api/chat', {
      method: 'POST',
      body: JSON.stringify({ messages, confirm_actions: actions }),
    });
    display = display.filter((item) => item.kind !== 'confirm');
    renderResponse(data);
  } catch (error) {
    display.push({ kind: 'error', content: error.message || String(error) });
    saveHistory();
    renderHistory();
  } finally {
    thinking(false);
    setBusy(false);
    scrollToEnd();
  }
}

function buildPanel() {
  const backdrop = el('div', { class: 'ai-backdrop', onclick: () => closeAssistant() });
  panel = el('div', { class: 'ai-panel', role: 'dialog', 'aria-label': 'AI 助手' });

  const head = el('div', { class: 'ai-head' });
  const title = el('div');
  title.append(
    el('h2', {}, icon('sparkles'), 'AI 助手'),
    el('p', {}, '用自然语言查询和控制设备'),
  );
  const headActions = el('div', { class: 'ai-head-actions' });
  headActions.append(
    el('button', {
      class: 'ai-settings-btn', type: 'button', 'aria-label': '模型设置',
      title: '模型设置', onclick: () => openSettings(),
    }, '⚙'),
    el('button', {
      class: 'ai-close', type: 'button', 'aria-label': '关闭',
      onclick: () => closeAssistant(),
    }, '×'),
  );
  head.append(title, headActions);
  panel.append(head);

  const mode = el('div', { class: `ai-mode ${state.dryRun ? 'sim' : 'live'}` });
  mode.append(
    el('span', { class: 'dot' }),
    el('span', {}, state.dryRun ? '模拟模式 · 写操作不会真的下发' : '真实设备 · 写操作需二次确认'),
  );
  panel.append(mode, el('div', { class: 'ai-log' }));

  const form = el('form', {
    class: 'ai-form',
    onsubmit: (event) => { event.preventDefault(); send(); },
  });
  const input = el('textarea', {
    class: 'ai-input', rows: '1', placeholder: '说点什么，例如：打开客厅插座',
    onkeydown: (event) => {
      if (event.key === 'Enter' && !event.shiftKey) {
        event.preventDefault();
        send();
      }
    },
  });
  form.append(input, el('button', { class: 'ai-send', type: 'submit', 'aria-label': '发送' }, icon('play')));
  panel.append(form);
  panel.append(el('div', { class: 'ai-foot' }, '对话仅保存在本机浏览器 · 设备操作以控制台实际状态为准'));

  document.body.append(backdrop, panel);
  document.body.classList.add('modal-open');
  renderHistory();
  input.focus();
}

// ---- Settings ------------------------------------------------------------

async function openSettings() {
  try {
    const data = await api('/api/ai/config');
    config = data;
    presets = Array.isArray(data.providers) ? data.providers : [];
  } catch (error) {
    toast(error.message || String(error), true);
    return;
  }
  const back = el('div', { class: 'ai-backdrop ai-settings-backdrop', onclick: () => closeSettings() });
  const box = el('div', { class: 'ai-settings', role: 'dialog', 'aria-label': 'AI 模型设置' });
  const head = el('div', { class: 'ai-head' });
  head.append(
    el('div', {}, el('h2', {}, 'AI 模型设置'), el('p', {}, '配置后立即生效，无需重启')),
    el('button', { class: 'ai-close', type: 'button', 'aria-label': '关闭',
      onclick: () => closeSettings() }, '×'),
  );
  box.append(head);

  const body = el('div', { class: 'ai-settings-body' });
  const source = el('p', { class: 'ai-source' },
    config.source === 'file' ? '当前配置：本机配置文件'
    : config.source === 'env' ? '当前配置：环境变量（保存后将写入本机文件）'
    : '当前未配置模型，请选择一个 provider 并填写 API Key');
  body.append(source);

  body.append(el('label', { class: 'ai-field' }, 'Provider 预设'));
  const select = el('select', { class: 'ai-select' });
  for (const preset of presets) {
    select.append(el('option', { value: preset.id }, preset.name));
  }
  const current = presets.find((item) => item.id === config.provider);
  select.value = current ? config.provider : 'custom';
  body.append(select);

  const baseField = el('input', { class: 'ai-input-field', type: 'text',
    placeholder: 'https://api.openai.com/v1', value: config.base_url || '' });
  const modelField = el('input', { class: 'ai-input-field', type: 'text',
    placeholder: '模型 id', value: config.model || '' });
  const keyField = el('input', { class: 'ai-input-field', type: 'password',
    placeholder: config.api_key_set ? `当前：${config.api_key}（留空保持不变）` : 'API Key',
    autocomplete: 'off' });
  body.append(el('label', { class: 'ai-field' }, 'Base URL'));
  body.append(baseField);
  body.append(el('label', { class: 'ai-field' }, '模型'));
  body.append(modelField);
  body.append(el('label', { class: 'ai-field' }, 'API Key'));
  body.append(keyField);
  if (current && current.key_hint) body.append(el('p', { class: 'ai-hint' }, current.key_hint));

  const kindsInput = el('input', { class: 'ai-input-field', type: 'text',
    placeholder: 'plug,switch（留空=不限制）',
    value: (config.write_kinds || []).join(',') });
  body.append(el('label', { class: 'ai-field' }, '允许写入的设备类型'));
  body.append(kindsInput);
  body.append(el('p', { class: 'ai-hint' }, '留空表示允许所有类型；写入在真实模式下仍需二次确认。'));

  select.onchange = () => {
    const preset = presets.find((item) => item.id === select.value);
    if (preset) {
      if (preset.base_url) baseField.value = preset.base_url;
      if (preset.model) modelField.value = preset.model;
      const hint = box.querySelector('.ai-hint');
      if (hint) hint.textContent = preset.key_hint || '';
    }
  };

  const foot = el('div', { class: 'ai-settings-foot' });
  const save = el('button', { class: 'ai-save', type: 'button' }, '保存');
  save.onclick = async () => {
    save.disabled = true;
    try {
      const payload = {
        provider: select.value,
        base_url: baseField.value.trim(),
        model: modelField.value.trim(),
        api_key: keyField.value.trim(),
        write_kinds: kindsInput.value.split(',').map((s) => s.trim()).filter(Boolean),
      };
      config = await api('/api/ai/config', { method: 'PUT', body: JSON.stringify(payload) });
      closeSettings();
      toast('AI 配置已保存');
      const mode = panel && panel.querySelector('.ai-mode');
      if (mode) mode.textContent = config.api_key_set ? '模型已配置 · 开始对话吧' : '未配置模型 · 请先设置';
    } catch (error) {
      toast(error.message || String(error), true);
      save.disabled = false;
    }
  };
  const reset = el('button', { class: 'ai-reset', type: 'button' }, '恢复环境变量');
  reset.onclick = async () => {
    try {
      config = await api('/api/ai/config', { method: 'PUT', body: JSON.stringify({ reset: true }) });
      closeSettings();
      toast('已恢复环境变量配置');
    } catch (error) { toast(error.message || String(error), true); }
  };
  foot.append(reset, save);
  box.append(body, foot);
  document.body.append(back, box);
}

function closeSettings() {
  const box = document.querySelector('.ai-settings');
  if (box) box.remove();
  const back = document.querySelector('.ai-settings-backdrop');
  if (back) back.remove();
}

export function openAssistant() {
  if (open) return;
  loadHistory();
  open = true;
  buildPanel();
  if (location.hash !== '#assistant') history.pushState(null, '', '#assistant');
}

export function closeAssistant() {
  if (!open) return;
  open = false;
  if (panel) panel.remove();
  const backdrop = document.querySelector('.ai-backdrop');
  if (backdrop) backdrop.remove();
  document.body.classList.remove('modal-open');
  panel = null;
  if (location.hash === '#assistant') history.pushState(null, '', '#');
}

export function clearHistory() {
  messages = [];
  display = [];
  pending = [];
  saveHistory();
  if (open) renderHistory();
}

export function isAssistantOpen() {
  return open;
}
