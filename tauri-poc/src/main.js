// === Tauri shim — bridges legacy window.codexWidget API to Tauri invoke/event ===
(function () {
  const invoke = window.__TAURI__.core.invoke;
  const listen = window.__TAURI__.event.listen;

  // Wire 4-edge + 4-corner resize handles to Tauri's window-drag-resize API.
  document.addEventListener('mousedown', (e) => {
    const handle = e.target.closest && e.target.closest('[data-resize]');
    if (!handle) return;
    e.preventDefault();
    const dir = handle.dataset.resize;
    invoke('plugin:window|start_resize_dragging', { value: dir }).catch((err) => {
      console.error('startResizeDragging failed', err);
    });
  });
  window.codexWidget = {
    getInitialState: () => invoke('get_initial_state'),
    getPc: () => invoke('get_pc'),
    setPcHeight: (height) => invoke('set_pc_height', { height }),
    getSettings: () => invoke('get_settings'),
    updateSettings: (partial) => invoke('update_settings', { partial }),
    setDisplayMode: (mode) => invoke('set_display_mode', { mode }),
    // Forced: also renew readings that are still fresh.
    refreshNow: (force = false) => invoke('refresh_now', { force }),
    claudeLogin: () => invoke('claude_login'),
    claudeLogout: () => invoke('claude_logout'),
    acceptConsent: (showClaude, showCodex) => invoke('accept_consent', { showClaude, showCodex }),
    hide: () => invoke('hide_widget'),
    onState: (cb) => listen('widget-state', (e) => cb(e.payload)),
    onPc: (cb) => listen('pc', (e) => cb(e.payload))
  };
})();

