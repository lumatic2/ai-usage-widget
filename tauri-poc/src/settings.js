// The settings window. Every change applies at once, to be seen on the widget.
const { invoke } = window.__TAURI__.core;
const byId = (id) => document.getElementById(id);
const all = (selector) => [...document.querySelectorAll(selector)];

let settings;
let hasPc = false;
// Changes are sent one after the other. Until the last one has arrived, any answer is
// older than what the window shows.
let lastSent = Promise.resolve();
let onTheWay = 0;

const activeThresholds = () => (settings.enableUsageAlerts ? settings.usageAlertThresholds : []);

function createThresholds() {
  const offered = new Set([30, 40, 50, 60, 70, 80, 90, 100, ...settings.usageAlertThresholds]);
  byId('thresholds').replaceChildren(...[...offered].sort((a, b) => a - b).map((percent) => {
    const label = document.createElement('label');
    label.innerHTML = `<input type="checkbox" data-threshold="${percent}" /><span>${percent}%</span>`;
    return label;
  }));
}

function render() {
  setLanguage(settings.language);
  const has = { pc: hasPc, webLogin: settings.hasWebLogin };
  for (const element of all('[data-needs]')) element.hidden = !has[element.dataset.needs];

  for (const input of all('[data-setting]')) {
    const value = settings[input.dataset.setting];
    if (input.type === 'checkbox') input.checked = value;
    else if (input.type === 'radio') input.checked = input.value === String(value);
    else input.value = value;
  }
  for (const input of all('[data-part]')) input.checked = !settings.hidden.includes(input.dataset.part);
  for (const input of all('[data-threshold]')) input.checked = activeThresholds().includes(Number(input.dataset.threshold));

  for (const group of all('[data-of]')) {
    for (const input of group.querySelectorAll('input')) input.disabled = !settings[group.dataset.of];
  }
  // One panel has to stay.
  const panels = all('.panel input').filter((input) => !input.closest('[hidden]'));
  for (const input of panels) input.disabled = input.checked && panels.filter((panel) => panel.checked).length === 1;
}

function receive(next) {
  if (onTheWay) return;
  settings = next;
  render();
}

function send(partial) {
  Object.assign(settings, partial);
  render();
  onTheWay += 1;
  lastSent = lastSent
    .then(() => invoke('update_settings', { partial }))
    // Not saved: back to what is.
    .catch(() => invoke('get_settings'))
    .then((next) => {
      onTheWay -= 1;
      receive(next);
    });
}

document.addEventListener('change', ({ target }) => {
  const partial = {};
  if (target.dataset.part) {
    partial.hidden = all('[data-part]').filter((input) => !input.checked).map((input) => input.dataset.part);
  } else if (target.dataset.threshold) {
    const chosen = all('[data-threshold]').filter((input) => input.checked).map((input) => Number(input.dataset.threshold));
    partial.enableUsageAlerts = chosen.length > 0;
    if (chosen.length) partial.usageAlertThresholds = chosen;
  } else if (target.type === 'checkbox') {
    partial[target.dataset.setting] = target.checked;
  } else {
    partial[target.dataset.setting] = isNaN(target.value) ? target.value : Number(target.value);
  }
  send(partial);
});

document.addEventListener('keydown', ({ key }) => {
  if (key === 'Escape') invoke('plugin:window|close');
});
document.addEventListener('contextmenu', (event) => event.preventDefault());
byId('signOut').addEventListener('click', () => invoke('claude_logout'));
byId('quit').addEventListener('click', () => invoke('quit'));

(async () => {
  const [first, pc, version] = await Promise.all([invoke('get_settings'), invoke('get_pc'), invoke('plugin:app|version')]);
  settings = first;
  hasPc = pc !== null;
  byId('version').textContent = `v${version}`;
  createThresholds();
  render();
  window.__TAURI__.event.listen('settings', ({ payload }) => receive(payload));
  // The window appears once it knows its height.
  new ResizeObserver(() => {
    invoke('fit_height', { height: Math.ceil(byId('content').getBoundingClientRect().height * devicePixelRatio) });
  }).observe(byId('content'));
})();
