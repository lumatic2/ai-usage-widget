// The desktop on the page. It shows the widget's own pages with sample numbers, and
// does for them what the app does: keeps the settings, moves the window, hides it.
const byId = (id) => document.getElementById(id);
const stage = document.querySelector('.desktop');
const widget = byId('widget');
const settingsWindow = byId('settings');
const settingsPage = settingsWindow.querySelector('iframe');

const room = () => stage.clientWidth;
// On a phone the panels stand below each other.
const isNarrow = () => room() < 840;

const [hour, day] = [3600, 86400];
const sample = {
  claude: {
    isConfigured: true,
    accountLabel: 'you@example.com · Max',
    primary: { usedPercent: 42, resetAfterSeconds: 2.56 * hour },
    secondary: { usedPercent: 74, resetAfterSeconds: 3.6 * day },
    scoped: [{ label: 'Fable', usedPercent: 5, resetAfterSeconds: 3.6 * day }]
  },
  codex: {
    isConfigured: true,
    accountEmail: 'you@example.com',
    plan: 'Pro 100',
    primary: { usedPercent: 91, resetAfterSeconds: 0.7 * hour },
    secondary: { usedPercent: 24, resetAfterSeconds: 4.65 * day }
  },
  gemini: {
    isConfigured: true,
    quotas: [
      { label: 'PRO', usedPercent: 12, resetAt: new Date(Date.now() + 9 * hour * 1000) },
      { label: 'FLASH', usedPercent: 3, resetAt: new Date(Date.now() + 9 * hour * 1000) }
    ]
  }
};
let settings = {
  language: document.documentElement.lang,
  consentAccepted: true,
  showClaude: true,
  showCodex: true,
  showGemini: false,
  showPc: false,
  pcUsers: 1,
  hidden: isNarrow() ? ['claudeModels'] : [],
  displayMode: 'used',
  uiScale: 1,
  claudeSource: 'auto',
  alwaysOnTop: true,
  openOnStartup: true
};

// ---- the widget's window

// By the number of panels, as in the app.
const WIDTHS = [410, 410, 780, 1150];
const place = { x: 0, y: 0 };

function fitWidth() {
  const panels = [settings.showClaude, settings.showCodex, settings.showGemini].filter(Boolean).length;
  const width = isNarrow() ? Math.min(410, room() - 16) : Math.min(WIDTHS[panels] * settings.uiScale, room());
  widget.style.width = `${width}px`;
  widget.contentDocument.documentElement.classList.toggle('is-narrow', isNarrow());
  move(0, 0);
}

function move(x, y) {
  const free = { x: room() - widget.offsetWidth, y: stage.clientHeight - 90 };
  place.x = Math.min(Math.max(place.x + x, 0), Math.max(free.x, 0));
  place.y = Math.min(Math.max(place.y + y, 0), free.y);
  widget.style.translate = `${place.x}px ${place.y}px`;
}

function showWidget(isShown) {
  widget.hidden = !isShown;
  byId('tray').classList.toggle('is-calling', !isShown);
  if (!isShown) settingsWindow.hidden = true;
}

// ---- the app, for the pages of the widget

const app = {
  get_settings: () => settings,
  get_initial_state: () => sample,
  get_pc: () => null,
  update_settings({ partial }) {
    settings = { ...settings, ...partial };
    fitWidth();
    for (const tell of listeners) tell(settings);
    return settings;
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
    let last;
    const follow = (event) => {
      if (last) move(event.screenX - last.x, event.screenY - last.y);
      last = { x: event.screenX, y: event.screenY };
    };
    page.addEventListener('mousemove', follow);
    page.addEventListener('mouseup', () => page.removeEventListener('mousemove', follow), { once: true });
  }
};
const listeners = new Set();
const base = new URL('.', document.currentScript?.src ?? document.querySelector('script[src$="desktop.js"]').src);

window.desktop = {
  connect: (page, version) => ({
    core: {
      async invoke(command, values) {
        if (command === 'fit_height') page.frameElement.style.height = `${values.height / page.devicePixelRatio}px`;
        if (command === 'plugin:app|version') return version;
        return app[command]?.(values);
      }
    },
    event: { listen: (event, run) => event === 'settings' && listeners.add((payload) => run({ payload })) }
  })
};

widget.addEventListener('load', () => {
  // Not in the app: panels below each other, and no edges to pull at.
  const style = widget.contentDocument.createElement('style');
  style.textContent = '.resize-handle { display: none } .is-narrow .two-col { flex-direction: column; align-items: stretch; gap: 26px }';
  widget.contentDocument.head.append(style);
  place.x = isNarrow() ? 8 : 40;
  place.y = isNarrow() ? 10 : 72;
  showWidget(true);
  fitWidth();
}, { once: true });
widget.src = new URL('widget/index.html', base);
window.addEventListener('resize', fitWidth);

byId('tray').addEventListener('click', () => showWidget(widget.hidden));
byId('closeSettings').addEventListener('click', () => { settingsWindow.hidden = true; });
const showTime = () => {
  byId('clock').textContent = new Date().toLocaleTimeString(document.documentElement.lang, { hour: 'numeric', minute: '2-digit' });
};
showTime();
setInterval(showTime, 10_000);

// ---- the sentence for agents

byId('copy').addEventListener('click', async ({ currentTarget: button }) => {
  await navigator.clipboard.writeText(byId('prompt').textContent);
  const { textContent } = button;
  button.textContent = button.dataset.done;
  setTimeout(() => { button.textContent = textContent; }, 2000);
});