const primaryValue = document.getElementById('primaryValue');
const secondaryValue = document.getElementById('secondaryValue');
const primaryProgress = document.getElementById('primaryProgress');
const secondaryProgress = document.getElementById('secondaryProgress');
const primaryReset = document.getElementById('primaryReset');
const secondaryReset = document.getElementById('secondaryReset');
const codexSection = document.getElementById('codexSection');
const codexPrimaryBar = document.getElementById('codexPrimaryBar');
const codexSecondaryBar = document.getElementById('codexSecondaryBar');
const claudeSection = document.getElementById('claudeSection');
const claudePrimaryBar = document.getElementById('claudePrimaryBar');
const claudeSecondaryBar = document.getElementById('claudeSecondaryBar');
const claudePrimaryValue = document.getElementById('claudePrimaryValue');
const claudeSecondaryValue = document.getElementById('claudeSecondaryValue');
const claudePrimaryProgress = document.getElementById('claudePrimaryProgress');
const claudeSecondaryProgress = document.getElementById('claudeSecondaryProgress');
const claudePrimaryReset = document.getElementById('claudePrimaryReset');
const claudeSecondaryReset = document.getElementById('claudeSecondaryReset');
const claudeAgeTag = document.getElementById('claudeAgeTag');
const codexAgeTag = document.getElementById('codexAgeTag');
const claudeAccountTag = document.getElementById('claudeAccountTag');
const codexAccountTag = document.getElementById('codexAccountTag');
const claudeScopedList = document.getElementById('claudeScopedList');
const claudeLoginWrap = document.getElementById('claudeLoginWrap');
const claudeLoginHint = document.getElementById('claudeLoginHint');
const claudeLoginBtn = document.getElementById('claudeLoginBtn');
const hideButton = document.getElementById('hideButton');
const errorBanner = document.getElementById('errorBanner');
const errorText = document.getElementById('errorText');
const errorCloseButton = document.getElementById('errorCloseButton');
const claudeErrorBanner = document.getElementById('claudeErrorBanner');
const claudeErrorText = document.getElementById('claudeErrorText');
const claudeErrorCloseButton = document.getElementById('claudeErrorCloseButton');
const settingsToggleButton = document.getElementById('settingsToggleButton');
const settingsPanel = document.getElementById('settingsPanel');
const twoCol = document.querySelector('.two-col');
const claudeColumn = document.querySelector('.col--claude');
const codexColumn = document.querySelector('.col--codex');
const languageSelect = document.getElementById('languageSelect');
const displayModeSelect = document.getElementById('displayModeSelect');
const claudeSourceSelect = document.getElementById('claudeSourceSelect');
const refreshSecondsInput = document.getElementById('refreshSecondsInput');
const uiScaleSelect = document.getElementById('uiScaleSelect');
const alertsEnabledInput = document.getElementById('alertsEnabledInput');
const alertThresholdsInput = document.getElementById('alertThresholdsInput');
const openOnStartupInput = document.getElementById('openOnStartupInput');
const showClaudeInput = document.getElementById('showClaudeInput');
const showCodexInput = document.getElementById('showCodexInput');
const settingsSaveButton = document.getElementById('settingsSaveButton');
const settingsRefreshButton = document.getElementById('settingsRefreshButton');
const claudeLogoutButton = document.getElementById('claudeLogoutButton');
const geminiColumn = document.querySelector('.col--gemini');
const geminiSection = document.getElementById('geminiSection');
const geminiQuotaList = document.getElementById('geminiQuotaList');
const geminiFallback = document.getElementById('geminiFallback');
const geminiTodayTag = document.getElementById('geminiTodayTag');
const geminiErrorBanner = document.getElementById('geminiErrorBanner');
const geminiErrorText = document.getElementById('geminiErrorText');
const geminiErrorCloseButton = document.getElementById('geminiErrorCloseButton');
const showGeminiInput = document.getElementById('showGeminiInput');
const pcStrip = document.getElementById('pcStrip');
const pcCpuBar = document.getElementById('pcCpuBar');
const pcRamBar = document.getElementById('pcRamBar');
const pcGpuBar = document.getElementById('pcGpuBar');
const pcTemperature = document.getElementById('pcTemperature');
const pcUsers = document.getElementById('pcUsers');
const pcWaiting = document.getElementById('pcWaiting');
const showPcRow = document.getElementById('showPcRow');
const showPcInput = document.getElementById('showPcInput');
const I18N = {
  en: {
    'settings.language': 'Language',
    'settings.display': 'Display',
    'settings.displayUsed': 'USED',
    'settings.displayLeft': 'LEFT',
    'settings.claudeSource': 'Claude account',
    'settings.claudeSourceAuto': 'Auto (Orca)',
    'settings.showGemini': 'Show Gemini',
    'settings.showPc': 'Show PC',
    'settings.uiScale': 'Font size',
    'settings.claudeSourceCookie': 'claude.ai login',
    'settings.refresh': 'Refresh(s)',
    'settings.alerts': 'Usage alerts',
    'settings.thresholds': 'Thresholds',
    'settings.openAtLogin': 'Open at login',
    'settings.showClaude': 'Show Claude',
    'settings.showCodex': 'Show Codex',
    'settings.save': 'Save',
    'settings.refreshNow': 'Refresh',
    'settings.claudeLogout': 'Claude Logout',
    'settings.autostartNote': 'Auto-start applies to packaged app.',
    'firstRun.title': 'AI Usage Widget — first run',
    'firstRun.lede': 'This widget reads your local AI usage data.',
    'firstRun.detailIntro': 'On every refresh it reads:',
    'firstRun.itemCodex': '<code>~/.codex/auth.json</code> (Codex login)',
    'firstRun.itemClaude': '<code>~/.claude/.credentials.json</code> (Claude Code login), or your claude.ai session if you sign in via the widget',
    'firstRun.itemOrca': 'if Orca is installed: which account it has selected, and that account\'s login',
    'firstRun.detailPromise': 'These tokens are used only to call the official Claude / Codex usage APIs. They are never sent anywhere else. The widget stores only the claude.ai session (encrypted), and renews an expired Codex login in place.',
    'firstRun.quit': 'Quit',
    'firstRun.continue': 'Continue',
    'firstRun.panelsTitle': 'Which panels?',
    'firstRun.panelsDetail': 'You can change this later from the gear icon (⚙) on the widget.',
    'firstRun.bothPanels': 'Claude + Codex',
    'firstRun.claudeOnly': 'Claude only',
    'firstRun.codexOnly': 'Codex only',
    'codex.notConfigured': 'not configured',
    'codex.runCli': 'run codex CLI',
    'codex.expired': 'session expired',
    'claude.notSignedIn': 'not signed in',
    'claude.clickLoginBelow': 'click LOGIN below',
    'claude.loginRequired': 'login required',
    'claude.session': 'claude.ai session',
    'claude.expired': 'login expired',
    'claude.runCli': 'run Claude Code',
    'claudeLoginHint': 'Click to sign in at claude.ai',
    'claudeCliLoginHint': 'Use this account in Claude Code to renew it',
    'claudeCliOrWebLoginHint': 'Use this account in Claude Code to renew it, or sign in to it here',
    'reset.dashes': 'reset --',
    'reset.fmt': (d, h, m) => (d > 0 ? `reset ${d}d ${h}h` : h > 0 ? `reset ${h}h ${m}m` : `reset ${m}m`),
    'age.fmt': (h, m) => (h > 0 ? `${h}h ${m}m ago` : `${m}m ago`),
    'pc.noReading': 'no reading',
    'pc.cores': (n) => `${n} cores`,
    'pc.waiting': (n) => (n > 2 ? `${n} waiting for memory` : 'waiting for memory'),
    'pc.waitingFor': (h, m) => (h > 0 ? `${h}h ${m}m` : `${m}m`)
  },
  ko: {
    'settings.language': '언어',
    'settings.display': '표시',
    'settings.displayUsed': '사용',
    'settings.displayLeft': '잔여',
    'settings.claudeSource': 'Claude 계정',
    'settings.claudeSourceAuto': '자동 (Orca)',
    'settings.showGemini': 'Gemini 표시',
    'settings.showPc': 'PC 표시',
    'settings.uiScale': '글자 크기',
    'settings.claudeSourceCookie': 'claude.ai 로그인',
    'settings.refresh': '갱신(초)',
    'settings.alerts': '사용량 알림',
    'settings.thresholds': '임계값',
    'settings.openAtLogin': '로그인 시 시작',
    'settings.showClaude': 'Claude 표시',
    'settings.showCodex': 'Codex 표시',
    'settings.save': '저장',
    'settings.refreshNow': '새로고침',
    'settings.claudeLogout': 'Claude 로그아웃',
    'settings.autostartNote': '자동 시작은 설치본에서 동작합니다.',
    'firstRun.title': 'AI Usage Widget — 첫 실행',
    'firstRun.lede': '이 위젯은 로컬 AI 사용량 데이터를 읽습니다.',
    'firstRun.detailIntro': '갱신할 때마다 다음을 읽습니다:',
    'firstRun.itemCodex': '<code>~/.codex/auth.json</code> (Codex 로그인)',
    'firstRun.itemClaude': '<code>~/.claude/.credentials.json</code> (Claude Code 로그인), 위젯에서 로그인했다면 claude.ai 세션',
    'firstRun.itemOrca': 'Orca가 설치돼 있으면 선택된 계정과 그 계정의 로그인',
    'firstRun.detailPromise': '이 토큰들은 Claude / Codex 공식 사용량 API를 호출할 때만 쓰입니다. 다른 곳으로는 전송되지 않습니다. 위젯이 저장하는 것은 claude.ai 세션(암호화)뿐이고, 만료된 Codex 로그인은 원래 파일에서 갱신합니다.',
    'firstRun.quit': '종료',
    'firstRun.continue': '계속',
    'firstRun.panelsTitle': '어떤 패널을 보여드릴까요?',
    'firstRun.panelsDetail': '나중에 위젯의 ⚙ 아이콘에서 바꿀 수 있습니다.',
    'firstRun.bothPanels': 'Claude + Codex',
    'firstRun.claudeOnly': 'Claude만',
    'firstRun.codexOnly': 'Codex만',
    'codex.notConfigured': '미설정',
    'codex.runCli': 'codex CLI 실행',
    'codex.expired': '세션 만료',
    'claude.notSignedIn': '로그인 필요',
    'claude.clickLoginBelow': '아래 LOGIN 클릭',
    'claude.loginRequired': '로그인 필요',
    'claude.session': 'claude.ai 세션',
    'claude.expired': '로그인 만료',
    'claude.runCli': 'Claude Code 실행',
    'claudeLoginHint': 'claude.ai에 로그인하려면 클릭',
    'claudeCliLoginHint': '이 계정으로 Claude Code를 쓰면 갱신됩니다',
    'claudeCliOrWebLoginHint': '이 계정으로 Claude Code를 쓰면 갱신됩니다. 여기서 로그인해도 됩니다',
    'reset.dashes': '리셋 --',
    'reset.fmt': (d, h, m) => (d > 0 ? `리셋 ${d}일 ${h}시간` : h > 0 ? `리셋 ${h}시간 ${m}분` : `리셋 ${m}분`),
    'age.fmt': (h, m) => (h > 0 ? `${h}시간 ${m}분 전` : `${m}분 전`),
    'pc.noReading': '측정 없음',
    'pc.cores': (n) => `${n}코어`,
    'pc.waiting': (n) => (n > 2 ? `메모리 기다리는 작업 ${n}개` : '메모리 기다리는 작업'),
    'pc.waitingFor': (h, m) => (h > 0 ? `${h}시간 ${m}분` : `${m}분`)
  }
};

