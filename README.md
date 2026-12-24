<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="96" alt="LazyPhi logo" />

# LazyPhi

**Let your mouse and keyboard do the boring part.**

Click sequences, held buttons, key combos, loops and pixel-perfect recordings for games, apps and everyday office work. Driven by hotkeys that work from anywhere, even when LazyPhi is tucked away in the tray.

[![Latest release](https://img.shields.io/github/v/release/Phoenix15049/lazyphi?style=flat-square&color=7c5cff&label=release)](https://github.com/Phoenix15049/lazyphi/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Phoenix15049/lazyphi/total?style=flat-square&color=5b8cff)](https://github.com/Phoenix15049/lazyphi/releases)
[![Build](https://img.shields.io/github/actions/workflow/status/Phoenix15049/lazyphi/release.yml?style=flat-square&label=build)](https://github.com/Phoenix15049/lazyphi/actions/workflows/release.yml)
![Windows 10 / 11](https://img.shields.io/badge/Windows-10%20%7C%2011-2fd27f?style=flat-square&logo=windows11&logoColor=white)
![Tauri 2](https://img.shields.io/badge/Tauri-2-ffb547?style=flat-square&logo=tauri&logoColor=white)
[![MIT license](https://img.shields.io/badge/license-MIT-9aa3bd?style=flat-square)](LICENSE)

[**⬇ Download for Windows**](https://github.com/Phoenix15049/lazyphi/releases/latest) · [Quick start](#-quick-start) · [Features](#-features) · [Build from source](#-build-from-source)

<br />

<img src="docs/screenshots/hero.png" alt="LazyPhi: the tour, the macro editor and a macro playing" width="100%" />

</div>

---

## ✨ Why LazyPhi

Most auto-clickers do one thing: click, fast. LazyPhi is a small, precise automation studio in a 418 × 716 panel:

- **🎯 Pixel-exact on any display.** Every coordinate is a *physical* screen pixel, so 125 %, 150 % or mixed-DPI monitors never shift a click.
- **🎮 Made for games, too.** Keys are sent as hardware scan codes and the cursor can move by *raw relative motion*, which turns 3D game cameras the way a real mouse does. Hold W for 3 s, keep the left button down, sprint while clicking.
- **⏺ Record once, replay perfectly.** Moves, clicks, wheel and keys are captured with sub-millisecond timestamps and replayed on a 1 ms timer. Choose how much detail to keep.
- **⌨ Hotkeys that never miss.** Two independent paths (a low-level keyboard hook *and* a system hotkey) catch F6 / F7 / F9 (or any keys you choose) whether LazyPhi is focused, minimized, hidden in the tray, or behind a full-screen game. The game itself never sees them.
- **⬆ Updates itself.** LazyPhi checks GitHub at start and updates with one click.
- **🪶 Light.** A ~4 MB native Rust core with a tiny web UI. While a macro runs, the window gets out of the way and a click-through status pill shows progress instead.

## 📸 Screenshots

<table>
  <tr>
    <td align="center"><img src="docs/screenshots/main.png" width="260" alt="Macro editor" /><br /><sub><b>Macro editor</b> with loops and drag-to-reorder</sub></td>
    <td align="center"><img src="docs/screenshots/playing.png" width="260" alt="Playing" /><br /><sub><b>Playing</b>: live step and loop progress</sub></td>
    <td align="center"><img src="docs/screenshots/add.png" width="260" alt="Step library" /><br /><sub><b>Step library</b> with instant search</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/screenshots/editor.png" width="260" alt="Step editor" /><br /><sub><b>Step editor</b>: pick positions right on screen</sub></td>
    <td align="center"><img src="docs/screenshots/recording.png" width="260" alt="Recording" /><br /><sub><b>Recording</b>: every event counted live</sub></td>
    <td align="center"><img src="docs/screenshots/settings.png" width="260" alt="Settings" /><br /><sub><b>Settings</b>: hotkeys, tray and recording</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/screenshots/tour1.png" width="260" alt="Tour: build" /><br /><sub>First-start tour · build</sub></td>
    <td align="center"><img src="docs/screenshots/tour2.png" width="260" alt="Tour: record" /><br /><sub>First-start tour · record</sub></td>
    <td align="center"><img src="docs/screenshots/tour3.png" width="260" alt="Tour: hotkeys" /><br /><sub>First-start tour · hotkeys</sub></td>
  </tr>
</table>

## 🚀 Quick start

1. **Download** `LazyPhi.exe` from the [latest release](https://github.com/Phoenix15049/lazyphi/releases/latest) and run it. No installation needed (an installer is attached too if you prefer one).
2. **Build a macro.** Click **Pick points** and click a few spots on screen (<kbd>Enter</kbd> to finish), or use **Add step** for keys, text, waits and loops. Prefer to show it? Press <kbd>F9</kbd>, do the task, press <kbd>F9</kbd> again.
3. **Press <kbd>F6</kbd>.** LazyPhi steps aside and plays. Press <kbd>F6</kbd> again to stop at any moment.

> [!TIP]
> Shove the mouse into the **top-left corner** of the screen to stop playback instantly (fail-safe), even if you forgot the hotkey.

### Hotkeys

| Key | Action | Works when |
| :-: | --- | --- |
| <kbd>F6</kbd> | Play / stop | always (focused, minimized, in the tray, over games) |
| <kbd>F7</kbd> | Pause / resume (releases held keys and buttons) | always |
| <kbd>F9</kbd> | Start / stop recording | always |
| <kbd>Space</kbd> | Play | editor focused |
| <kbd>Ctrl</kbd> <kbd>Z</kbd> / <kbd>Y</kbd> · <kbd>C</kbd> / <kbd>V</kbd> · <kbd>D</kbd> · <kbd>T</kbd> | Undo / redo · copy / paste · duplicate · test step | editor focused |

All three global hotkeys can be changed in **Settings** to any key or combination, and **Test your keys** shows exactly what LazyPhi receives.

## 🧩 Features

### Steps

| Mouse | Keyboard | Flow |
| --- | --- | --- |
| Click (any button, multi-click, random offset) | Press key or shortcut (<kbd>Ctrl</kbd>+<kbd>S</kbd>…) | Wait (with random extra time) |
| Hold mouse for a duration | Hold key for a duration (e.g. W to walk) | Repeat block, nestable |
| Button down / up | Key down / up | Wait for a pixel colour (with tolerance and timeout) |
| Move (instant, smooth glide, human-like curve) | Type text (any language or layout) | Comment / section label |
| Move relative (raw motion for 3D games) | | Recording (replay anything you recorded) |
| Drag from A to B · Scroll | | |

Every step can be enabled or disabled, tested on its own (<kbd>Ctrl</kbd>+<kbd>T</kbd>), duplicated and reordered by drag & drop. The whole macro can run *N* times, loop forever with a gap, or run for a set time, at any speed from 0.05× to 50×.

### Recording

| Precision | What is kept | Best for |
| --- | --- | --- |
| **High** | every movement the mouse reports (up to 1000/s) | the most exact replays |
| **Balanced** *(default)* | up to 250 samples/s | everything; looks identical, a fraction of the size |
| **Smooth** | only the shape of the path; playback glides between points | long recordings |

Mouse and keyboard are recorded together. Recordings replay as **Positions** (desktop and apps), **Raw** (relative motion for game cameras) or **Clicks only**; **Auto** picks Raw when the mouse was steering a 3D camera. You can open a recording to trim it, delete events, cap long pauses or turn it into ordinary editable steps.

### Little things that matter

- **Native point picker**: a frozen, magnified screenshot with a crosshair, pixel colour and arrow-key nudging, so you hit the exact pixel.
- **Eyedropper**: grab any colour on screen straight to the clipboard from the status bar.
- **Tray mode**: minimize or close to the tray; everything keeps working from there.
- **Status pill**: a click-through indicator at the top of the screen shows the step, the run and the hotkeys while the window is hidden.
- **Safe by design**: pausing or stopping releases every key and button LazyPhi was holding; nothing is left stuck down.
- **Portable files**: macros are plain JSON (`.lzm`), easy to share and diff.

## 🎮 Tips for games

- **Start from inside the game** with the hotkey. If you prefer the Play button, set a *Delay after clicking Play* in Settings.
- **Hotkey already used by the game?** Choose another one in **Settings**.
- **Camera not turning?** Use *Move relative*, or replay recordings in **Raw** mode. Many games ignore absolute cursor jumps.
- **Presses not registering?** Keep *Game-friendly input* on: presses last at least 60 ms, because games read input only once per frame. Turn it off for maximum click speed.
- **Game runs as administrator?** Then use *Restart as admin* in Settings (LazyPhi tells you when this is the reason). Windows blocks input from normal apps into elevated ones.
- **Anti-cheat**: some online games forbid automation tools. Respect the rules of the games you play.

## 🛠 Build from source

**Requirements:** Windows 10/11, [Node.js](https://nodejs.org) 20+, [Rust](https://rustup.rs) (stable, MSVC), and the WebView2 runtime (already part of Windows 11 and up-to-date Windows 10).

```powershell
git clone https://github.com/Phoenix15049/lazyphi.git
cd lazyphi
npm install

npx tauri dev                 # run with hot reload
npx tauri build --no-bundle   # portable exe → src-tauri/target/release/lazyphi.exe
npx tauri build               # + installer   → src-tauri/target/release/bundle/nsis/
```

UI-only work without the native side: `npx vite`, then open `http://localhost:1420/?mock=main` (other scenes: `playing`, `editor`, `settings`, `add`, `recording`, `tour`). This is how the screenshots above are made.

<details>
<summary><b>Project layout</b></summary>

```
src/                      Vue 3 + Tailwind 4 UI
  components/             panels, sheets, editor, tour
  lib/                    store (state, undo/redo, files), step specs, IPC
  dev/mock.ts             fake backend for browser-only UI work
src-tauri/src/
  engine.rs               macro runner (1 ms timer, pause/stop, fail-safe)
  input.rs                SendInput: scan codes, raw motion, unicode text
  hooks.rs                keyboard/mouse hooks, raw input, global hotkeys
  recorder.rs             recording, precision modes, path simplification
  updater.rs              self-update from GitHub Releases
  picker.rs               native full-screen point / region picker
  lib.rs                  app glue: commands, tray, windows, status pill
.github/workflows/        CI: builds every push, publishes tagged releases
```

</details>

## 🧭 Releasing

Push a version tag and GitHub Actions builds and publishes everything:

```powershell
git tag v2.1.0
git push origin v2.1.0
```

The release gets the portable `LazyPhi.exe` and the `…-setup.exe` installer and `latest.json`, which the in-app updater reads (version, size and SHA-256 of the exe).

## 📄 License

[MIT](LICENSE): free to use, modify and share, including commercially. Keep the copyright notice.

---

<div align="center">
<sub>Made by <a href="https://github.com/Phoenix15049">Phoenix15049</a> · <a href="https://inosila.com">inosila.com</a></sub>
</div>
