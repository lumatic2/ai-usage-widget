// The widget on the page: its own pages with sample numbers. This does for them what the
// app does, and lets an evening, a night and a morning go by while the page is scrolled.
const byId = (id) => document.getElementById(id);
const story = document.querySelector('.story');
const facts = [...document.querySelectorAll('.fact')];
const pinned = document.querySelector('.pinned');
const widget = byId('widget');
const settingsWindow = byId('settings');
const settingsPage = settingsWindow.querySelector('iframe');
// On a phone the widget stands above the text, not beside it.
const isNarrow = () => matchMedia('(max-width: 919px)').matches;
const clamp = (value, low, high) => Math.min(Math.max(value, low), high);

// ---- the hour, by how far the page is scrolled

// 0 while a fact is still below the screen, 1 when it fills it, 2 when it is gone. On a
// phone its text is there earlier.
const passed = (fact) => clamp(1 - fact.getBoundingClientRect().top / innerHeight + (isNarrow() ? .35 : 0), 0, 2);
const between = (value, from, to) => clamp((value - from) / (to - from), 0, 1);

function storyNow() {
  const [colors, account, parts] = facts.map(passed);
  return {
    evening: between(colors, .4, 1.2),
    isSwitched: account > .95,
    morning: between(parts, .3, 1.2),
    parts: ['claudeModels', 'account'].slice(0, parts > 1.1 ? 2 : parts > .9 ? 1 : 0),
    mode: parts > 1.3 ? 'left' : 'used'
  };
}

const [minute, hour, day] = [60, 3600, 86400];
function limitsAt({ evening, isSwitched, morning }) {
  const [gone, slept] = [evening * 250 * minute, morning * 410 * minute];
  const limit = (usedPercent, resetAfterSeconds) => ({ usedPercent: Math.round(usedPercent), resetAfterSeconds: Math.round(resetAfterSeconds / minute) * minute + 1 });
  const mine = {
    accountLabel: 'you@example.com · Max',
    primary: limit(12 + evening * 84, 4.75 * hour - gone),
    secondary: limit(38 + evening * 9, 3.6 * day - gone),
    scoped: [{ label: 'Fable', ...limit(5 + evening * 7, 3.6 * day - gone) }]
  };
  // In the morning the 5 hours have begun again.
  const team = {
    accountLabel: 'team@example.com · Team',
    primary: morning < .5 ? limit(18, 3.1 * hour - slept) : limit(2, 4.8 * hour),
    secondary: limit(61, 5.2 * day - slept),
    scoped: [{ label: 'Fable', ...limit(22, 5.2 * day - slept) }]
  };
  return {
    claude: { isConfigured: true, ...(isSwitched ? team : mine) },
    codex: {
      isConfigured: true,
      accountEmail: 'you@example.com',
      plan: 'Pro 100',
      primary: morning < .5 ? limit(8 + evening * 49, 4.9 * hour - gone) : limit(0, 5 * hour),
      secondary: limit(24 + evening * 5, 4.65 * day - gone - slept)
    },
    gemini: { isConfigured: true, quotas: [{ label: 'PRO', usedPercent: 12, resetAt: null }, { label: 'FLASH', usedPercent: 3, resetAt: null }] }
  };
}

// For those who switch the strip on.
const user = (who, cores, mb) => ({ who, what: who, cores, mb });
const pc = {
  cpu: { pct: 83, cores: 16, top: [user('rustc', 9.8, 2900), user('chrome', 1.1, 5120), user('node', .8, 2350), user('Windows', .6, 3480), user('blender', .4, 4200)] },
  ram: { used_mb: 21400, total_mb: 32540, top: [user('chrome', 1.1, 5120), user('blender', .4, 4200), user('Windows', .6, 3480), user('rustc', 9.8, 2900), user('node', .8, 2350)] },
  gpu: { temp: 61, pct: 46, top: [{ who: 'blender', what: 'blender', pct: 38 }, { who: 'chrome', what: 'chrome', pct: 6 }, { who: 'Windows', what: 'dwm', pct: 2 }] },
  waiting: null
};

let chosen = {
  language: document.documentElement.lang,
  consentAccepted: true,
  showClaude: true,
  showCodex: true,
  showGemini: false,
  showPc: false,
  pcUsers: 1,
  hidden: [],
  displayMode: 'used',
  uiScale: 1,
  claudeSource: 'auto',
  checkUpdates: true,
  alwaysOnTop: true,
  openOnStartup: true
};
// What a visitor has set stays; the story changes nothing then.
let isTouched = false;
let now = storyNow();
const settingsNow = () => (isTouched ? chosen : { ...chosen, hidden: now.parts, displayMode: now.mode });

const listeners = {};
const tell = (event, payload) => listeners[event]?.forEach((run) => run({ payload }));
const last = {};
function tellIfNew(event, payload) {
  const text = JSON.stringify(payload);
  if (last[event] !== text) tell(event, payload);
  last[event] = text;
}