let currentLanguage = 'en';
function t(key) {
  return (I18N[currentLanguage] && I18N[currentLanguage][key]) || I18N.en[key] || key;
}
function applyI18n() {
  document.querySelectorAll('[data-i18n]').forEach((el) => {
    el.textContent = t(el.dataset.i18n);
  });
  document.querySelectorAll('[data-i18n-html]').forEach((el) => {
    el.innerHTML = t(el.dataset.i18nHtml);
  });
}

let currentDisplayMode = 'used';
let currentErrorKey = null;
let dismissedErrorKey = null;
let currentClaudeErrorKey = null;
let dismissedClaudeErrorKey = null;
let settingsPanelOpen = false;
let claudeLoginErrorTimeout = null;
let currentPc = null;

function normalizePanelVisibility(value, fallback = true) {
  return typeof value === 'boolean' ? value : fallback;
}

function applyUiScale(scale) {
  const clamped = Math.max(0.7, Math.min(1.5, Number(scale) || 1));
  document.documentElement.style.zoom = String(clamped);
  setSmallTextSizes();
}

// At 10 and 11 screen pixels the pixel font draws C like O and 8 like 0.
function setSmallTextSizes() {
  const root = document.documentElement.style;
  const zoom = Number(root.zoom || 1) * devicePixelRatio;
  for (const [name, size] of [['--text-small', 12], ['--text-tiny', 10]]) {
    const onScreen = size * zoom;
    const isLegible = onScreen <= 9.4 || onScreen >= 11.6;
    root.setProperty(name, `${(isLegible ? onScreen : onScreen < 10.5 ? 9 : 12) / zoom}px`);
  }
}

function pickClosestScaleOption(scale) {
  const opts = [0.85, 1, 1.15, 1.3];
  let best = opts[0];
  let bestDiff = Math.abs(scale - best);
  for (const o of opts) {
    const d = Math.abs(scale - o);
    if (d < bestDiff) { best = o; bestDiff = d; }
  }
  return String(best);
}

function applyPanelVisibility(showClaude, showCodex, showGemini) {
  const nextShowClaude = normalizePanelVisibility(showClaude, true);
  const nextShowCodex = normalizePanelVisibility(showCodex, true);
  const nextShowGemini = normalizePanelVisibility(showGemini, false);
  claudeColumn.classList.toggle('col--hidden', !nextShowClaude);
  codexColumn.classList.toggle('col--hidden', !nextShowCodex);
  if (geminiColumn) geminiColumn.classList.toggle('col--hidden', !nextShowGemini);
  pcStrip.hidden = !currentPc || !showPcInput.checked;
}

