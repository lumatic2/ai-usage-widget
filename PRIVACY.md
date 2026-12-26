# Privacy

Fuel Light runs on your PC. It has no server, no account of its own and no analytics. Nothing about you or your usage reaches us.

## What it reads

At every refresh, once you have chosen to go on at the first start:

- the login of the Codex CLI (`%USERPROFILE%\.codex\auth.json`), which also holds the e-mail address and the plan of the account
- the login of Claude Code (`%USERPROFILE%\.claude\.credentials.json`), and the e-mail address, the plan and the ids of the account (`%USERPROFILE%\.claude.json`)
- if [Orca](https://github.com/stablyai/orca) is installed: which accounts are selected in it, their logins, and the Claude usage that Orca has read
- if you switch Gemini on: the login of the Gemini CLI (`%USERPROFILE%\.gemini\oauth_creds.json`)

Every 5 seconds while you can see it, for the [PC strip](README.md#pc-strip): how busy the PC is, and the names of the running programs with what each of them uses of the processor, the memory and the graphics card. It only shows them. It doesn't store them or send them anywhere. If you switch the strip off, it doesn't read them.

## What it sends

It sends each login, with the id of its account, only to the company that the login belongs to. This goes over HTTPS and asks for the limits of that account:

- Claude: Anthropic (`api.anthropic.com`)
- Codex: OpenAI (`chatgpt.com`, and `auth.openai.com` to renew an expired login)
- Gemini: Google (`cloudcode-pa.googleapis.com`)

When it starts, and once a day from then on, it asks GitHub (`github.com`) for the newest version of the widget. If you click to get that version, it comes from there, too. This sends no login and nothing about you or your usage. Like every website, GitHub sees your IP address. You can switch the question off in the settings.

It sends nothing else, and nothing to anybody else.

## What it keeps

Only on your PC:

- your settings, and where on which monitor the widget is: `%APPDATA%\com.lumatic2.ai-usage-widget\settings.json`
- the last percentages of each Claude account, with the account's id (or its e-mail address, if it has no id): `claude-usage.json` in the same folder. After three hours a reading is no longer used, and the next one deletes it
- a renewed Codex login, in the file that it came from. There is no other copy of a login
- the working files of the browser engine that draws the widget: `%LOCALAPPDATA%\com.lumatic2.ai-usage-widget`
- the installer of an update, in Windows' folder for temporary files (`%TEMP%`)

The uninstaller offers to delete both folders of the widget. After an uninstall without a window, delete them yourself.

## Questions and changes

Ask in the [issues](https://github.com/lumatic2/fuel-light/issues). When the widget changes in one of these points, this page changes with it, and you can read [every earlier version](https://github.com/lumatic2/fuel-light/commits/main/PRIVACY.md).
