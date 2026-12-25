// The widget: a panel with limits for each AI tool, and below them the PC's load.
const { invoke } = window.__TAURI__.core;
const listen = (event, run) => window.__TAURI__.event.listen(event, ({ payload }) => run(payload));
const byId = (id) => document.getElementById(id);

let settings;
// As they last came: the limits of the panels that are switched on, and since when;
// the load, null if nothing measures this PC.
let limits;
let limitsSince = 0;
let pc;

// ---- small helpers

function element(tag, className, text = '') {
  const created = document.createElement(tag);
  created.className = className;
  created.textContent = text;
  return created;
}

const isShown = (part) => !settings.hidden.includes(part);

function duration(seconds) {
  const minutes = Math.max(0, Math.floor(seconds / 60));
  return t('duration', Math.floor(minutes / 1440), Math.floor(minutes / 60) % 24, minutes % 60);
}

// How the colour warns: from `warm` on yellow, from `hot` on red.
function setLevel(target, value, warm = 70, hot = 90) {
  target.classList.toggle('is-warm', value >= warm && value < hot);
  target.classList.toggle('is-hot', value >= hot);
}

// ---- limits

// A panel whose limits aren't known yet.
const UNREAD = { isConfigured: true, scoped: [], quotas: [] };

// `used` and `resetIn` (seconds) are null while unknown; `note` replaces the time to
// the reset.
function limitCard({ color, icon, label, used, resetIn, note, isOff, isOld }) {
  const isKnown = Number.isFinite(used);
  const percent = isKnown ? Math.max(0, Math.min(Math.round(used), 100)) : null;
  const shown = isKnown && settings.displayMode === 'left' ? 100 - percent : percent;

  const image = element('img', 'bar-icon');
  image.src = `./icon-${icon}.svg`;
  image.alt = '';
  image.draggable = false;
  const left = element('div', 'bar-left');
  left.append(image, element('span', 'bar-label', label));
  const value = element('span', 'bar-value', isKnown ? `${shown}%` : '--%');
  setLevel(value, percent);
  const fill = element('span', 'bar-progress-fill');
  fill.style.width = `${shown ?? 0}%`;
  const progress = element('div', 'bar-progress');
  progress.append(fill);
  const bar = element('div', `pixel-bar ${color}`);
  bar.classList.toggle('pixel-bar--disabled', Boolean(isOff));
  bar.classList.toggle('pixel-bar--stale', Boolean(isOld));
  bar.append(left, value, progress);

  const card = element('div', 'pixel-card-wrap');
  card.append(bar);
  if (isShown('reset')) {
    const hasReset = Number.isFinite(resetIn);
    const seconds = Math.max(0, resetIn - (Date.now() - limitsSince) / 1000);
    const tag = element('div', 'reset-tag');
    tag.append(element('span', 'reset-tag-text', note ?? t('reset', hasReset ? duration(seconds) : '--')));
    if (!note && hasReset) {
      const time = new Date(Date.now() + seconds * 1000);
      tag.title = t('resetAt', time.toLocaleString(language, { dateStyle: 'full', timeStyle: 'short' }));
    }
    card.append(tag);
  }
  return card;
}

const isInPlan = (limit) => Number.isFinite(limit?.usedPercent) || Number.isFinite(limit?.resetAfterSeconds);

// The 5-hour and the weekly limit. Some plans have only one of them; without any
// reading both stand there empty. `notes`: why there is none.
function mainLimits(panel, state, colors, { notes, isOld } = {}) {
  const isEmpty = notes || (!isInPlan(state.primary) && !isInPlan(state.secondary));
  return [
    { part: `${panel}FiveHour`, icon: '5h', label: '5-HOUR', limit: state.primary },
    { part: `${panel}Weekly`, icon: 'week', label: 'WEEKLY', limit: state.secondary }
  ].flatMap(({ part, icon, label, limit }, i) => {
    if (!isShown(part) || (!isEmpty && !isInPlan(limit))) return [];
    const reading = notes ? { note: notes[i], isOff: true } : { used: limit?.usedPercent, resetIn: limit?.resetAfterSeconds };
    return limitCard({ color: colors[i], icon, label, isOld, ...reading });
  });
}