function enforcePanelToggleRule(changedInput) {
  if (!showClaudeInput.checked && !showCodexInput.checked && !showGeminiInput.checked) {
    changedInput.checked = true;
  }
}

function syncSettingsInputs(settings) {
  const lang = settings.language === 'ko' ? 'ko' : 'en';
  if (currentLanguage !== lang) {
    currentLanguage = lang;
    applyI18n();
  }
  languageSelect.value = lang;
  displayModeSelect.value = normalizeDisplayMode(settings.displayMode);
  claudeSourceSelect.value = ['oauth', 'cookie'].includes(settings.claudeSource) ? settings.claudeSource : 'auto';
  refreshSecondsInput.value = Math.max(10, Math.round((settings.refreshIntervalMs || 60000) / 1000));
  const scale = Number(settings.uiScale);
  applyUiScale(Number.isFinite(scale) ? scale : 1);
  uiScaleSelect.value = pickClosestScaleOption(Number.isFinite(scale) ? scale : 1);
  alertsEnabledInput.checked = Boolean(settings.enableUsageAlerts);
  alertThresholdsInput.value = Array.isArray(settings.usageAlertThresholds) ? settings.usageAlertThresholds.join(',') : '30,60,80,90';
  openOnStartupInput.checked = Boolean(settings.openOnStartup);
  showClaudeInput.checked = normalizePanelVisibility(settings.showClaude, true);
  showCodexInput.checked = normalizePanelVisibility(settings.showCodex, true);
  showGeminiInput.checked = normalizePanelVisibility(settings.showGemini, false);
  showPcInput.checked = normalizePanelVisibility(settings.showPc, true);
  enforcePanelToggleRule(showClaudeInput.checked ? showCodexInput : showClaudeInput);
  applyPanelVisibility(showClaudeInput.checked, showCodexInput.checked, showGeminiInput.checked);
}

// What a dismissed error is remembered by. Numbers don't count: "next try in 4m"
// is the same news as "in 5m".
function errorKey(error) {
  return String(error).trim().replace(/\d+/g, '#');
}

function render(state) {
  const displayMode = normalizeDisplayMode(state.displayMode);
  currentDisplayMode = displayMode;
  renderCodexSection(state, displayMode);

  const codexState = state.codex || {};
  const isCodexConfigured = codexState.isConfigured !== false;
  const hasError = Boolean(state.error) && isCodexConfigured && !codexState.isCached;
  currentErrorKey = hasError ? errorKey(state.error) : null;
  const shouldShowError = hasError && currentErrorKey !== dismissedErrorKey;
  errorBanner.hidden = !shouldShowError;
  if (hasError) {
    errorText.textContent = String(state.error).trim();
  } else {
    dismissedErrorKey = null;
  }

  renderClaudeSection(state.claude, displayMode);
  renderGeminiSection(state.gemini);
}

function renderPcBar(bar, percent, text) {
  bar.classList.toggle('pixel-bar--disabled', percent === null);
  bar.querySelector('.bar-value').textContent = text;
  bar.querySelector('.bar-progress-fill').style.width = `${clampPercentForBar(percent)}%`;
}

function pcCell(className, text) {
  const cell = document.createElement('span');
  cell.className = className;
  cell.textContent = text;
  return cell;
}

// Who, and the program if that says more.
function pcName({ who, what }) {
  const name = pcCell('pc-name', '');
  name.append(pcCell('pc-who', who || what));
  name.title = who || what;
  if (who && who !== what) {
    name.append(pcCell('pc-what', what));
    name.title += ` · ${what}`;
  }
  return name;
}

// `pc` is null when no program measures this PC; `pc.load` while it has stopped.
function renderPc(pc) {
  currentPc = pc;
  showPcRow.hidden = !pc;
  pcStrip.hidden = !pc || !showPcInput.checked;
  if (pcStrip.hidden) {
    return;
  }
  const load = pc.load;
  const gpu = load?.gpu;
  const gb = (mb, digits) => (mb / 1024).toFixed(digits);
  renderPcBar(pcCpuBar, load ? load.cpu.pct : null, load ? `${Math.round(load.cpu.pct)}%` : '--');
  renderPcBar(
    pcRamBar,
    load ? (load.ram.used_mb / load.ram.total_mb) * 100 : null,
    load ? `${gb(load.ram.used_mb, 0)}/${gb(load.ram.total_mb, 0)} GB` : '--'
  );
  renderPcBar(pcGpuBar, gpu ? gpu.pct : null, gpu ? `${Math.round(gpu.pct)}%` : '--');
  pcTemperature.textContent = gpu ? `${Math.round(gpu.temp)}°C` : '';
  pcGpuBar.style.visibility = load && !gpu ? 'hidden' : '';

  if (!load) {
    pcUsers.replaceChildren(pcCell('', t('pc.noReading')));
    pcWaiting.replaceChildren();
    return;
  }
  // Something waits for memory: what matters then is who has it.
  const isShort = load.waiting.length > 0;
  const users = (isShort ? load.ram : load.cpu).top.slice(0, 3);
  pcUsers.replaceChildren(
    ...users.flatMap((user) => [
      pcName(user),
      pcCell(`pc-amount${isShort ? '' : ' pc-amount--sorted'}`, t('pc.cores')(user.cores.toFixed(1))),
      pcCell(`pc-amount${isShort ? ' pc-amount--sorted' : ''}`, `${gb(user.mb, user.mb < 10240 ? 1 : 0)} GB`)
    ])
  );
  pcWaiting.replaceChildren(
    ...(isShort ? [pcCell('pc-waiting-title', t('pc.waiting')(load.waiting.length))] : []),
    ...load.waiting.slice(0, 2).flatMap((task) => {
      const minutes = Math.max(1, Math.floor((Date.now() / 1000 - task.since) / 60));
      return [pcName(task), pcCell('pc-amount', t('pc.waitingFor')(Math.floor(minutes / 60), minutes % 60))];
    })
  );
}

