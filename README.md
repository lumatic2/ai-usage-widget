# AI Usage Widget

Minimal Windows desktop widget for monitoring **Claude** and **Codex** usage side by side.

A small transparent Tauri window that stays on top — draggable, always visible, ~16MB exe.

Shows for each AI tool:

- `5-HOUR` usage (hidden when your plan has no 5-hour limit)
- `WEEKLY` usage, plus model-specific weekly limits
- Reset timers for each limit

![AI Usage Widget Preview](./assets/widget-screenshot.png)

## Why

I run Claude Code and Codex side by side every day, and the answer to "do I have headroom for one more big task?" lived in two different web tabs and a CLI command. This widget pulls both 5-hour and weekly windows into one always-visible 410/780-pixel surface, so I can glance at a corner of the monitor instead of context-switching.

## Features

- Pixel-style floating widget
- Side-by-side **Claude** + **Codex** panels
- Toggle each panel on/off from settings
- Frameless transparent window, drag-to-move
- Always-on-top, auto-resizes when toggling panels (single 410 / both 780)
- Threshold-crossing native Windows toasts (30 / 60 / 80 / 90% by default)
- Optional auto-launch at Windows login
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

Runtime settings are stored at:

`%APPDATA%\com.lumatic2.ai-usage-widget\settings.json`

| Setting | Description |
|---|---|
| `displayMode` | `used` (current %) or `left` (default: `used`) |
| `refreshIntervalMs` | Refresh interval in ms (10s–10min, clamped). Claude's limits are read [less often](#how-it-works) |
| `enableUsageAlerts` | `true` / `false` |
| `usageAlertThresholds` | Array of percentages, e.g. `[30,60,80,90]` (1–100, deduped) |
| `openOnStartup` | Open widget at Windows login (writes a Run-key entry) |
| `showClaude` / `showCodex` | Show/hide each panel |
| `showPc` | Show the [PC strip](#pc-strip) if there is something to show (default: `true`) |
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
- The endpoint answers only a few calls an hour per account, so a reading is used for 15 minutes. **Refresh** in the settings panel asks again before that
- After a 429 the endpoint is left alone for 5, 15, 30, then 60 minutes, or longer if it says so. Meanwhile the panel shows the last reading and its age

### Orca accounts

If [Orca](https://github.com/stablyai/orca) is installed, both panels show the account currently selected there. The widget reads the selection (read-only) from `%APPDATA%\orca` and that account's own login files; with no account selected it uses `~/.claude` and `~/.codex`. While Orca is running, the Claude numbers come from its own reading (`orca account list --json`), because Orca already asks the same endpoint. Orca's storage format is not a public API, so an Orca update may require a widget update. Set `claudeSource` to `oauth` to ignore Orca for Claude.

No tokens are stored in this repository. Credentials stay on the local machine.

### PC strip

The widget doesn't measure the PC itself. If a program of yours keeps `%USERPROFILE%\.local\state\heavy-gate\pc.json` up to date, a strip below the panels shows CPU, RAM, GPU and the three biggest users of the CPU. While tasks are waiting for memory, it lists those too, and shows the three biggest users of memory instead. Without the file there is no strip.

```json
{
  "t": 1798196869.8,
  "cpu": { "pct": 98, "top": [{ "who": "my-project", "what": "rustc", "cores": 10.3, "mb": 5300 }] },
  "ram": { "used_mb": 71680, "total_mb": 128659, "top": [{ "who": "my-project", "what": "rustc", "cores": 10.3, "mb": 5300 }] },
  "gpu": { "temp": 60, "pct": 79 },
  "waiting": [{ "who": "my-project", "what": "build", "since": 1798195800.0 }]
}
```

`t` (when it was measured) and `since` are Unix times; a file older than 30 seconds is not shown. `top` is sorted, biggest first. `gpu` may be `null`. Replace the file as a whole: write a new one next to it, then rename that.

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
│   ├── index.html
│   ├── styles.css
│   └── main.js
└── src-tauri/
    ├── Cargo.toml
    ├── tauri.conf.json
    ├── capabilities/
    └── src/
        ├── lib.rs          # builder, commands, refresh loop, alerts, autostart sync
        ├── codex.rs        # ChatGPT usage fetch
        ├── claude.rs       # Claude usage fetch (bearer + cookie)
        ├── claude_cache.rs # last Claude readings, pauses after a 429
        ├── orca.rs         # account selected in Orca, and its Claude reading
        └── pc.rs           # the PC's load, measured by another program
```

## License

MIT
