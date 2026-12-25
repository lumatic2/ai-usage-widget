// Puts the site together in dist/: the page in both languages, the widget's own pages
// for the desktop on it, and the install steps from the README.
//   node build.mjs && npx wrangler deploy
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { texts } from './texts.mjs';

const here = (path) => new URL(path, import.meta.url);
const read = (path) => readFileSync(here(path), 'utf8').replaceAll('\r\n', '\n');
const save = (path, text) => writeFileSync(here(`dist/${path}`), text);
const site = 'https://widget.askewly.com/';
const github = 'https://github.com/lumatic2/fuel-light';
const { productName: name, version } = JSON.parse(read('../tauri-poc/src-tauri/tauri.conf.json'));
const setup = `${github}/releases/latest/download/${name.replaceAll(' ', '-')}-x64-setup.exe`;

rmSync(here('dist/'), { recursive: true, force: true });
cpSync(here('public/'), here('dist/'), { recursive: true });
mkdirSync(here('dist/ko/'));

const plain = (html) => html.replace(/<[^>]*>/g, '');
const attribute = (text) => text.replaceAll('&', '&amp;').replaceAll('"', '&quot;');
for (const [language, words] of Object.entries(JSON.parse(JSON.stringify(texts).replaceAll('{name}', name)))) {
  const isEnglish = language === 'en';
  const address = isEnglish ? site : `${site}ko/`;
  const values = {
    ...Object.fromEntries(Object.entries(words).filter(([, word]) => typeof word === 'string').map(([key, word]) => [key, attribute(word)])),
    name,
    setup,
    language,
    address,
    root: isEnglish ? './' : '../',
    otherPage: isEnglish ? './ko/' : '../',
    otherLanguage: isEnglish ? 'ko' : 'en',
    otherName: isEnglish ? '한국어' : 'English',
    facts: words.facts.map(([title, text]) => `<section class="fact"><div class="dialog"><h2>${title}</h2><p>${text}</p></div></section>`).join('\n        '),
    notes: words.notes.map(([title, text]) => `\n          <div><dt>${title}</dt><dd>${text}</dd></div>`).join(''),
    data: JSON.stringify({
      '@context': 'https://schema.org',
      '@type': 'SoftwareApplication',
      name,
      description: plain(words.description),
      url: address,
      image: `${site}og.jpg`,
      operatingSystem: 'Windows 10, Windows 11',
      applicationCategory: 'DeveloperApplication',
      downloadUrl: setup,
      license: `${github}/blob/main/LICENSE`,
      sameAs: github,
      offers: { '@type': 'Offer', price: 0, priceCurrency: 'USD' },
      author: { '@type': 'Organization', name: 'Askewly', url: 'https://askewly.com/' }
    })
  };
  const page = read('page.html').replace(/\{\{(\w+)\}\}/g, (_, key) => values[key] ?? fail(`no words for ${key}`));
  save(isEnglish ? 'index.html' : 'ko/index.html', page);
}

// The widget's pages as they are, with a stand-in for the app (see desktop.js).
cpSync(here('../tauri-poc/src/'), here('dist/widget/'), { recursive: true });
for (const name of ['index.html', 'settings.html']) {
  const page = read(`../tauri-poc/src/${name}`);
  const standIn = `<meta name="robots" content="noindex" />\n    <script>window.__TAURI__ = parent.desktop.connect(window, '${version}');</script>`;
  save(`widget/${name}`, page.replace('<head>', `<head>\n    ${standIn}`));
}

const readme = read('../README.md');
const [start, end] = ['### From the command line\n', '\n## Build from source'].map((title) => readme.indexOf(title));
if (start < 0 || end < start) fail('no install steps in the README');
save('install.md', `# Install ${name}

A small widget for the Windows desktop that shows how much of the Claude Code and Codex
limits is used, and when they reset. Free, MIT license, for Windows 10 and 11 (x64).
Source: ${github}

${readme.slice(readme.indexOf('\n', start), end).trim().replaceAll('](#', `](${github}#`)}
`);

save('llms.txt', `# ${name}

> A small widget for the Windows desktop that shows how much of the Claude Code and Codex limits is used (5-hour, weekly, per model), and when they reset. Free, MIT license, made by Askewly.

- [Install](${site}install.md): commands to install, check, update and remove it without a window
- [README](${github.replace('github.com', 'raw.githubusercontent.com')}/main/README.md): features, settings, what it reads and sends
- [Releases](${github}/releases): all versions
`);

function fail(why) {
  throw new Error(why);
}