function renderGeminiSection(state) {
  const s = state || {};
  const cloudAvailable = Boolean(s.cloudAvailable);
  const hasCloud = cloudAvailable && Array.isArray(s.quotas) && s.quotas.length > 0;

  geminiSection.classList.toggle('stack--disabled', !hasCloud);

  if (hasCloud) {
    geminiQuotaList.hidden = false;
    geminiFallback.hidden = true;
    renderGeminiQuotaList(s.quotas);
    return;
  }

  geminiQuotaList.hidden = true;
  geminiFallback.hidden = false;
  geminiTodayTag.textContent = s.cloudError ? 'cloud quota unavailable' : 'no quota data';
}

function renderGeminiQuotaList(quotas) {
  geminiQuotaList.innerHTML = '';
  for (const q of quotas) {
    const wrap = document.createElement('div');
    wrap.className = 'pixel-card-wrap';

    const bar = document.createElement('div');
    bar.className = 'pixel-bar pixel-bar--blue';

    const left = document.createElement('div');
    left.className = 'bar-left';
    const icon = document.createElement('img');
    icon.className = 'bar-icon';
    icon.src = './icon-5h.svg';
    icon.draggable = false;
    icon.alt = '';
    const label = document.createElement('span');
    label.className = 'bar-label';
    label.textContent = q.label || q.model;
    left.append(icon, label);

    const usedPct = clampPercentForBar(q.usedPercent);
    const remaining = 100 - usedPct;
    const value = document.createElement('span');
    value.className = 'bar-value';
    value.textContent = `${remaining.toFixed(usedPct < 0.1 ? 0 : 1)}%`;

    const progress = document.createElement('div');
    progress.className = 'bar-progress';
    const fill = document.createElement('span');
    fill.className = 'bar-progress-fill bar-progress-fill--blue';
    fill.style.width = `${usedPct}%`;
    progress.appendChild(fill);

    bar.append(left, value, progress);

    const resetTag = document.createElement('div');
    resetTag.className = 'reset-tag';
    const resetText = document.createElement('span');
    resetText.className = 'reset-tag-text';
    resetText.textContent = q.resetAt ? `reset ${formatResetAtIso(q.resetAt)}` : '';
    resetTag.appendChild(resetText);

    wrap.append(bar, resetTag);
    geminiQuotaList.appendChild(wrap);
  }
}

function formatResetAtIso(iso) {
  try {
    const target = new Date(iso).getTime();
    const diffSec = Math.max(0, Math.round((target - Date.now()) / 1000));
    if (diffSec === 0) return 'now';
    const h = Math.floor(diffSec / 3600);
    const m = Math.floor((diffSec % 3600) / 60);
    return h > 0 ? `in ${h}h ${m}m` : `in ${m}m`;
  } catch (_) { return ''; }
}

function renderAccountTag(el, label) {
  const text = typeof label === 'string' ? label.trim() : '';
  el.hidden = !text;
  el.textContent = text;
  el.title = text;
}

// Shown while the numbers are from an earlier reading; hovering tells why.
function renderAgeTag(el, state, error) {
  el.hidden = !state.isCached;
  if (!state.isCached) {
    return;
  }
  const minutes = Math.max(1, Math.round(state.ageSeconds / 60));
  el.textContent = t('age.fmt')(Math.floor(minutes / 60), minutes % 60);
  el.title = String(error || '').trim();
}

function renderCodexSection(state, displayMode) {
  const codexState = state.codex || {};
  const isConfigured = codexState.isConfigured !== false;
  const needsLogin = Boolean(codexState.needsLogin);
  const isCached = Boolean(codexState.isCached);
  const disable = !isConfigured || needsLogin;

  const planSuffix = state.planType && state.planType !== 'CODEX' && state.planType !== 'UNKNOWN'
    ? ` · ${String(state.planType).toLowerCase()}`
    : '';
  renderAccountTag(codexAccountTag, codexState.accountEmail ? codexState.accountEmail + planSuffix : '');
  renderAgeTag(codexAgeTag, codexState, state.error);

  codexSection.classList.toggle('stack--disabled', disable);
  codexPrimaryBar.classList.toggle('pixel-bar--disabled', disable);
  codexSecondaryBar.classList.toggle('pixel-bar--disabled', disable);
  codexPrimaryBar.classList.toggle('pixel-bar--stale', isCached);
  codexSecondaryBar.classList.toggle('pixel-bar--stale', isCached);

  if (disable) {
    showWindowCards({ primaryValue, secondaryValue }, false, false);
  }

  if (!isConfigured) {
    primaryValue.textContent = 'OFF';
    secondaryValue.textContent = '--';
    primaryProgress.style.width = '0%';
    secondaryProgress.style.width = '0%';
    primaryReset.textContent = t('codex.notConfigured');
    secondaryReset.textContent = t('codex.runCli');
    return;
  }

  if (needsLogin) {
    primaryValue.textContent = '--%';
    secondaryValue.textContent = '--%';
    primaryProgress.style.width = '0%';
    secondaryProgress.style.width = '0%';
    primaryReset.textContent = t('codex.expired');
    secondaryReset.textContent = t('codex.runCli');
    return;
  }

  renderUsageSection(
    { primaryValue, secondaryValue, primaryProgress, secondaryProgress, primaryReset, secondaryReset },
    state,
    displayMode
  );
}

