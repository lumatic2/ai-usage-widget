# AI Usage Widget

Minimal Windows desktop widget for monitoring **Claude** and **Codex** usage side by side.

A small transparent Tauri window that stays on top — draggable, always visible, ~16MB exe.

Shows for each AI tool:

- `5-HOUR` usage (hidden when your plan has no 5-hour limit)
- `WEEKLY` usage, plus model-specific weekly limits
- Reset timers for each limit

<img src="./assets/widget-screenshot.png" width="780" alt="The widget with a Claude and a Codex panel" />

## Why

I run Claude Code and Codex side by side every day, and the answer to "do I have headroom for one more big task?" lived in two different web tabs and a CLI command. This widget pulls both 5-hour and weekly windows into one always-visible 410/780-pixel surface, so I can glance at a corner of the monitor instead of context-switching.

## Features

- Pixel-style floating widget
- Side-by-side **Claude** + **Codex** panels
- [Settings](#settings) window: switch every panel, and every bar in it, on or off. Changes show at once
- Numbers turn yellow from 70% and red from 90%
- Frameless transparent window, always on top. Drag it anywhere to move it, or its left or right edge to resize it; it is always as high as its content
- Right click, or its icon at the end of the taskbar (Windows may put it behind `^`): hide or show it, refresh, settings, quit
- Threshold-crossing native Windows toasts (30 / 60 / 80 / 90% by default)
- Optional auto-launch at Windows login
- English and Korean
- Follows account switches within seconds, including accounts managed by [Orca](#orca-accounts)
- Keeps the last reading of each account (up to 3 h) and says how old it is — a network blip or a rate limit doesn't blank the widget
- Optional [PC strip](#pc-strip): CPU, RAM, GPU, and what keeps them busy

## Requirements

- Windows 10/11 (WebView2 runtime — preinstalled on modern Windows)
- For development: Node.js 24+ and Rust 1.95+ (MSVC toolchain)
- **Codex panel**: a Codex CLI login
- **Claude panel**: a Claude Code login, or a claude.ai session (sign in via the widget)

> **macOS / Linux**: not supported. The Rust/Tauri side is mostly portable, but the Windows-only pieces (NSIS+MSI bundle, `tauri-plugin-autostart` LaunchAgent path, `%APPDATA%` config dir, native toast surface) need rework. PRs welcome.

## Quick Start (prebuilt)

Grab the latest installer from [Releases](https://github.com/lumatic2/ai-usage-widget/releases):

| File | Use when |
|---|---|
| `AI Usage Widget_*_x64-setup.exe` (NSIS, ~4MB) | Standard install |
| `AI Usage Widget_*_x64_en-US.msi` (~6MB) | Group-policy / silent install |

> **Windows SmartScreen note**: The build is **not code-signed**, so the first launch may show *"Windows protected your PC"*. Click **More info** → **Run anyway**. To verify yourself, build from source.

## Build from source

```powershell
git clone https://github.com/lumatic2/ai-usage-widget.git
cd ai-usage-widget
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
| `enableUsageAlerts` | `true` / `false` |
| `usageAlertThresholds` | Array of percentages, e.g. `[30,60,80,90]` (1–100, deduped) |
| `openOnStartup` | Open widget at Windows login (writes a Run-key entry) |
| `alwaysOnTop` | Stay on top of other windows |
| `showClaude` / `showCodex` / `showGemini` | Show/hide each panel |
| `showPc` | Show the [PC strip](#pc-strip) if there is something to show (default: `true`) |
| `pcUsers` | How many of the biggest users to name below each PC bar (0–5, default: 1) |
| `hidden` | What is switched off within the panels: `claudeFiveHour`, `claudeWeekly`, `claudeModels`, `codexFiveHour`, `codexWeekly`, `pcCpu`, `pcRam`, `pcGpu`, `pcWaiting`, `account`, `reset` |
| `uiScale` | Size (0.7–1.5) |
| `language` | `en` or `ko` |
| `fetchTimeoutMs` | Request timeout (2s–60s) |
| `fetchRetries` | Retry count on transient failures (0–5) |
| `claudeSource` | `auto` (Orca's selected account, else the Claude Code login), `oauth` (always the Claude Code login), `cookie` (claude.ai login) |
| `cachedOrgUuid` / `claudeSessionKey` | Auto-managed by the widget; do not hand-edit |

The settings file is sanitized on every load and update — out-of-range values are clamped or replaced.

## How It Works

**Codex panel**
- Bearer token from the account's `auth.json` → `https://chatgpt.com/backend-api/wham/usage`
- Windows are told apart by their length, so a weekly-only plan shows only `WEEKLY`
- An expired token is renewed once and written back to the same `auth.json`

**Claude panel**
- Bearer token from the account's `.credentials.json` → `https://api.anthropic.com/api/oauth/usage`. Never renewed by the widget; Claude Code does that
- The claude.ai login stands in only when it is the same account, or when there is no Claude Code login
- The endpoint answers only a few calls an hour per account, so a reading is used for 15 minutes. **Refresh now** in the right-click menu asks again before that
- After a 429 the endpoint is left alone for 5, 15, 30, then 60 minutes, or longer if it says so. Meanwhile the panel shows the last reading and its age

**Gemini panel** (off by default)
- The Gemini CLI's login (`~/.gemini/oauth_creds.json`) → `https://cloudcode-pa.googleapis.com/v1internal`. Never renewed by the widget

### Orca accounts

If [Orca](https://github.com/stablyai/orca) is installed, the Claude and Codex panels show the account currently selected there. The widget reads the selection (read-only) from `%APPDATA%\orca` and that account's own login files; with no account selected it uses `~/.claude` and `~/.codex`. While Orca is running, the Claude numbers come from its own reading (`orca account list --json`), because Orca already asks the same endpoint. Orca's storage format is not a public API, so an Orca update may require a widget update. Set `claudeSource` to `oauth` to ignore Orca for Claude.

No tokens are stored in this repository. Credentials stay on the local machine.

### PC strip

<img src="./assets/pc-strip.png" width="780" alt="CPU, RAM and GPU with their biggest users" />

The widget doesn't measure the PC itself. If a program of yours keeps `%USERPROFILE%\.local\state\heavy-gate\pc.json` up to date, a strip below the panels shows CPU, RAM and GPU, yellow from 70% and red from 90%, with the biggest users of each below. It also says when tasks are waiting for memory. Point at a bar to see all of its users. Without the file there is no strip.

```json
{
  "t": 1798196869.8,
  "cpu": { "pct": 98, "cores": 32, "top": [{ "who": "my-project", "what": "rustc", "cores": 10.3, "mb": 5300 }] },
  "ram": { "used_mb": 71680, "total_mb": 128659, "top": [{ "who": "my-project", "what": "rustc", "cores": 10.3, "mb": 5300 }] },
  "gpu": { "temp": 60, "pct": 79, "top": [{ "who": "my-project", "what": "blender", "pct": 58 }] },
  "waiting": [{ "who": "my-project", "what": "build", "since": 1798195800.0 }]
}
```

`t` (when it was measured) and `since` are Unix times; a file older than 30 seconds is not shown. `top` is sorted, biggest first. `gpu` may be `null`, and `cpu.cores` and `gpu.top` may be missing. Replace the file as a whole: write a new one next to it, then rename that.

## Security

- This repository does **not** contain your tokens or auth files
- The app reads local auth files at runtime only
- The claude.ai `sessionKey` is stored in settings, encrypted with Windows DPAPI. The only other credential the widget writes is a renewed Codex login, back to the file it came from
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
    ├── capabilities/
    └── src/
        ├── lib.rs          # builder, commands, refresh loop, alerts, autostart sync
        ├── window.rs       # size and place of the windows, tray icon, menu
        ├── codex.rs        # ChatGPT usage fetch
        ├── claude.rs       # Claude usage fetch (bearer + cookie)
        ├── claude_cache.rs # last Claude readings, pauses after a 429
        ├── orca.rs         # account selected in Orca, and its Claude reading
        └── pc.rs           # the PC's load, measured by another program
```

## License

MIT