function renderHeader(panel, { account, ageSeconds, error }) {
  const tag = panel.querySelector('.account-tag');
  tag.hidden = !account || !isShown('account');
  tag.textContent = account ?? '';
  tag.title = tag.textContent;
  // The numbers are from an earlier reading; the tooltip tells why.
  const age = panel.querySelector('.age-tag');
  age.hidden = !Number.isFinite(ageSeconds);
  if (!age.hidden) {
    age.textContent = t('age', duration(Math.max(60, ageSeconds)));
    age.title = error ?? '';
  }
}

// An error stays until it is dismissed. Numbers don't make it another one: "next try
// in 4m" is the same news as "in 5m".
function renderError(panel, error) {
  const banner = panel.querySelector('.error-banner');
  const key = String(error ?? '').replace(/\d+/g, '#');
  if (!key) delete banner.dataset.dismissed;
  banner.dataset.key = key;
  banner.hidden = !key || banner.dataset.dismissed === key;
  banner.querySelector('.error-text').textContent = error ?? '';
  banner.title = error ?? '';
}

function renderClaude(claude) {
  const panel = byId('claudePanel');
  const isOff = !claude.isConfigured || claude.needsLogin;
  const canUseCli = claude.usesCliLogin || !claude.canSignInHere;
  let notes;
  if (!claude.isConfigured) {
    notes = [t('claude.notSignedIn'), t(claude.canSignInHere ? 'claude.clickLoginBelow' : 'claude.runCli')];
  } else if (claude.needsLogin) {
    notes = claude.usesCliLogin ? [t('claude.expired'), t('claude.runCli')] : [t('claude.loginRequired'), t('claude.session')];
  }
  renderHeader(panel, { account: claude.accountLabel, ageSeconds: claude.isCached ? claude.ageSeconds : null, error: claude.error });
  const models = isOff || !isShown('claudeModels') ? [] : claude.scoped;
  const cards = [
    ...mainLimits('claude', claude, ['purple', 'teal'], { notes, isOld: claude.isCached }),
    ...models.map((model) => limitCard({
      color: 'rose',
      icon: 'week',
      label: model.label.toUpperCase(),
      used: model.usedPercent,
      resetIn: model.resetAfterSeconds,
      isOld: claude.isCached
    }))
  ];
  panel.querySelector('.stack').replaceChildren(...cards);

  byId('claudeLogin').hidden = !isOff || !(claude.usesCliLogin || claude.canSignInHere);
  byId('claudeLoginButton').hidden = !claude.canSignInHere;
  const cliHint = claude.canSignInHere ? 'claude.cliOrWebHint' : 'claude.cliHint';
  byId('claudeLoginHint').textContent = t(canUseCli ? cliHint : 'claude.webHint');
  renderError(panel, isOff || claude.isCached ? null : claude.error);
}

function renderCodex(codex) {
  const panel = byId('codexPanel');
  const isOff = !codex.isConfigured || codex.needsLogin;
  const plan = codex.plan ? ` · ${codex.plan}` : '';
  const notes = isOff ? [t(codex.isConfigured ? 'codex.expired' : 'codex.notConfigured'), t('codex.runCli')] : undefined;
  renderHeader(panel, { account: codex.accountEmail && codex.accountEmail + plan, ageSeconds: codex.isCached ? codex.ageSeconds : null, error: codex.error });
  panel.querySelector('.stack').replaceChildren(...mainLimits('codex', codex, ['gold', 'green'], { notes, isOld: codex.isCached }));
  renderError(panel, codex.isCached ? null : codex.error);
}

function renderGemini(gemini) {
  const stack = byId('geminiPanel').querySelector('.stack');
  const cards = gemini.quotas.map((quota) => limitCard({
    color: 'blue',
    icon: '5h',
    label: quota.label || quota.model,
    used: quota.usedPercent,
    resetIn: quota.resetAt ? (new Date(quota.resetAt) - limitsSince) / 1000 : null
  }));
  const none = element('div', 'no-quota', t(gemini.cloudError ? 'gemini.failed' : 'gemini.none'));
  none.title = gemini.cloudError ?? '';
  stack.replaceChildren(...(cards.length ? cards : [none]));
}

function renderLimits() {
  byId('claudePanel').hidden = !settings.showClaude;
  byId('codexPanel').hidden = !settings.showCodex;
  byId('geminiPanel').hidden = !settings.showGemini;
  renderClaude(limits?.claude ?? UNREAD);
  renderCodex(limits?.codex ?? UNREAD);
  renderGemini(limits?.gemini ?? UNREAD);
}