// Some plans have no 5-hour (or no weekly) limit. Hide that card, but keep both
// as placeholders when there is no reading at all.
function showWindowCards(elements, hasPrimary, hasSecondary) {
  const none = !hasPrimary && !hasSecondary;
  elements.primaryValue.closest('.pixel-card-wrap').hidden = !hasPrimary && !none;
  elements.secondaryValue.closest('.pixel-card-wrap').hidden = !hasSecondary && !none;
}

// An old reading knows no percentage for a limit that was reset since then.
function hasLimit(window) {
  return Number.isFinite(window?.usedPercent) || Number.isFinite(window?.resetAfterSeconds);
}

function renderUsageSection(elements, state, displayMode) {
  showWindowCards(elements, hasLimit(state.primary), hasLimit(state.secondary));
  const primary = resolveDisplayPercent(state.primary?.usedPercent, displayMode);
  const secondary = resolveDisplayPercent(state.secondary?.usedPercent, displayMode);

  elements.primaryValue.textContent = formatPercent(primary);
  elements.secondaryValue.textContent = formatPercent(secondary);
  elements.primaryProgress.style.width = `${clampPercentForBar(primary)}%`;
  elements.secondaryProgress.style.width = `${clampPercentForBar(secondary)}%`;
  elements.primaryReset.textContent = formatReset(state.primary?.resetAfterSeconds);
  elements.secondaryReset.textContent = formatReset(state.secondary?.resetAfterSeconds);
}

function renderClaudeScopedList(scoped, displayMode, isCached = false) {
  const items = Array.isArray(scoped) ? scoped : [];
  claudeScopedList.hidden = items.length === 0;
  claudeScopedList.innerHTML = '';
  for (const item of items) {
    const wrap = document.createElement('div');
    wrap.className = 'pixel-card-wrap';

    const bar = document.createElement('div');
    bar.className = `pixel-bar pixel-bar--rose${isCached ? ' pixel-bar--stale' : ''}`;

    const left = document.createElement('div');
    left.className = 'bar-left';
    const icon = document.createElement('img');
    icon.className = 'bar-icon';
    icon.src = './icon-week.svg';
    icon.draggable = false;
    icon.alt = '';
    const label = document.createElement('span');
    label.className = 'bar-label';
    label.textContent = String(item.label || '').toUpperCase();
    left.append(icon, label);

    const displayPct = resolveDisplayPercent(item.usedPercent, displayMode);
    const value = document.createElement('span');
    value.className = 'bar-value';
    value.textContent = formatPercent(displayPct);

    const progress = document.createElement('div');
    progress.className = 'bar-progress';
    const fill = document.createElement('span');
    fill.className = 'bar-progress-fill bar-progress-fill--rose';
    fill.style.width = `${clampPercentForBar(displayPct)}%`;
    progress.appendChild(fill);

    bar.append(left, value, progress);

    const resetTag = document.createElement('div');
    resetTag.className = 'reset-tag';
    const resetText = document.createElement('span');
    resetText.className = 'reset-tag-text';
    resetText.textContent = formatReset(item.resetAfterSeconds);
    resetTag.appendChild(resetText);

    wrap.append(bar, resetTag);
    claudeScopedList.appendChild(wrap);
  }
}