function follow() {
  now = storyNow();
  const limits = limitsAt(now);
  tellIfNew('settings', settingsNow());
  tellIfNew('widget-state', limits);
  scene.show({ time: now.evening + now.morning, bars: [limits.claude.primary, limits.claude.secondary].map((limit) => limit.usedPercent / 100) });
  for (const fact of facts) fact.classList.toggle('is-over', isNarrow() && fact.getBoundingClientRect().bottom < innerHeight - 40);
  const time = new Date(2026, 0, 1, 19, 10 + Math.round((now.evening * 250 + now.morning * 410) / 10) * 10);
  byId('clock').textContent = time.toLocaleTimeString(document.documentElement.lang, { hour: 'numeric', minute: '2-digit' });
}

let isWaiting = false;
addEventListener('scroll', () => {
  if (isWaiting) return;
  isWaiting = true;
  requestAnimationFrame(() => { isWaiting = false; follow(); });
}, { passive: true });

// ---- the widget's window

const place = { x: 0, y: 0 };

function move(x, y) {
  const home = pinned.getBoundingClientRect();
  const room = { x: innerWidth - widget.offsetWidth - 8, y: innerHeight - widget.offsetHeight - 52 };
  place.x = clamp(place.x + x, 8 - home.left, Math.max(8, room.x) - home.left);
  place.y = clamp(place.y + y, 8 - home.top, Math.max(8, room.y) - home.top);
  widget.style.translate = `${place.x}px ${place.y}px`;
}

function fitWidth() {
  widget.style.width = `${Math.min(410 * chosen.uiScale, isNarrow() ? pinned.clientWidth : innerWidth - 16)}px`;
}

function showWidget(isShown) {
  widget.hidden = !isShown;
  byId('tray').classList.toggle('is-calling', !isShown);
  if (!isShown) settingsWindow.hidden = true;
}

// ---- the app, for the pages of the widget

const base = new URL('.', document.currentScript?.src ?? document.querySelector('script[src$="desktop.js"]').src);
const app = {
  get_settings: settingsNow,
  get_initial_state: () => limitsAt(now),
  get_pc: () => pc,
  has_orca: () => false,
  get_update: () => null,
  update_settings({ partial }) {
    chosen = { ...settingsNow(), ...partial };
    isTouched = true;
    fitWidth();
    tellIfNew('settings', chosen);
    return chosen;
  },
  open_settings() {
    settingsWindow.hidden = false;
    settingsPage.src ||= new URL('widget/settings.html', base);
  },
  hide_widget: () => showWidget(false),
  quit: () => showWidget(false),
  'plugin:window|close': () => { settingsWindow.hidden = true; },
  'plugin:window|start_dragging'() {
    const page = widget.contentWindow;
    let before;
    const drag = (event) => {
      if (before) move(event.screenX - before.x, event.screenY - before.y);
      before = { x: event.screenX, y: event.screenY };
    };
    page.addEventListener('mousemove', drag);
    page.addEventListener('mouseup', () => page.removeEventListener('mousemove', drag), { once: true });
  }
};

window.desktop = {
  connect: (page, version) => ({
    core: {
      async invoke(command, values) {
        // While the widget is not shown yet, its page has no height.
        if (command === 'fit_height' && values.height) {
          const height = `${values.height / page.devicePixelRatio}px`;
          page.frameElement.style.height = height;
          if (page.frameElement === widget) story.style.setProperty('--widget-height', height);
        }
        if (command === 'plugin:app|version') return version;
        return structuredClone(app[command]?.(values));
      }
    },
    event: { listen: (event, run) => (listeners[event] ??= new Set()).add(run) }
  })
};

widget.addEventListener('load', () => {
  // Not in the app: panels below each other, and no edges to pull at.
  const style = widget.contentDocument.createElement('style');
  style.textContent = '.resize-handle { display: none } .two-col { flex-direction: column; align-items: stretch; gap: 20px }';
  widget.contentDocument.head.append(style);
  showWidget(true);
  fitWidth();
}, { once: true });
widget.src = new URL('widget/index.html', base);
addEventListener('resize', () => { fitWidth(); follow(); });
follow();

byId('tray').addEventListener('click', () => showWidget(widget.hidden));
byId('closeSettings').addEventListener('click', () => { settingsWindow.hidden = true; });

// ---- the sentence for agents

const copyLabel = byId('copy').firstElementChild;
const copyWord = copyLabel.textContent;
let copiedTimer;
byId('copy').addEventListener('click', async ({ currentTarget: button }) => {
  const sentence = byId('prompt');
  try {
    await navigator.clipboard.writeText(sentence.textContent);
  } catch {
    // The browser doesn't allow it. Selected, the sentence can be copied by hand.
    getSelection().selectAllChildren(sentence);
    return;
  }
  copyLabel.textContent = button.dataset.done;
  clearTimeout(copiedTimer);
  copiedTimer = setTimeout(() => { copyLabel.textContent = copyWord; }, 2000);
});