// ---- the PC's load

const gigabytes = (mb) => (mb / 1024).toFixed(mb < 10240 ? 1 : 0);
const nameOf = ({ who, what }) => (who && what && who !== what ? [who, what] : [who || what]);

// `users`: [{ who, what, amount }], the biggest first.
function renderPcCell(cell, percent, text, users, about = '') {
  const bar = cell.querySelector('.pixel-bar');
  bar.classList.toggle('pixel-bar--disabled', percent === null);
  // Microsoft calls a processor healthy up to 80% and critical from 90%.
  setLevel(bar, percent, 80);
  bar.querySelector('.bar-value:not([id])').textContent = text;
  bar.querySelector('.bar-progress-fill').style.width = `${Math.min(100, percent ?? 0)}%`;
  cell.querySelector('.pc-users').replaceChildren(...users.slice(0, settings.pcUsers).map((user) => {
    const [who, what] = nameOf(user);
    const name = element('span', 'pc-name');
    name.append(element('span', 'pc-who', who), element('span', 'pc-what', what));
    const row = element('div', 'pc-user');
    row.append(name, element('span', 'pc-amount', user.amount));
    return row;
  }));
  cell.title = [about, ...users.map((user) => `${nameOf(user).join(' · ')}  ${user.amount}`)].filter(Boolean).join('\n');
}

function renderPc() {
  const load = pc?.load;
  const parts = { pcCpu: Boolean(pc), pcRam: Boolean(pc), pcGpu: Boolean(pc && (!load || load.gpu)), pcWaiting: Boolean(load?.waiting.length) };
  for (const [part, isThere] of Object.entries(parts)) byId(part).hidden = !isThere || !isShown(part);
  byId('pcStrip').hidden = !settings.showPc || Object.keys(parts).every((part) => byId(part).hidden);
  const hasPanel = settings.showClaude || settings.showCodex || settings.showGemini;
  byId('nothing').hidden = hasPanel || !byId('pcStrip').hidden || pc === undefined;
  if (byId('pcStrip').hidden) return;

  if (!load) {
    // The program has stopped.
    for (const part of ['pcCpu', 'pcRam', 'pcGpu']) renderPcCell(byId(part), null, '--', [], t('pc.noReading'));
    byId('pcTemperature').textContent = '--';
    setLevel(byId('pcTemperature'), null);
    return;
  }
  const { cpu, ram, gpu, waiting } = load;
  const share = (percent) => `${percent < 1 ? '<1' : Math.round(percent)}%`;
  renderPcCell(byId('pcCpu'), cpu.pct, `${Math.round(cpu.pct)}%`, cpu.top.map((user) => ({ ...user, amount: share((user.cores / cpu.cores) * 100) })));
  renderPcCell(
    byId('pcRam'),
    (ram.used_mb / ram.total_mb) * 100,
    `${Math.round(ram.used_mb / 1024)}/${Math.round(ram.total_mb / 1024)} GB`,
    ram.top.map((user) => ({ ...user, amount: `${gigabytes(user.mb)} GB` }))
  );
  if (gpu) {
    const [temperature, percent] = [`${Math.round(gpu.temp)}°C`, `${Math.round(gpu.pct)}%`];
    renderPcCell(byId('pcGpu'), gpu.pct, percent, gpu.top.map((user) => ({ ...user, amount: share(user.pct) })), t('pc.gpu', temperature, percent));
    byId('pcTemperature').textContent = temperature;
    setLevel(byId('pcTemperature'), gpu.temp, 75, 85);
  }
  if (waiting.length) {
    const since = (task) => duration(Math.max(60, Date.now() / 1000 - task.since));
    const longest = waiting.reduce((first, task) => (task.since < first.since ? task : first));
    byId('pcWaiting').textContent = t('pc.waiting', waiting.length, since(longest));
    byId('pcWaiting').title = waiting.map((task) => `${nameOf(task).join(' · ')}  ${since(task)}`).join('\n');
  }
}

// ---- settings

function applySettings(next) {
  settings = next;
  setLanguage(next.language);
  document.documentElement.style.zoom = next.uiScale;
  document.body.classList.toggle('no-reset', !isShown('reset'));
  setSmallTextSizes();
  renderLimits();
  renderPc();
}