function renderClaudeSection(claudeState, displayMode) {
  const state = claudeState || {};
  const isConfigured = Boolean(state.isConfigured);
  const needsLogin = Boolean(state.needsLogin);
  const disableBars = !isConfigured || needsLogin;
  const isCached = Boolean(state.isCached);
  claudeSection.classList.toggle('stack--disabled', disableBars);
  claudePrimaryBar.classList.toggle('pixel-bar--disabled', disableBars);
  claudeSecondaryBar.classList.toggle('pixel-bar--disabled', disableBars);
  claudePrimaryBar.classList.toggle('pixel-bar--stale', isCached && !disableBars);
  claudeSecondaryBar.classList.toggle('pixel-bar--stale', isCached && !disableBars);
  claudeLoginWrap.hidden = !disableBars || !(state.usesCliLogin || state.canSignInHere);
  claudeLoginBtn.hidden = !state.canSignInHere;
  const cliHint = state.canSignInHere ? 'claudeCliOrWebLoginHint' : 'claudeCliLoginHint';
  claudeLoginHint.textContent = t(state.usesCliLogin ? cliHint : 'claudeLoginHint');
  renderAccountTag(claudeAccountTag, state.accountLabel);
  renderAgeTag(claudeAgeTag, state, state.error);
  if (disableBars) {
    showWindowCards(
      { primaryValue: claudePrimaryValue, secondaryValue: claudeSecondaryValue },
      false,
      false
    );
  }

  if (!isConfigured) {
    claudePrimaryValue.textContent = '--%';
    claudeSecondaryValue.textContent = '--%';
    claudePrimaryProgress.style.width = '0%';
    claudeSecondaryProgress.style.width = '0%';
    claudePrimaryReset.textContent = t('claude.notSignedIn');
    claudeSecondaryReset.textContent = t(state.canSignInHere ? 'claude.clickLoginBelow' : 'claude.runCli');
    claudeErrorBanner.hidden = true;
    dismissedClaudeErrorKey = null;
    currentClaudeErrorKey = null;
    renderClaudeScopedList([], displayMode);
    return;
  }

  if (needsLogin) {
    claudePrimaryValue.textContent = '--%';
    claudeSecondaryValue.textContent = '--%';
    claudePrimaryProgress.style.width = '0%';
    claudeSecondaryProgress.style.width = '0%';
    claudePrimaryReset.textContent = t(state.usesCliLogin ? 'claude.expired' : 'claude.loginRequired');
    claudeSecondaryReset.textContent = t(state.usesCliLogin ? 'claude.runCli' : 'claude.session');
    claudeErrorBanner.hidden = true;
    dismissedClaudeErrorKey = null;
    currentClaudeErrorKey = null;
    renderClaudeScopedList([], displayMode);
    return;
  }

  renderUsageSection(
    {
      primaryValue: claudePrimaryValue,
      secondaryValue: claudeSecondaryValue,
      primaryProgress: claudePrimaryProgress,
      secondaryProgress: claudeSecondaryProgress,
      primaryReset: claudePrimaryReset,
      secondaryReset: claudeSecondaryReset
    },
    state,
    displayMode
  );

  renderClaudeScopedList(state.scoped, displayMode, isCached);

  const hasClaudeError = Boolean(state.error) && !state.isCached;
  currentClaudeErrorKey = hasClaudeError ? errorKey(state.error) : null;
  const shouldShowClaudeError = hasClaudeError && currentClaudeErrorKey !== dismissedClaudeErrorKey;
  claudeErrorBanner.hidden = !shouldShowClaudeError;
  if (hasClaudeError) {
    claudeErrorText.textContent = String(state.error).trim();
  } else {
    dismissedClaudeErrorKey = null;
  }
}

