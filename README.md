# Fuel Light

A small Windows widget that shows how much of your **Claude Code** and **Codex** limits is used, side by side. Try it in the browser: [widget.askewly.com](https://widget.askewly.com)

A small transparent Tauri window that stays on top — draggable, always visible, ~17MB exe.

Shows for each AI tool:

- `5-HOUR` usage (hidden when your plan has no 5-hour limit)
- `WEEKLY` usage, plus model-specific weekly limits
- Reset timers for each limit

And below them, how busy the PC is: [CPU, RAM and GPU](#pc-strip), with what keeps them busy.

<img src="./assets/widget-screenshot.png" width="780" alt="The widget with a Claude and a Codex panel, and CPU, RAM and GPU below" />

## Why

I run Claude Code and Codex side by side every day, and the answer to "do I have headroom for one more big task?" lived in two different web tabs and a CLI command. This widget pulls both 5-hour and weekly windows into one always-visible 410/780-pixel surface, so I can glance at a corner of the monitor instead of context-switching.

## Features

- Pixel-style floating widget
- Side-by-side **Claude** + **Codex** panels
- [Settings](#settings) window: switch every panel, and every bar in it, on or off. Changes show at once
- Numbers turn yellow when 70% is used and red at 90%
- Frameless transparent window, always on top. Drag it anywhere to move it, or its left or right edge to resize it; it is always as high as its content
- Right click, or its icon at the end of the taskbar (Windows may put it behind `^`): hide or show it, refresh, settings, quit
- Starts with Windows, unless you switch that off in the settings
- Looks for a new version once a day. If there is one, a green arrow appears beside the gear, and a click on it updates the widget
- English and Korean
- Follows account switches within seconds, including accounts managed by [Orca](#orca-accounts)
- Keeps the last reading (up to 3 h) and says how old it is — a network blip or a rate limit doesn't blank the widget
- [PC strip](#pc-strip): CPU, RAM and GPU, yellow from 80% and red from 90%

## Requirements

- Windows 10/11 (WebView2 runtime — preinstalled on modern Windows)
- For development: Node.js 24+ and Rust 1.95+ (MSVC toolchain)
- **Codex panel**: a Codex CLI login
- **Claude panel**: a Claude Code login
- **Gemini panel** (off by default): a Gemini CLI login

> **macOS / Linux**: not supported. The Rust/Tauri side is mostly portable, but the Windows-only pieces (NSIS+MSI bundle, `tauri-plugin-autostart` LaunchAgent path, `%APPDATA%` config dir) need rework. PRs welcome.

## Install

Download and run [Fuel-Light-x64-setup.exe](https://github.com/lumatic2/fuel-light/releases/latest/download/Fuel-Light-x64-setup.exe) (4 MB). It installs for your user account only, so it needs no administrator rights. The [releases](https://github.com/lumatic2/fuel-light/releases) also have an MSI, which installs for all users.

Until v0.2.2 this was the AI Usage Widget. The installer replaces it and keeps your settings.

> **Windows SmartScreen**: the installer is **not code-signed**, so Windows may show *"Windows protected your PC"*. **More info** → **Run anyway** starts it. [Check the download](#from-the-command-line) if you want to know that it was built from this repository.

### From the command line

For scripts and coding agents. In PowerShell:

```powershell
$setup = "$env:TEMP\Fuel-Light-x64-setup.exe"
Invoke-WebRequest https://github.com/lumatic2/fuel-light/releases/latest/download/Fuel-Light-x64-setup.exe -OutFile $setup

# Was it built by this repository's workflow? (needs the GitHub CLI, signed in)
gh attestation verify $setup --repo lumatic2/fuel-light

# Install without a window. If the widget is running, this closes it
Start-Process $setup -ArgumentList '/S' -Wait

Start-Process "$env:LOCALAPPDATA\Fuel Light\fuel-light.exe"
```

Without the GitHub CLI, compare `(Get-FileHash $setup).Hash` with the SHA-256 that the release page shows next to the file.

| | |
|---|---|
| Check | `(Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Fuel Light').DisplayVersion` |
| Update | The same commands again. Settings and place stay |
| Uninstall | `Start-Process "$env:LOCALAPPDATA\Fuel Light\uninstall.exe" -ArgumentList '/S' -Wait`. The settings stay in `%APPDATA%\com.lumatic2.ai-usage-widget` |

On its first start the widget says what it reads and asks whether to go on, then which panels to show. That is for the person at the PC to answer; before that, nothing is read. It then reads the logins of Claude Code and Codex on this PC to ask Anthropic and OpenAI for the limits; [Security](#security) says what it does with them. From then on it starts with Windows; its settings switch that off.

## Build from source

```powershell
git clone https://github.com/lumatic2/fuel-light.git
cd fuel-light
npm install
npm --prefix tauri-poc install
npm run dev          # tauri dev — hot-reload frontend, full Rust rebuild on backend change
```

Production build:

```powershell
npm run build        # produces tauri-poc/src-tauri/target/release/{exe, bundle/msi/, bundle/nsis/}
```

The root `package.json` is a thin wrapper; the actual project lives under `tauri-poc/`.

## Settings

⚙ on the widget opens them.

<img src="./assets/settings-screenshot.png" width="400" alt="The settings window" />

They are stored at `%APPDATA%\com.lumatic2.ai-usage-widget\settings.json`. The file also has a few that the window doesn't show; quit the widget before you edit it.

| Setting | Description |
|---|---|
| `displayMode` | `used` (current %) or `left` (default: `used`) |
| `refreshIntervalMs` | Refresh interval in ms (10s–10min, clamped). Claude's limits are read [less often](#how-it-works) |
| `openOnStartup` | Start with Windows (default: `true`). It writes a Run-key entry, but not before you agree to the question of the first start |
| `checkUpdates` | Look for a new version at the start and once a day (default: `true`) |
| `alwaysOnTop` | Stay on top of other windows |
| `showClaude` / `showCodex` / `showGemini` | Show/hide each panel |
| `showPc` | Show the [PC strip](#pc-strip) (default: `true`) |
| `pcUsers` | How many of the biggest users to name below each PC bar (0–5, default: 1) |
| `hidden` | What is switched off within the panels: `claudeFiveHour`, `claudeWeekly`, `claudeModels`, `codexFiveHour`, `codexWeekly`, `pcCpu`, `pcRam`, `pcGpu`, `pcWaiting`, `account`, `reset` |
| `uiScale` | Size (0.7–1.5) |
| `language` | `en` or `ko` |
| `fetchTimeoutMs` | Request timeout (2s–60s) |
| `fetchRetries` | Retry count on transient failures (0–5) |
| `claudeSource` | `auto` (Orca's selected account, else the Claude Code login), `oauth` (always the Claude Code login) |

The settings file is sanitized on every load and update — out-of-range values are clamped or replaced.

## How It Works

**Codex panel**
- Bearer token from the account's `auth.json` → `https://chatgpt.com/backend-api/wham/usage`
- Windows are told apart by their length, so a weekly-only plan shows only `WEEKLY`
- An expired token is renewed once and written back to the same `auth.json`

**Claude panel**
- Bearer token from the account's `.credentials.json` → `https://api.anthropic.com/api/oauth/usage`. Never renewed by the widget; Claude Code does that
- The endpoint answers only a few calls an hour per account, so a reading is used for 15 minutes. **Refresh now** in the right-click menu asks again before that
- After a 429 the endpoint is left alone for 5, 15, 30, then 60 minutes, or longer if it says so. Meanwhile the panel shows the last reading and its age

**Gemini panel** (off by default)
- The Gemini CLI's login (`~/.gemini/oauth_creds.json`) → `https://cloudcode-pa.googleapis.com/v1internal`. Never renewed by the widget

### Orca accounts

If [Orca](https://github.com/stablyai/orca) is installed, the Claude and Codex panels show the account currently selected there. The widget reads the selection (read-only) from `%APPDATA%\orca` and that account's own login files; with no account selected it uses `~/.claude` and `~/.codex`. While Orca is running, the Claude numbers come from its own reading (`orca account list --json`), because Orca already asks the same endpoint. Orca's storage format is not a public API, so an Orca update may require a widget update. Set `claudeSource` to `oauth` to ignore Orca for Claude.

No tokens are stored in this repository. Credentials stay on the local machine.

### PC strip

CPU, RAM and GPU, each with the program that uses most of it. Point at a bar to see the five biggest. The widget measures them every 5 seconds while you can see it, and needs no special rights for that.

- All that comes with Windows counts as one program, `Windows`
- The GPU is as busy as its busiest engine (3D, video, copy and so on), like in the Task Manager. With several graphics cards it is the busiest one. The temperature is there if the driver tells it

A program of yours can measure instead, for example if it knows the project that a compiler works for. It keeps `%USERPROFILE%\.local\state\heavy-gate\pc.json` up to date, and the widget shows what is in there as long as it is no older than 30 seconds. It can also list the tasks that are waiting for memory.

```json
{
  "t": 1798196869.8,
  "cpu": { "pct": 98, "cores": 32, "top": [{ "who": "my-project", "what": "rustc", "cores": 10.3, "mb": 5300 }] },
  "ram": { "used_mb": 71680, "total_mb": 128659, "top": [{ "who": "my-project", "what": "rustc", "cores": 10.3, "mb": 5300 }] },
  "gpu": { "temp": 60, "pct": 79, "top": [{ "who": "my-project", "what": "blender", "pct": 58 }] },
  "waiting": [{ "who": "my-project", "what": "build", "since": 1798195800.0 }]
}
```

`t` (when it was measured) and `since` are Unix times. `top` is sorted, biggest first. `gpu` may be `null`, and `cpu.cores`, `gpu.temp`, `gpu.top` and `waiting` may be missing. Replace the file as a whole: write a new one next to it, then rename that.

## Security

- This repository does **not** contain your tokens or auth files
- The app reads the login files of Claude Code, Codex and, if you switch it on, Gemini at runtime. It sends each login only to the company it belongs to, and keeps no copy
- The only credential it writes is a renewed Codex login, back to the file it came from
- An update comes from the [releases](https://github.com/lumatic2/fuel-light/releases) of this repository, and only when you click for it. The widget installs it only if it is signed with the key of this project
- No analytics, no account of its own, no server of ours. [Privacy](PRIVACY.md) lists everything it reads, sends and keeps
- TLS uses `rustls` with the Windows native trust store (compatible with corporate CAs)
- Anyone with local machine access can read the same auth files — same trust boundary as Claude Code / Codex CLI themselves

## Development layout

```
tauri-poc/
├── package.json           # tauri scripts (cli)
├── src/                   # renderer (vanilla JS/CSS)
│   ├── index.html         # the widget, with main.js and styles.css
│   ├── settings.html      # the settings window, with settings.js and settings.css
│   ├── texts.js           # the words of both, in English and Korean
│   └── colors.css         # the colours of both
└── src-tauri/
    ├── Cargo.toml
    ├── tauri.conf.json
    ├── tauri.release.conf.json # for releases only: signs the installers, for the updates
    ├── installer.nsh       # what the installer does besides Tauri's own steps
    ├── capabilities/
    └── src/
        ├── lib.rs          # builder, commands, refresh loop, autostart sync
        ├── window.rs       # size and place of the windows, tray icon, menu
        ├── codex.rs        # ChatGPT usage fetch
        ├── claude.rs       # Claude usage fetch
        ├── claude_cache.rs # last Claude readings, pauses after a 429
        ├── orca.rs         # account selected in Orca, and its Claude reading
        ├── pc.rs           # how busy the PC is: from the file of another program, or measured
        ├── meter.rs        # measures it
        └── update.rs       # looks for new versions and installs them
```

## License

MIT. The pixel fonts in it, [Silkscreen](./tauri-poc/src/silkscreen-OFL.txt) and [Galmuri](./tauri-poc/src/galmuri-OFL.txt), are under the SIL Open Font License.