// At 10 and 11 screen pixels the pixel font draws C like O and 8 like 0.
function setSmallTextSizes() {
  const root = document.documentElement.style;
  const zoom = Number(root.zoom || 1) * devicePixelRatio;
  for (const [name, size] of [['--text-small', 12], ['--text-tiny', 10]]) {
    let onScreen = size * zoom;
    if (onScreen > 9.4 && onScreen < 11.6) onScreen = onScreen < 10.5 ? 9 : 12;
    root.setProperty(name, `${onScreen / zoom}px`);
    root.setProperty(`${name}-korean`, onScreen < 11 ? '"Korean 9px"' : '"Korean"');
  }
}

// ---- the window

// The window is as high as its content. Not at once: it may be in the middle of being
// resized by hand.
let isComplete = false;
let fitTimer;
function fitWindow() {
  if (!isComplete) return;
  clearTimeout(fitTimer);
  fitTimer = setTimeout(() => {
    const firstRun = byId('firstRun').hidden ? 0 : byId('firstRunModal').getBoundingClientRect().height + 24;
    const height = Math.max(byId('widget').getBoundingClientRect().height, firstRun);
    invoke('fit_height', { height: Math.ceil(height * devicePixelRatio) });
  }, 60);
}

// Moved by the page and not by `app-region: drag`: that would turn the widget into a
// title bar, which gets the clicks instead of the buttons, opens the system menu and
// maximizes on a double click.
document.addEventListener('mousedown', (event) => {
  if (event.button !== 0 || event.target.closest('button')) return;
  event.preventDefault();
  const edge = event.target.closest('[data-resize]');
  if (edge) invoke('plugin:window|start_resize_dragging', { value: edge.dataset.resize });
  else invoke('plugin:window|start_dragging');
});

document.addEventListener('contextmenu', (event) => {
  event.preventDefault();
  invoke('show_menu');
});

byId('settingsButton').addEventListener('click', () => invoke('open_settings'));
byId('hideButton').addEventListener('click', () => invoke('hide_widget'));

for (const banner of document.querySelectorAll('.error-banner')) {
  banner.querySelector('.error-close').addEventListener('click', () => {
    banner.dataset.dismissed = banner.dataset.key;
    banner.hidden = true;
  });
}

byId('claudeLoginButton').addEventListener('click', async ({ target }) => {
  target.disabled = true;
  try {
    await invoke('claude_login');
  } catch (error) {
    renderError(byId('claudePanel'), String(error));
  } finally {
    target.disabled = false;
  }
});

// ---- first run

byId('firstRunQuit').addEventListener('click', () => invoke('quit'));
byId('firstRunContinue').addEventListener('click', () => {
  byId('firstRunConsent').hidden = true;
  byId('firstRunPanels').hidden = false;
});
for (const button of document.querySelectorAll('[data-panels]')) {
  button.addEventListener('click', async () => {
    const panels = button.dataset.panels.split(' ');
    applySettings(await invoke('accept_consent', { showClaude: panels.includes('claude'), showCodex: panels.includes('codex') }));
    byId('firstRun').hidden = true;
    fitWindow();
  });
}

// ---- start

function receiveLimits(state) {
  limits = state;
  limitsSince = Date.now();
  document.body.classList.remove('is-refreshing');
  renderLimits();
}

function receivePc(state) {
  pc = state;
  renderPc();
}

(async () => {
  let first = await invoke('get_settings');
  if (!first.consentAccepted && navigator.language.startsWith('ko')) {
    first = await invoke('update_settings', { partial: { language: 'ko' } });
  }
  byId('firstRun').hidden = first.consentAccepted;
  applySettings(first);
  listen('settings', applySettings);
  listen('widget-state', receiveLimits);
  listen('refreshing', () => document.body.classList.add('is-refreshing'));
  listen('pc', receivePc);
  // Also when the widget is moved to a screen with another scale.
  window.addEventListener('resize', () => {
    setSmallTextSizes();
    fitWindow();
  });
  // Only then is it known how high the content is. But it must not stay cut off while the
  // answer takes long.
  const first3Seconds = new Promise((resolve) => setTimeout(resolve, 3000));
  await Promise.race([first3Seconds, Promise.all([invoke('get_initial_state').then(receiveLimits), invoke('get_pc').then(receivePc)])]);
  isComplete = true;
  const resized = new ResizeObserver(fitWindow);
  resized.observe(byId('widget'));
  resized.observe(byId('firstRunModal'));
})();
