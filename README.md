<div align="center">

<img src="apps/client/src/assets/logo.svg" alt="ToolKitOSC logo" width="120" />

# ToolKitOSC

**Turn your VRChat avatar's parameters into a live control panel — and share it.**

A desktop companion app that talks to VRChat over OSC, plus a website where the people you
invite can drive your avatar, toys and shockers in real time. Use it from your desktop, your wrist in VR,
or by voice.

[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](LICENSE)
![Platforms: Windows | Linux](https://img.shields.io/badge/platforms-Windows%20%7C%20Linux-0078d6)
![Built with Tauri](https://img.shields.io/badge/built%20with-Tauri%202-24c8db)
![Nuxt 4](https://img.shields.io/badge/server-Nuxt%204-00dc82)

</div>

---

## ✨ Features

### 🎛️ Controls

- Build a board of **controls** mapped to your avatar's parameters: toggles, buttons, sliders, options, step
  options, one switch for several toggles, and presets.
- Add and edit them in a side panel on the Controls page. Pick from what your avatar has, try a value, add several
  at once, and undo if you change your mind.
- **Name an outfit parameter's values** one by one, by stepping through them or picking them in VRChat's menu.
- Arrange controls in **groups**, resize tiles and drag and drop. Tiles are large enough to use from inside VR.
- **Presets** bring back a saved look in one tap and can be shared between avatars. **Original state** puts back how
  your avatar looked when it loaded.

### 🌐 Share with viewers

- Your **share link** opens in the browser, with nothing to install. Give it a custom name, reset it, or leave an
  away message for when the app is closed.
- Viewers sign in with Discord or join as a guest. Or choose **Only people you let in** and answer each request from the
  **notification center**, or from your wrist in VR.
- **Profiles** decide which controls viewers can touch, and can limit options and ranges.
- **Viewer groups** (Friends, Mods…) can get more than everyone else in each profile.
- See who's connected and what they did on the **Viewers** and **Activity** pages, with stats per day and per stream,
  and ban anyone who misbehaves.
- Viewers see who else is on the page and the last action taken, or you can keep them private.
- Optionally post viewer actions to your **VRChat chatbox**, so the people in your instance see who's controlling you.

### 🛑 Stop everything

- One button, a global hotkey, the wrist panel or the `TKOSC/Panic` avatar parameter stops every toy, shocker, suit,
  voice effect and board output, and lets go of the leash.
- Viewers see a paused page until you resume, even if the app restarts.

### ⚡ Automations

- **When something happens, do something.** The app reacts to you, not only to viewers, and keeps running with its
  window closed.
- **Easy** writes an automation as one sentence; **Advanced** lays out every trigger, check, step and limit. Start from
  a ready-made idea, or duplicate, copy and import them.
- **Triggers:** avatar parameters (a contact, a PhysBone, several at once, quick taps), a gesture, going AFK, sitting or
  muting, changing avatar, viewers, toys, boards, shocks, the leash, avatar touch, a voice effect, or every so often.
- **Steps:** run a control, a toy or a pattern, switch profile, set an avatar parameter, send any OSC message, post to
  the chatbox or in VR, drive a board, a suit, the leash or a voice effect, or stop everything. Up to 8 per automation,
  each after its own delay.
- **Only if** checks: another parameter, the time of day, the avatar you're wearing, the active profile, how many viewers
  are on, a dice roll and more.
- **Listen** finds the parameter a contact uses: press it, then touch the contact in VRChat.

### 🔌 Add-ons

Turn on only what you use in **Settings > Add-ons**. "What do you use?" picks them on first launch and walks you
through setting each one up. An add-on that's off opens no connection.

**Toys and shockers**

- **Intiface toys:** control connected toys, play vibration patterns and record your own. Viewers can record
  patterns too, for you to try and save. Works with several Intiface servers at once, such as this PC and a phone.
- **OpenShock:** shocks and vibrations at a fixed strength, at random with slot-machine reels, or chosen by viewers
  within your limits.
- **ESP32 boards:** pair boards running the [ToolKitOSC ESP32 firmware](https://github.com/NekoTiki/ToolKitOSC-ESP32)
  and drive their outputs with automations (_when Boop turns on, pulse the fan_).

**Haptic suits**

- **bHaptics** _(beta, Windows)_: your vest, Tactal, sleeves, gloves and feet play avatar touch through bHaptics Player,
  and viewers can draw on them from the share page.
- **OWO** _(beta)_: your OWO Skin feels avatar touch through the OWO app on your PC or phone, and viewers can fire a
  muscle from the share page.

**Your avatar**

- **Avatar haptics:** your toys, bHaptics gear and OWO Skin respond when someone touches your SPS avatar, like
  OscGoesBrrr. SPS3 avatars work too. Avatar touch takes priority over viewers.
- **Avatar leash:** someone pulls the leash on your avatar and you walk toward them, like OSCLeash, with a live compass
  and a setup guide.
- **Avatar change:** find, sort into folders and wear your avatars, from the app or your wrist, and see which ones you
  wear most.

**Voice**

- **Voice effects** _(beta)_: sound muffled, underwater, on the radio or softly muted in VRChat, through a virtual audio
  cable. Your avatar, viewers and automations can each turn an effect on.
- **Voice commands** _(beta, English)_: say "toolkit, turn off glasses", or hold a hotkey or an avatar button to talk.
  - Works with toggles, options, sliders and presets, and with toys and shockers once you allow them.
  - Speech is recognized on your PC and never leaves it.
  - Anything that would undress you is refused until you allow it, and then only in the kinds of instance you choose.
- **Microphones** _(beta, Windows)_: mutes and unmutes your Elgato Wave Link 3 or Voicemeeter microphones when you
  switch between VR and desktop. Virtual Desktop, Steam Link and other SteamVR sources can each have their own settings.
  Once VRChat and SteamVR are closed, your microphones go back to how they were.

**In VR**

- **VR overlay** _(experimental, Windows)_:
  - A **wrist panel** in SteamVR with all your controls, viewers, device batteries and **Stop**. You can also grab it
    and leave it floating.
  - A **HUD** with cards you place where you want: sharing status, last action, toys, leash, location and more. With
    eye tracking, it can stay faint until you look at it.
  - **Toasts** in XSOverlay or OVR Toolkit.

**Other people and assistants**

- **Remotes** _(beta)_: paste someone's share link and use their controls from your app, your wrist or your avatar's
  radial menu (with the [ToolKitOSC Remote](https://github.com/NekoTiki/ToolKitOSC-Remote) package). **Settings > Remote access** decides who can do the same to you; it's off until you turn it on.
- **AI assistants**: let AI apps on your PC, such as Cursor and VS Code, read your avatar, use your controls and
  draft new ones over MCP. You choose what each tool may do and when it has to ask.

### 🔗 VRChat, SteamVR and VRCX

- **VRChat OSC:** automatic avatar detection, live values with **PhysBones** and **Face tracking** views, and a parameter
  change log.
- **SteamVR:** optionally launch the toolkit with your VR session.
- **VRCX:** launch the toolkit with VRChat (Windows). With your permission, the app also reads VRCX's local data for
  avatar pictures and how many friends are in your instance.

### 🤖 AI suggestions

- Generate control layouts from your avatar's parameters with your choice of AI provider
  (Gemini, Groq, OpenRouter, Mistral or Cloudflare Workers AI). The server's admins decide who has access; you can
  request it from the AI page.
- Runs keep going in the background and you get a notification when one is done.

### 🎨 Aurora theme

- A two-color theme you pick yourself, shared by the desktop app, the VR overlay and your share page.

### 🔄 Updates

- The app updates itself and shows what changed. Turn on **Beta updates** in Settings > About & updates to get
  prereleases early.

---

## 🧱 Repository layout

This is an npm workspaces monorepo:

| Path                 | What it is                                                                                |
| -------------------- | ----------------------------------------------------------------------------------------- |
| `apps/client`        | Desktop app — **Tauri 2** (Rust) + **Vue 3** + Nuxt UI. Talks OSC to VRChat.              |
| `apps/server`        | Website, share page, admin dashboard and WebSocket relay — **Nuxt 4** + SQLite (Drizzle). |
| `packages/shared-ui` | Control tiles, theme and types used by both the client and the server.                    |
| `packages/dev-cli`   | Interactive launcher that runs server + client side by side with split logs.              |

```text
 VRChat ◄──OSC──► Desktop client ◄──WebSocket──► Server ◄──WebSocket──► Viewers (browser)
                     │
                     ├── Intiface Central (toys)
                     ├── OpenShock (shockers)
                     ├── bHaptics Player (vest, sleeves)
                     ├── OWO app (OWO Skin)
                     ├── ESP32 boards (outputs)
                     ├── SteamVR (wrist panel, HUD)
                     └── AI assistants (MCP, this PC only)
```

---

## 🚀 Getting started

### Prerequisites

- [Node.js](https://nodejs.org/) 22+
- [Rust toolchain](https://rustup.rs/) and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) (client only)
- Windows or Linux to build the desktop client

### Install

```bash
git clone git@github.com:NekoTiki/ToolKitOSC.git
cd ToolKitOSC
npm install
```

### Configure the server

```bash
cp apps/server/.env.example apps/server/.env
```

At minimum, set `NUXT_SESSION_PASSWORD` and the Discord OAuth credentials
(`NUXT_OAUTH_DISCORD_CLIENT_ID` / `NUXT_OAUTH_DISCORD_CLIENT_SECRET`). AI providers are all
optional — any provider without an API key is simply reported as "not configured". See
[`apps/server/.env.example`](apps/server/.env.example) for every option.

### Run in development

```bash
npm run dev
```

This opens the dev launcher with the server (`http://localhost:3000`) and the client in split
panes — press `1` / `2` to restart either one, and `f` to show the focused one fullscreen (`f` or
`Esc` to go back). You can also run them on their own:

```bash
npm run dev -w apps/server      # Nuxt dev server
npm run dev -w apps/client      # Tauri app pointed at the local server
npm run dev:prod -w apps/client # Tauri app pointed at the deployed server
```

---

## 📦 Building

```bash
npm run build:client             # Installer for your OS (nsis on Windows, deb + AppImage on Linux) under apps/client/src-tauri/target/release/bundle
npm run build -w apps/server     # Nuxt production build in apps/server/.output
```

The server also ships as a Docker image on GitHub Container Registry:

```bash
docker pull ghcr.io/nekotiki/toolkitosc-server:latest
docker run --rm --env-file apps/server/.env -p 3000:3000 ghcr.io/nekotiki/toolkitosc-server:latest
```

To build it yourself, run `docker build -f apps/server/Dockerfile -t toolkitosc-server .` **from the repo root** so the workspace packages resolve.

See [`apps/server/docker-compose.yml`](apps/server/docker-compose.yml) for a setup with a persistent database volume.

### Releases

Releases are cut by pushing a tag:

- `client-vX.Y.Z` — creates a draft GitHub release, builds the Windows installer and the Linux `.deb` and `.AppImage` into it, then publishes it once every build succeeded. A suffixed tag (`client-vX.Y.Z-beta.1`) is published as a prerelease, which the in-app updater only offers to people with **Beta updates** on.
- `server-vX.Y.Z` — builds the multi-arch server image and pushes it to GitHub Container Registry.

The client release needs these set in the repository's Actions settings:

| Name                                 | Kind     | Purpose                                                       |
| ------------------------------------ | -------- | ------------------------------------------------------------- |
| `VITE_SERVER_WS_URL`                 | Variable | Default server the app connects to (e.g. `wss://vot.nek.ovh`) |
| `TAURI_SIGNING_PRIVATE_KEY`          | Secret   | Signs the installers for the in-app updater                   |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Secret   | Password of that key, if it has one                           |

---

## 🛠️ Development scripts

| Command             | Description                             |
| ------------------- | --------------------------------------- |
| `npm run dev`       | Launch server + client with the dev CLI |
| `npm run dev:sync`  | Fake people and toys for sync groups    |
| `npm run lint`      | ESLint across the whole repo            |
| `npm run format`    | Prettier across the whole repo          |
| `npm run typecheck` | Type-check every workspace              |

---

## 🤝 Contributing

Issues and pull requests are welcome. Before opening a PR, please run `npm run lint` and
`npm run typecheck`, and follow the [Conventional Commits](https://www.conventionalcommits.org/)
style used in the history (`feat(client): …`, `fix(server): …`).

---

## 📄 License

ToolKitOSC is free software: you can redistribute it and/or modify it under the terms of
the **GNU General Public License v3.0 or later**. See [`LICENSE`](LICENSE) for the full text.

The avatar leash is based on [OSCLeash](https://github.com/ZenithVal/OSCLeash) by ZenithVal
(MIT): avatars use its compass prefab, and the app uses its maths and defaults. The bHaptics
add-on talks to bHaptics Player the way [bHapticsLib](https://github.com/HerpDerpinstine/bHapticsLib)
by HerpDerpinstine (MIT) does. The OWO add-on speaks the OWO app's protocol the way
[owo-skin-rs](https://github.com/MrMineO5/owo-skin-rs) by MrMineO5 (MIT) does, and reads the avatar
parameters [vrc-owo-suit](https://github.com/shadorki/vrc-owo-suit) by shadorki puts on avatars.

The Microphones add-on talks to Wave Link the way
[WaveLink.Client](https://github.com/Agash/WaveLink.Client) by Agash (MIT) describes.

Voice commands use the [Vosk](https://alphacephei.com/vosk/) speech engine (Apache 2.0).

Thanks as well to [OpenShock](https://openshock.org), [Intiface](https://intiface.com) and
[OscGoesBrrr](https://osc.toys), and to every library the app is built on. Settings > About &
updates > Credits lists them all with their licenses.

This project is not affiliated with or endorsed by VRChat Inc.