function formatReset(totalSeconds) {
  if (typeof totalSeconds !== 'number' || !Number.isFinite(totalSeconds)) {
    return t('reset.dashes');
  }
  const seconds = Math.max(0, Math.round(totalSeconds));
  const days = Math.floor(seconds / 86400);
  const hours = Math.floor((seconds % 86400) / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  return t('reset.fmt')(days, hours, minutes);
}

function formatPercent(value) {
  if (typeof value !== 'number' || !Number.isFinite(value)) {
    return '--%';
  }
  return `${Math.round(value)}%`;
}

function normalizeDisplayMode(mode) {
  return String(mode || '').toLowerCase() === 'left' ? 'left' : 'used';
}

function parseThresholds(text) {
  if (!text || !String(text).trim()) {
    return [];
  }
  return String(text)
    .split(',')
    .map((item) => Number(item.trim()))
    .filter((item) => Number.isFinite(item))
    .map((item) => Math.round(item));
}

function resolveDisplayPercent(value, mode) {
  if (typeof value !== 'number' || !Number.isFinite(value)) {
    return null;
  }
  const rounded = Math.max(0, Math.min(Math.round(value), 100));
  if (mode === 'left') {
    return 100 - rounded;
  }
  return rounded;
}

function clampPercentForBar(value) {
  if (typeof value !== 'number' || !Number.isFinite(value)) {
    return 0;
  }
  return Math.max(0, Math.min(Math.round(value), 100));
}

const firstRunOverlay = document.getElementById('firstRunOverlay');
const firstRunConsent = document.getElementById('firstRunConsent');
const firstRunPanels = document.getElementById('firstRunPanels');
const firstRunContinueBtn = document.getElementById('firstRunContinueBtn');
const firstRunQuitBtn = document.getElementById('firstRunQuitBtn');

function showFirstRunStep(step) {
  firstRunConsent.hidden = step !== 'consent';
  firstRunPanels.hidden = step !== 'panels';
}

function hideFirstRun() {
  firstRunOverlay.hidden = true;
}

firstRunQuitBtn.addEventListener('click', () => {
  window.codexWidget.hide();
});

firstRunContinueBtn.addEventListener('click', () => {
  showFirstRunStep('panels');
});

firstRunPanels.querySelectorAll('[data-panel-pick]').forEach((btn) => {
  btn.addEventListener('click', async () => {
    const pick = btn.dataset.panelPick;
    const showClaude = pick !== 'codex';
    const showCodex = pick !== 'claude';
    btn.disabled = true;
    try {
      const next = await window.codexWidget.acceptConsent(showClaude, showCodex);
      syncSettingsInputs(next);
      hideFirstRun();
    } finally {
      btn.disabled = false;
    }
  });
});

window.codexWidget.onState(render);
// Also fires when the widget is moved to a screen with another scale.
window.addEventListener('resize', setSmallTextSizes);
window.codexWidget.onPc(renderPc);
languageSelect.addEventListener('change', () => {
  currentLanguage = languageSelect.value === 'ko' ? 'ko' : 'en';
  applyI18n();
});

applyI18n();
window.codexWidget.getSettings().then((settings) => {
  syncSettingsInputs(settings);
  // After the settings, so the first render already uses the chosen language.
  window.codexWidget.getInitialState().then(render);
  window.codexWidget.getPc().then((pc) => {
    renderPc(pc);
    // The window grows and shrinks with the strip. Wait for a size that stays: it
    // may be in the middle of being resized by hand.
    let timer;
    new ResizeObserver(() => {
      clearTimeout(timer);
      timer = setTimeout(() => {
        window.codexWidget.setPcHeight(Math.round(pcStrip.getBoundingClientRect().height * devicePixelRatio));
      }, 300);
    }).observe(pcStrip);
  });
  if (!settings.consentAccepted) {
    showFirstRunStep('consent');
    firstRunOverlay.hidden = false;
  }
});

hideButton.addEventListener('click', () => {
  window.codexWidget.hide();
});

errorCloseButton.addEventListener('click', () => {
  if (currentErrorKey) {
    dismissedErrorKey = currentErrorKey;
  }
  errorBanner.hidden = true;
  window.codexWidget.refreshNow();
});

claudeErrorCloseButton.addEventListener('click', () => {
  if (currentClaudeErrorKey) {
    dismissedClaudeErrorKey = currentClaudeErrorKey;
  }
  claudeErrorBanner.hidden = true;
  window.codexWidget.refreshNow();
});

settingsToggleButton.addEventListener('click', () => {
  settingsPanelOpen = !settingsPanelOpen;
  settingsPanel.hidden = !settingsPanelOpen;
});

showClaudeInput.addEventListener('change', () => {
  enforcePanelToggleRule(showClaudeInput);
  applyPanelVisibility(showClaudeInput.checked, showCodexInput.checked, showGeminiInput.checked);
});

showCodexInput.addEventListener('change', () => {
  enforcePanelToggleRule(showCodexInput);
  applyPanelVisibility(showClaudeInput.checked, showCodexInput.checked, showGeminiInput.checked);
});

showGeminiInput.addEventListener('change', () => {
  enforcePanelToggleRule(showGeminiInput);
  applyPanelVisibility(showClaudeInput.checked, showCodexInput.checked, showGeminiInput.checked);
});

showPcInput.addEventListener('change', () => {
  renderPc(currentPc);
});

uiScaleSelect.addEventListener('change', () => {
  applyUiScale(Number(uiScaleSelect.value) || 1);
});

settingsSaveButton.addEventListener('click', async () => {
  enforcePanelToggleRule(showClaudeInput.checked ? showCodexInput : showClaudeInput);
  const payload = {
    language: languageSelect.value === 'ko' ? 'ko' : 'en',
    displayMode: normalizeDisplayMode(displayModeSelect.value),
    claudeSource: claudeSourceSelect.value,
    refreshIntervalMs: Math.max(10, Number(refreshSecondsInput.value || 60)) * 1000,
    enableUsageAlerts: Boolean(alertsEnabledInput.checked),
    usageAlertThresholds: parseThresholds(alertThresholdsInput.value),
    openOnStartup: Boolean(openOnStartupInput.checked),
    showClaude: Boolean(showClaudeInput.checked),
    showCodex: Boolean(showCodexInput.checked),
    showGemini: Boolean(showGeminiInput.checked),
    showPc: Boolean(showPcInput.checked),
    uiScale: Number(uiScaleSelect.value) || 1
  };

  settingsSaveButton.disabled = true;
  try {
    const next = await window.codexWidget.updateSettings(payload);
    syncSettingsInputs(next);
    settingsPanel.hidden = true;
    settingsPanelOpen = false;
  } finally {
    settingsSaveButton.disabled = false;
  }
});

settingsRefreshButton.addEventListener('click', () => {
  window.codexWidget.refreshNow(true);
});

claudeLoginBtn.addEventListener('click', async () => {
  claudeLoginBtn.disabled = true;
  claudeLoginBtn.textContent = 'OPENING...';
  try {
    // claude_login resolves with no payload on success and rejects on failure.
    await window.codexWidget.claudeLogin();
  } catch (err) {
    currentClaudeErrorKey = String(err || 'Claude login failed.');
    claudeErrorText.textContent = currentClaudeErrorKey;
    claudeErrorBanner.hidden = false;
    if (claudeLoginErrorTimeout) {
      clearTimeout(claudeLoginErrorTimeout);
    }
    claudeLoginErrorTimeout = setTimeout(() => {
      claudeErrorBanner.hidden = true;
    }, 4000);
  } finally {
    claudeLoginBtn.disabled = false;
    claudeLoginBtn.textContent = 'LOGIN';
  }
});

claudeLogoutButton.addEventListener('click', async () => {
  claudeLogoutButton.disabled = true;
  try {
    await window.codexWidget.claudeLogout();
  } finally {
    claudeLogoutButton.disabled = false;
  }
});

geminiErrorCloseButton.addEventListener('click', () => {
  geminiErrorBanner.hidden = true;
});
