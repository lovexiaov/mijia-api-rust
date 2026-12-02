import { api, el, toast } from './core.js';

let activeClose = null;

/**
 * Show the QR login dialog. `onSuccess` runs after the credential is saved so
 * the caller can refresh `/api/health` and reload the device list.
 */
export function openLogin({ onSuccess } = {}) {
  if (activeClose) return;

  let generation = 0;
  let timer = null;
  let closed = false;

  const img = el('img', {
    class: 'login-qr',
    alt: '米家登录二维码',
    width: '220',
    height: '220',
  });
  const status = el('p', { class: 'login-status' }, '正在获取二维码…');
  const retry = el('button', { class: 'login-retry', type: 'button', hidden: true }, '刷新二维码');
  const spinner = el('span', { class: 'login-spinner', hidden: true });

  const stop = () => {
    generation += 1;
    if (timer) {
      clearTimeout(timer);
      timer = null;
    }
  };

  const close = () => {
    if (closed) return;
    closed = true;
    stop();
    activeClose = null;
    document.removeEventListener('keydown', onKey);
    document.body.classList.remove('modal-open');
    backdrop.remove();
  };

  const finish = (message) => {
    close();
    toast(message);
    if (typeof onSuccess === 'function') onSuccess();
  };

  const onKey = (event) => {
    if (event.key === 'Escape') close();
  };

  const poll = async (gen, failures) => {
    if (closed || gen !== generation) return;
    status.textContent = '等待扫码确认…';
    spinner.hidden = false;
    try {
      await api('/api/login/poll', {
        method: 'POST',
        body: JSON.stringify({ timeout: 25 }),
      });
      if (closed || gen !== generation) return;
      finish('登录成功');
    } catch (error) {
      if (closed || gen !== generation) return;
      spinner.hidden = true;
      if (failures >= 3) {
        status.textContent = '二维码可能已过期，请刷新后重试';
        retry.hidden = false;
        return;
      }
      status.textContent = '等待扫码确认…';
      timer = setTimeout(() => poll(gen, failures + 1), 1000);
    }
  };

  const start = async () => {
    stop();
    const gen = generation;
    retry.hidden = true;
    spinner.hidden = true;
    img.removeAttribute('src');
    status.textContent = '正在获取二维码…';
    try {
      const info = await api('/api/login/begin', { method: 'POST', body: '{}' });
      if (closed || gen !== generation) return;
      if (info.refreshed) {
        finish('凭证仍然有效');
        return;
      }
      if (!info.qr_url) throw new Error('服务端没有返回二维码');
      img.src = info.qr_url;
      status.textContent = '请用米家 App 扫码，并在手机上确认';
      poll(gen, 0);
    } catch (error) {
      if (closed || gen !== generation) return;
      status.textContent = error.message || '获取二维码失败';
      retry.hidden = false;
    }
  };

  img.addEventListener('error', () => {
    if (closed) return;
    status.textContent = '二维码加载失败，请刷新重试';
    retry.hidden = false;
  });
  retry.addEventListener('click', start);

  const closeButton = el(
    'button',
    { class: 'login-close', type: 'button', 'aria-label': '关闭' },
    '×',
  );
  closeButton.addEventListener('click', close);

  const backdrop = el(
    'div',
    { class: 'login-backdrop' },
    el(
      'div',
      {
        class: 'login-modal',
        role: 'dialog',
        'aria-modal': 'true',
        'aria-label': '扫码登录',
      },
      el(
        'div',
        { class: 'login-head' },
        el(
          'div',
          {},
          el('h2', {}, '扫码登录'),
          el('p', {}, '凭证只保存在本机 auth.json'),
        ),
        closeButton,
      ),
      el(
        'div',
        { class: 'login-body' },
        el('div', { class: 'login-qr-box' }, img),
        status,
        el(
          'div',
          { class: 'login-actions' },
          retry,
          spinner,
          el('span', {}, '米家 App → 我的 → 扫一扫'),
        ),
      ),
    ),
  );

  backdrop.addEventListener('click', (event) => {
    if (event.target === backdrop) close();
  });
  document.addEventListener('keydown', onKey);
  document.body.classList.add('modal-open');
  document.body.append(backdrop);
  activeClose = close;

  start();
}
