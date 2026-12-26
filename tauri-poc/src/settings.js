// The settings window. Every change applies at once, to be seen on the widget.
const { invoke } = window.__TAURI__.core;
const byId = (id) => document.getElementById(id);
const all = (selector) => [...document.querySelectorAll(selector)];

let settings;
// What the choices with `data-needs` are for.
let there = {};
// Changes are sent one after the other. Until the last one has arrived, any answer is
// older than what the window shows.
let lastSent = Promise.resolve();
let onTheWay = 0;

function render() {
  setLanguage(settings.language);
  for (const element of all('[data-needs]')) element.hidden = !there[element.dataset.needs];

  for (const input of all('[data-setting]')) {
    const value = settings[input.dataset.setting];
    if (input.type === 'checkbox') input.checked = value;
    else if (input.type === 'radio') input.checked = input.value === String(value);
    else input.value = value;
  }
  for (const input of all('[data-part]')) input.checked = !settings.hidden.includes(input.dataset.part);

  for (const group of all('[data-of]')) {
    for (const input of group.querySelectorAll('input')) input.disabled = !settings[group.dataset.of];
  }
  // One panel has to stay.
  const panels = all('.panel input');
  for (const input of panels) input.disabled = input.checked && panels.filter((panel) => panel.checked).length === 1;
  renderUpdate();
}

// A new version, while there is one: { version, percent, hasFailed }.
let update;
function renderUpdate() {
  const button = byId('update');
  button.hidden = !update;
  if (!update) return;
  const { version, percent, hasFailed } = update;
  button.textContent = percent !== null ? t('update.loading', version, percent) : t(hasFailed ? 'settings.updateAgain' : 'settings.update', version);
}

function receiveUpdate(state) {
  update = state;
  renderUpdate();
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
byId('quit').addEventListener('click', () => invoke('quit'));
byId('update').addEventListener('click', () => invoke('install_update'));

(async () => {
  const [first, pc, orca, version] = await Promise.all([invoke('get_settings'), invoke('get_pc'), invoke('has_orca'), invoke('plugin:app|version')]);
  settings = first;
  there = { waiting: Boolean(pc?.waiting), orca };
  byId('version').textContent = `v${version}`;
  render();
  window.__TAURI__.event.listen('settings', ({ payload }) => receive(payload));
  window.__TAURI__.event.listen('update', ({ payload }) => receiveUpdate(payload));
  receiveUpdate(await invoke('get_update'));
  // The window appears once it knows its height.
  new ResizeObserver(() => {
    invoke('fit_height', { height: Math.ceil(byId('content').getBoundingClientRect().height * devicePixelRatio) });
  }).observe(byId('content'));
})();
