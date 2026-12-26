// The widget: a panel with limits for each AI tool, and below them the PC's load.
const { invoke } = window.__TAURI__.core;
const listen = (event, run) => window.__TAURI__.event.listen(event, ({ payload }) => run(payload));
const byId = (id) => document.getElementById(id);

let settings;
// As they last came: the limits of the panels that are switched on, and since when; how
// busy the PC is.
let limits;
let limitsSince = 0;
let pc;
// A new version, while there is one: { version, percent, hasFailed }.
let update;

// ---- small helpers

function element(tag, className = '', text = '') {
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

// In whole dots.
function setGauge(gauge, percent) {
  gauge.querySelector('.gauge-fill').style.width = `round(${Math.min(100, percent ?? 0)}%, 2px)`;
}

// ---- limits

// A panel whose limits aren't known yet.
const UNREAD = { isConfigured: true, scoped: [], quotas: [] };

// `used` and `resetIn` (seconds) are null while unknown; `note` says why there are no
// numbers.
function limitBar({ color, icon, label, used, resetIn, note, isOld }) {
  const isKnown = Number.isFinite(used);
  const percent = isKnown ? Math.max(0, Math.min(Math.round(used), 100)) : null;
  const shown = isKnown && settings.displayMode === 'left' ? 100 - percent : percent;

  const image = element('img', 'bar-icon');
  image.src = `./icon-${icon}.svg`;
  image.alt = '';
  image.draggable = false;

  const reset = element('span', 'bar-reset', note);
  if (!note && isShown('reset')) {
    const seconds = Math.max(0, resetIn - (Date.now() - limitsSince) / 1000);
    reset.textContent = t('reset', Number.isFinite(resetIn) ? duration(seconds) : '--');
    if (Number.isFinite(resetIn)) {
      const time = new Date(Date.now() + seconds * 1000);
      reset.title = t('resetAt', time.toLocaleString(language, { dateStyle: 'full', timeStyle: 'short' }));
    }
  }

  const gauge = element('div', 'gauge');
  gauge.append(element('div', 'gauge-fill'), element('span', 'bar-label', label));
  if (reset.textContent) gauge.append(reset);
  setGauge(gauge, shown);
  const value = element('span', 'bar-value', isKnown ? `${shown}%` : '--%');
  setLevel(value, percent);

  const bar = element('div', `bar ${color}`);
  bar.classList.toggle('is-off', Boolean(note));
  bar.classList.toggle('is-old', Boolean(isOld));
  bar.append(image, gauge, value);
  return bar;
}

// The models with an icon of their own.
const MODEL_ICONS = ['fable', 'opus', 'sonnet', 'haiku'];
const modelIcon = (label) => MODEL_ICONS.find((model) => label.toLowerCase().includes(model)) ?? 'model';

const isInPlan = (limit) => Number.isFinite(limit?.usedPercent) || Number.isFinite(limit?.resetAfterSeconds);

// What to do about a missing or expired login of `program`.
function loginNotes(state, program) {
  if (state.isConfigured && !state.needsLogin) return undefined;
  return [t(state.isConfigured ? 'login.expired' : 'login.missing'), t('login.run', program)];
}

// The 5-hour and the weekly limit. Some plans have only one of them; without any
// reading both stand there empty. `notes`: why there is none, one for each bar.
function mainLimits(panel, state, colors, { notes, isOld } = {}) {
  const isEmpty = notes || (!isInPlan(state.primary) && !isInPlan(state.secondary));
  const untold = [...notes ?? []];
  return [
    { part: `${panel}FiveHour`, icon: '5h', label: '5-HOUR', limit: state.primary },
    { part: `${panel}Weekly`, icon: 'week', label: 'WEEKLY', limit: state.secondary }
  ].flatMap(({ part, icon, label, limit }, i) => {
    if (!isShown(part) || (!isEmpty && !isInPlan(limit))) return [];
    return limitBar({ color: colors[i], icon, label, isOld, note: untold.shift(), used: limit?.usedPercent, resetIn: limit?.resetAfterSeconds });
  });
}

function renderHeader(panel, { account, ageSeconds, error }) {
  const tag = panel.querySelector('.account-tag');
  tag.hidden = !account || !isShown('account');
  tag.title = account ?? '';
  tag.firstElementChild.textContent = tag.title;
  // The numbers are from an earlier reading; the tooltip tells why.
  const age = panel.querySelector('.age-tag');
  age.hidden = !Number.isFinite(ageSeconds);
  if (!age.hidden) {
    age.firstElementChild.textContent = t('age', duration(Math.max(60, ageSeconds)));
    age.title = error ? describe(error) : '';
  }
}

// `error` as the app reports it: { kind: 'rateLimited', detail: 23 }.
const describe = ({ kind, detail }) => t(`error.${kind}`, kind === 'rateLimited' ? duration(detail * 60) : detail);

// Below the bars: why there are no numbers, with the notes for bars that are switched
// off. An error stays until it is dismissed; "next try in 4m" is the same one as "in 5m".
function renderError(panel, { error, isCached }, notes, bars) {
  const untold = notes?.slice(bars.length) ?? [];
  const kind = untold.length ? 'login' : isCached ? '' : error?.kind ?? '';
  const text = untold.length ? untold.join(' · ') : kind && describe(error);
  const banner = panel.querySelector('.error-banner');
  if (!kind) delete banner.dataset.dismissed;
  banner.dataset.kind = kind;
  banner.hidden = !kind || banner.dataset.dismissed === kind;
  banner.querySelector('.error-text').textContent = text;
  banner.title = text;
}

function renderClaude(claude) {
  const panel = byId('claudePanel');
  const notes = loginNotes(claude, 'Claude Code');
  renderHeader(panel, { account: claude.accountLabel, ageSeconds: claude.isCached ? claude.ageSeconds : null, error: claude.error });
  const models = notes || !isShown('claudeModels') ? [] : claude.scoped;
  const bars = [
    ...mainLimits('claude', claude, ['purple', 'teal'], { notes, isOld: claude.isCached }),
    ...models.map((model) => limitBar({
      color: 'rose',
      icon: modelIcon(model.label),
      label: model.label.toUpperCase(),
      used: model.usedPercent,
      resetIn: model.resetAfterSeconds,
      isOld: claude.isCached
    }))
  ];
  panel.querySelector('.stack').replaceChildren(...bars);
  renderError(panel, claude, notes, bars);
}

function renderCodex(codex) {
  const panel = byId('codexPanel');
  const plan = codex.plan ? ` · ${codex.plan}` : '';
  const notes = loginNotes(codex, 'Codex CLI');
  renderHeader(panel, { account: codex.accountEmail && codex.accountEmail + plan, ageSeconds: codex.isCached ? codex.ageSeconds : null, error: codex.error });
  const bars = mainLimits('codex', codex, ['gold', 'green'], { notes, isOld: codex.isCached });
  panel.querySelector('.stack').replaceChildren(...bars);
  renderError(panel, codex, notes, bars);
}

function renderGemini(gemini) {
  const bars = gemini.quotas.map((quota) => limitBar({
    color: 'blue',
    icon: 'model',
    label: quota.label || quota.model,
    used: quota.usedPercent,
    resetIn: quota.resetAt ? (new Date(quota.resetAt) - limitsSince) / 1000 : null
  }));
  const none = element('div', 'tag');
  none.title = loginNotes(gemini, 'Gemini CLI')?.join(' · ') ?? (gemini.error ? describe(gemini.error) : t('gemini.none'));
  none.append(element('span', '', none.title));
  byId('geminiPanel').querySelector('.stack').replaceChildren(...(bars.length ? bars : [none]));
}

function renderLimits() {
  byId('claudePanel').hidden = !settings.showClaude;
  byId('codexPanel').hidden = !settings.showCodex;
  byId('geminiPanel').hidden = !settings.showGemini;
  renderClaude(limits?.claude ?? UNREAD);
  renderCodex(limits?.codex ?? UNREAD);
  renderGemini(limits?.gemini ?? UNREAD);
}

// ---- how busy the PC is

const gigabytes = (mb) => (mb / 1024).toFixed(mb < 10240 ? 1 : 0);
const nameOf = ({ who, what }) => (who && what && who !== what ? [who, what] : [who || what]);

// `percent` is null while unknown; `users`: [{ who, what, amount }], the biggest first.
function renderPcCell(cell, percent = null, text = '--', users = [], about = '') {
  cell.classList.toggle('is-off', percent === null);
  // Microsoft calls a processor healthy up to 80% and critical from 90%.
  setLevel(cell, percent, 80);
  cell.querySelector('.bar-value:not([id])').textContent = text;
  setGauge(cell.querySelector('.gauge'), percent);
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
  const parts = { pcCpu: true, pcRam: true, pcGpu: !pc || Boolean(pc.gpu), pcWaiting: Boolean(pc?.waiting?.length) };
  for (const [part, isThere] of Object.entries(parts)) byId(part).hidden = !isThere || !isShown(part);
  byId('pcStrip').hidden = !settings.showPc || Object.keys(parts).every((part) => byId(part).hidden);
  const hasPanel = settings.showClaude || settings.showCodex || settings.showGemini;
  byId('nothing').hidden = hasPanel || !byId('pcStrip').hidden;
  if (byId('pcStrip').hidden) return;

  if (!pc) {
    for (const part of ['pcCpu', 'pcRam', 'pcGpu']) renderPcCell(byId(part));
    return;
  }
  const { cpu, ram, gpu, waiting } = pc;
  const share = (percent) => `${percent < 1 ? '<1' : Math.round(percent)}%`;
  renderPcCell(byId('pcCpu'), cpu.pct, `${Math.round(cpu.pct)}%`, cpu.top.map((user) => ({ ...user, amount: share((user.cores / cpu.cores) * 100) })));
  renderPcCell(
    byId('pcRam'),
    (ram.used_mb / ram.total_mb) * 100,
    `${Math.round(ram.used_mb / 1024)}/${Math.round(ram.total_mb / 1024)} GB`,
    ram.top.map((user) => ({ ...user, amount: `${gigabytes(user.mb)} GB` }))
  );
  if (gpu) {
    // Not every graphics card tells its temperature.
    const hasTemperature = Number.isFinite(gpu.temp);
    const [temperature, percent] = [`${Math.round(gpu.temp)}°C`, `${Math.round(gpu.pct)}%`];
    renderPcCell(byId('pcGpu'), gpu.pct, percent, gpu.top.map((user) => ({ ...user, amount: share(user.pct) })), hasTemperature ? t('pc.gpu', temperature, percent) : '');
    byId('pcTemperature').hidden = !hasTemperature;
    byId('pcTemperature').textContent = temperature;
    setLevel(byId('pcTemperature'), gpu.temp, 75, 85);
  }
  if (waiting?.length) {
    const since = (task) => duration(Math.max(60, Date.now() / 1000 - task.since));
    const longest = waiting.reduce((first, task) => (task.since < first.since ? task : first));
    byId('pcWaiting').firstElementChild.textContent = t('pc.waiting', waiting.length, since(longest));
    byId('pcWaiting').title = waiting.map((task) => `${nameOf(task).join(' · ')}  ${since(task)}`).join('\n');
  }
}

// ---- a new version

function renderUpdate() {
  const button = byId('updateButton');
  button.hidden = !update;
  if (!update) return;
  const { version, percent, hasFailed } = update;
  button.title = percent !== null ? t('update.loading', version, percent) : t(hasFailed ? 'update.failed' : 'update.available', version);
  button.classList.toggle('is-loading', percent !== null);
  button.style.setProperty('--loaded', `${percent ?? 0}%`);
}

byId('updateButton').addEventListener('click', () => invoke('install_update'));

// ---- settings

function applySettings(next) {
  settings = next;
  setLanguage(next.language);
  document.documentElement.style.zoom = next.uiScale;
  setTextSize();
  renderLimits();
  renderPc();
  renderUpdate();
}

// Below 12 screen pixels the strokes of the small font run together.
function setTextSize() {
  const root = document.documentElement;
  const zoom = Number(root.style.zoom || 1) * devicePixelRatio;
  root.style.setProperty('--text-small', `${Math.max(12, 12 * zoom) / zoom}px`);
  root.classList.toggle('is-whole', Number.isInteger(zoom));
  // The large font has dots of 2px.
  root.classList.toggle('is-half', !Number.isInteger(zoom) && Number.isInteger(zoom * 2));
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
    banner.dataset.dismissed = banner.dataset.kind;
    banner.hidden = true;
  });
}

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

function receiveUpdate(state) {
  update = state;
  renderUpdate();
}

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
  listen('update', receiveUpdate);
  invoke('get_update').then(receiveUpdate);
  // Also when the widget is moved to a screen with another scale.
  window.addEventListener('resize', () => {
    setTextSize();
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
