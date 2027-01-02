<div align="center">

<img src="app-icon.png" alt="OurSnip icon" width="96" height="96">

# OurSnip

**Screenshots, GIFs, video, scrolling capture and text from the screen for Windows, in one small app.**
Press a key, select an area, and capture it the way you need.

[![Download for Windows](https://img.shields.io/badge/Download-Windows%2010%20%2F%2011-22b5ec?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/Rakibul-Hashan/oursnip/releases/latest)
[![Website](https://img.shields.io/badge/Website-oursnip.vercel.app-0369a1?style=for-the-badge)](https://oursnip.vercel.app)

[![Latest release](https://img.shields.io/github/v/release/Rakibul-Hashan/oursnip?label=latest&color=5b55f0)](https://github.com/Rakibul-Hashan/oursnip/releases/latest)
[![Build](https://github.com/Rakibul-Hashan/oursnip/actions/workflows/build-windows.yml/badge.svg)](https://github.com/Rakibul-Hashan/oursnip/actions/workflows/build-windows.yml)
[![Downloads](https://img.shields.io/github/downloads/Rakibul-Hashan/oursnip/total?color=ff3d7f)](https://github.com/Rakibul-Hashan/oursnip/releases)
[![License: GPL v3](https://img.shields.io/badge/license-GPL--3.0-blue)](LICENSE)

</div>

<p align="center">
  <img src="docs/screenshots/editor.png" alt="OurSnip capture editor: a selected area with an arrow, a rectangle, a text note and a pixelated number, plus the tool and action toolbars" width="900">
</p>

## Contents

- [Features](#features)
- [Install](#install)
- [Video tutorial](#video-tutorial)
- [Keyboard shortcuts](#keyboard-shortcuts)
- [Scrolling capture and GIF recording](#scrolling-capture-and-gif-recording)
- [Text from the screen](#text-from-the-screen)
- [Logo and text](#logo-and-text)
- [Settings](#settings)
- [Windows versions and accessibility](#windows-versions-and-accessibility)
- [Automatic updates](#automatic-updates)
- [Troubleshooting](#troubleshooting)
- [Building from source](#building-from-source)
- [Releasing a new version](#releasing-a-new-version)
- [Project structure](#project-structure)
- [Changelog](#changelog)
- [Known limitations](#known-limitations)
- [Contributing](#contributing)
- [License](#license)

## Features

- **Instant area capture.** Press <kbd>PrtSc</kbd> and the screen freezes. Drag to select, then resize or move the selection with the handles or arrow keys.
- **Annotation tools.** Pen, line, arrow, rectangle, ellipse, highlighter, text, and pixelate for hiding private details. Includes undo/redo, a colour picker, and line width on the mouse wheel.
- **One-key actions.** Copy, save (PNG or JPG), print, upload to ImgBB with the link copied, or search for similar images with Google Lens.
- **Full-screen save.** <kbd>Shift</kbd>+<kbd>PrtSc</kbd> saves the whole screen straight to your folder, with no editor.
- **Scrolling capture.** OurSnip scrolls any window that responds to the mouse wheel (File Explorer, browsers, editors, chat apps) and stitches one tall image.
- **Copy text from the screen.** Press <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>T</kbd> and drag over a picture, video or PDF. Reads English, Bangla, Hindi, Urdu, Spanish, Arabic, and math and science signs, offline. See [Text from the screen](#text-from-the-screen).
- **GIF recording.** Record any area to GIF. Pause, resume, stop, or cancel from a small bar.
- **Video recording (MP4).** Record an area, a whole screen, or one window, with system sound and microphone. Choose the resolution (480p up to 4K), frame rate and quality, including **Original**, which keeps every pixel of the screen; H.264 or HEVC through Windows' built-in encoders, so nothing heavy is bundled. A recorded window keeps recording while other windows cover it.
- **Set up before you start.** A bar with the area, screen or window, sound, microphone, pointer, quality and timer appears before every recording.
- **Hide things while recording.** Cover an account number or a name in the video or GIF while you still see it. See [Tools during a recording](#tools-during-a-recording).
- **Draw while recording.** Pen, marker, arrow, box and text on the screen.
- **Several at once.** Up to four screens and windows in one video.
- **Logo and text.** Your logo or a line of text in a corner of every screenshot, GIF and video.
- **Mouse and keys on screen.** Highlight the pointer and every click, show the keys you press, zoom in and follow the mouse, and add a click sound. Made for tutorials.
- **Recent.** Everything you captured in one window: open, copy, show in folder, delete.
- **Simple or Advanced.** The app starts with the options most people need. One switch shows the rest.
- **Timers.** Countdown before a recording, delayed screenshots, and automatic stop.
- **Automatic updates.** New versions arrive from GitHub Releases, are signature-checked, and install from inside the app.
- **Small and light.** Built with Tauri and Rust, with no bundled browser engine. The installer is about 1.5 MB.
- **Modular.** Hide features you don't use in Settings, or leave them out of the build entirely.

## Install

1. Download the latest installer, **`OurSnip-Setup-x64.exe`**, from [Releases](https://github.com/Rakibul-Hashan/oursnip/releases/latest) or from [oursnip.vercel.app](https://oursnip.vercel.app).
2. Run it. If Windows SmartScreen shows *"Windows protected your PC"*, click **More info → Run anyway**. This appears because the installer is not code-signed yet. It does not mean the file is harmful. The installer then opens in front of your other windows.
3. OurSnip starts in the system tray, next to the clock (left-click it for all capture modes). Press <kbd>PrtSc</kbd> to take your first screenshot.

**Requirements:** Windows 10 or 11 (64-bit). WebView2 is used, and it is already included in Windows 10 and 11.

> [!NOTE]
> On Windows 11, <kbd>PrtSc</kbd> opens the Snipping Tool by default. See [Troubleshooting](#print-screen-opens-the-snipping-tool) to hand the key to OurSnip, or set a different hotkey in Settings.

## Video tutorial

A full walkthrough of OurSnip in 15 minutes. Click the picture to watch it on YouTube.

<p align="center">
  <a href="https://www.youtube.com/watch?v=PkVEaKrVlP0"><img src="https://i.ytimg.com/vi/PkVEaKrVlP0/hqdefault.jpg" alt="Watch the OurSnip full tutorial on YouTube" width="480"></a>
</p>

## Keyboard shortcuts

| Shortcut | Action |
|---|---|
| <kbd>PrtSc</kbd> | Capture an area (can be changed in Settings) |
| <kbd>Shift</kbd>+<kbd>PrtSc</kbd> | Save the full screen to your folder instantly |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>T</kbd> | Copy text from the screen |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd> | Scrolling capture |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>V</kbd> / <kbd>W</kbd> / <kbd>G</kbd> | Record a video of an area / of a screen or window / a GIF |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>O</kbd> / <kbd>F</kbd> | Quick-access panel / screenshots folder |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>P</kbd> / <kbd>X</kbd> | While recording: pause or resume / stop and save |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>H</kbd> / <kbd>D</kbd> | While recording: show or hide the toolbar / discard |

All of the above can be changed or switched off in Settings → Hotkeys. The keys below work inside the editor:

| Shortcut | Action |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>C</kbd> or <kbd>Enter</kbd> | Copy to clipboard and close |
| <kbd>Ctrl</kbd>+<kbd>S</kbd> | Save to a file |
| <kbd>Ctrl</kbd>+<kbd>D</kbd> | Upload and copy the link (needs an ImgBB key) |
| <kbd>Ctrl</kbd>+<kbd>F</kbd> | Search similar images |
| <kbd>Ctrl</kbd>+<kbd>P</kbd> | Print |
| <kbd>S</kbd> <kbd>O</kbd> <kbd>G</kbd> <kbd>V</kbd> | Scrolling capture, copy text, GIF, video of the selected area |
| <kbd>C</kbd> | Colours |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Y</kbd> | Undo / redo |
| <kbd>Ctrl</kbd>+<kbd>A</kbd> | Select the whole screen |
| <kbd>P</kbd> <kbd>L</kbd> <kbd>A</kbd> <kbd>R</kbd> <kbd>E</kbd> <kbd>M</kbd> <kbd>T</kbd> <kbd>B</kbd> | Pen, Line, Arrow, Rectangle, Ellipse, Marker, Text, Pixelate |
| Mouse wheel | Change line width or text size |
| <kbd>Shift</kbd> + drag | Snap lines to 45°, draw perfect squares and circles |
| Arrow keys | Move the selection by 1 px (10 px with <kbd>Shift</kbd>) |
| Double-click a text | Change it (with the Text tool, one click). Drag it to move it |
| Right-click | Drop the tool, then the selection, then close |
| <kbd>Esc</kbd> | Close |

## Scrolling capture and GIF recording

After selecting an area, extra buttons appear on the left of the dock at the bottom.

<p align="center">
  <img src="docs/screenshots/recording.png" alt="A GIF recording in progress: a dashed outline around the recorded area and a recording bar with Pause, Stop and Cancel buttons" width="820">
</p>

**Scrolling capture**
- Select the part of the window that scrolls, then click the scroll button and leave the mouse alone.
- OurSnip scrolls with the mouse wheel and waits for the screen to settle after each step. When it reaches the end, it stops and stitches the shots together.
- The result is saved to your folder and copied to the clipboard.
- Sticky headers, footers, status bars, scrollbars, hover highlights and tooltips are detected and handled. A fixed side panel (such as the Explorer navigation pane) is fine: only the moving part is matched and kept.
- If a step overshoots, OurSnip backs up and retries one notch at a time. If it still can't match, it saves what it has and tells you why.

**GIF recording**
- Click the record button, set the options, press **Start** (or <kbd>Enter</kbd>), then use **Pause / Resume**, **Stop** or **✕** (cancel) on the bar. Pressing your capture hotkey again also stops recording.
- Paused time is left out of the GIF. The mouse pointer is drawn in, which you can turn off in Settings.
- Identical frames are merged, so recordings of a mostly still screen stay small.

The dashed outline sits *outside* the recorded area, so clicks and scrolling reach the app underneath. On Windows 10 version 2004 and later, the outline and the bar never appear in your captures. Windows 10 may draw its own yellow border around the screen or window while a video is recorded; only Windows 11 lets apps turn that off.

### Before a recording starts
- After you select an area, nothing is recorded yet. Move or resize the area with its handles.
- Set the options in the bar at the bottom: area, full screen, another screen or one window; computer sound; which microphone; pointer; quality; timer. They are remembered.
- **Start** counts 3-2-1 in the middle of the area. To skip the bar, turn it off in Settings → *Recording* (Advanced).

### Tools during a recording
<p align="center">
  <img src="docs/screenshots/tools.png" alt="The tools bar during a recording: two parts of a page are hidden, with an arrow and a text drawn next to them" width="820">
</p>

Open the tools with the brush on the recording toolbar. The bar itself is never recorded.

- **Hide a part:** drag over it. The recording shows pixels, a blur or a solid colour there; on your screen it stays readable inside a red frame. Move the part, drag its corner, or remove it with ✕, all while recording.
- To hide something from the very first picture, use the crossed-out eye (<kbd>B</kbd>) in the bar before the recording.
- **On the window** makes new parts move with the window under them. **On the screen** leaves them where they are.
- **Draw and write:** pen, marker, arrow, box and text in six colours. Click a text again to change it. <kbd>Esc</kbd> or a right-click gives you the normal mouse back; <kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes.
- A recording of a single window can hide parts, but not show drawings, because it contains only that window. In a recording of several sources the tools are not available.

> [!CAUTION]
> Use **Solid** for passwords and numbers: pixels and blur can sometimes be guessed. Hiding does not follow content that scrolls inside a window, so scroll first and then hide. Check the recording before you share it.

### Mouse and keys
Turn these on in Settings → *Mouse and keys*, or with the wand button in the bar before a recording.

| Effect | Video | GIF |
|---|---|---|
| Highlight the mouse, with a ring for every click | Yes | Yes |
| Show pressed keys: shortcuts only, or everything you type | Yes | Yes |
| Zoom and follow the mouse: when you click, or all the time (1.25× to 3×) | Yes | No |
| Mouse click sound | Yes | No |

> [!CAUTION]
> With **Everything I type**, passwords you type while recording are visible too. **Shortcuts only** never shows typed text. The keyboard is only watched while you record with this option on, and nothing is stored.

### Webcam
<p align="center">
  <img src="docs/screenshots/webcam.png" alt="The webcam picture as a circle in the corner of the area to record, with its buttons below it" width="820">
</p>

- Turn it on with the webcam button in the bar before a recording, on the recording toolbar, or in Settings → *Video*. Your picture lies on the area and looks exactly as it will in the video or GIF.
- **Shape:** circle, square, rectangle, portrait, hexagon or a soft shape. Mirroring and a white border can be switched on and off.
- **Move** it by dragging. **Resize** it by dragging a corner or with the mouse wheel. Both work before and during the recording. It always stays inside the recorded area, and goes along when you move that.
- Point at the picture for its buttons. They are never recorded.
- It works for an area, a whole screen, a window and several at once. With **Zoom and follow the mouse**, the webcam is zoomed like the rest of the picture.
- No picture? Allow the camera in Windows Settings → *Privacy* → *Camera* (also for desktop apps), and close other apps that use it.

### Recording toolbar
- It opens at the bottom centre of the screen; drag it anywhere.
- While an area is recorded, drag any side of the outline, or the **Move** pill (its arrow keys work too), to move the area without stopping. The size stays the same: a video cannot change its size halfway.
- The tray icon turns into a pulsing red dot while recording and an amber pause sign while paused.
- **Pause / Resume**, **Stop** and **Discard** (asks first; you can switch the question off).
- The **half-moon arrow** at the right end collapses everything into a circle with the time. Drag it anywhere, even onto the taskbar or another screen; it stays there for the next recording until you quit the app. Click it to get the toolbar back.
- **Hide** removes everything from the screen while the recording goes on. Stop with your capture hotkey, or left-click the tray icon to stop or bring the toolbar back.
- Settings → *Recording* sets the countdown and what is shown when a recording starts.

### Video recording
- **An area:** select it in the editor and click the video-camera button.
- **A whole screen or one window:** left-click the tray icon → **Window** (or right-click → **Record video…**), pick a screen or window, then **Start recording**.
- **Several at once:** in the same window choose **Several at once** and pick two to four screens or windows, in the order you want them. Layouts: side by side, grid, or one big with the others small on the right.
- Stop with **Stop** on the bar or by pressing your capture hotkey again. Videos are saved to `Videos\OurSnip` unless you choose another folder.
- A window keeps recording while you work in other windows, but not while it is minimized (Windows stops drawing minimized windows).
- For the sharpest picture choose **Original**: the video has exactly the size of what you record. Any resolution below your screen's makes small text softer. Set a window to its final size before you start.
- Videos are encoded at constant quality, on the graphics card when it has an encoder and on the processor otherwise. The toolbar says which (GPU or CPU) when a video is saved.
- File size depends on the quality preset; Settings and the picker show an estimate per hour. With sound, the audio alone is at least 96 kbit/s (about 43 MB per hour), because that is the lowest rate the Windows AAC encoder accepts.

## Text from the screen

<p align="center">
  <img src="docs/screenshots/text.png" alt="Text from the screen: a selected area with text in several languages, and a panel with the text that was read plus Copy, Join lines, Search and Translate" width="820">
</p>

Press <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>T</kbd> anywhere and drag over the text. It is copied at once and shown in a panel, where you can correct it.

- **Languages:** English, Bangla, Hindi, Urdu, Spanish and Arabic. You never choose one: every line is read in the language it is written in, and a page can mix them.
- **Signs:** Greek letters, powers and indexes (x², H₂O), operators and relations (∑ ∫ √ ± ≤ ≠ ≈ ∞), sets and logic (∈ ∪ ∀ ∃), arrows, units (Ω °C μm) and currencies (৳ ₹ €).
- **On the picture:** hover over a word and select it right where it is, as on a web page.
- **Join lines** turns broken lines into one paragraph. **Search** and **Translate** open Google with the text.
- <kbd>Ctrl</kbd>+<kbd>C</kbd> or <kbd>Enter</kbd> copies and closes. Drag another area to read again.

**Small and private.** The first time, OurSnip downloads the reader and the languages once (9 MB in total, less if you turn languages off in Settings). After that it works offline. Pictures never leave your computer.

**Good to know:** printed text on a screen is read best. Very blurry video text may have mistakes. Handwriting is not supported, and neither are formulas with stacked fractions or matrices: signs are read line by line. Urdu in the Nastaliq style is harder than in the Naskh style.

## Logo and text

Settings → *Logo and text*: choose a logo (PNG, JPG, WebP or SVG), write a line or two in any language, and pick the place, size and strength. Switch it on separately for screenshots, GIFs and videos. The screenshot editor shows it before you save.

## Settings

<p align="center">
  <img src="docs/screenshots/launcher.png" alt="The quick-access panel with nine tiles for capture modes, recent files and the app, a capture timer and support links" width="300">
</p>

Left-click the tray icon for the quick-access panel: every capture mode, a capture timer, your recent files and the app. Double-click it to open the app window, right-click it for a plain menu.

<p align="center">
  <img src="docs/screenshots/settings.png" alt="The OurSnip window: Screenshot, Video, GIF and Scrolling cards, recent files, and the Simple / Advanced and Light / Dark switches in the sidebar" width="820">
  <br><br>
  <img src="docs/screenshots/settings-light.png" alt="The Video settings in light mode with all options shown" width="820">
</p>

Options marked *Advanced* appear after you switch to **Advanced** at the bottom left. Hidden options keep their values.

| Section | What you can change |
|---|---|
| Hotkeys | The capture and full-screen keys (click a box, press the new combination) |
| Saving | PNG or JPG (with quality), the screenshots folder, "ask every time", copy after saving |
| Editor | Default colour and line width |
| Scrolling capture | Show/hide the button, scroll step, wait time, maximum shots |
| Copy text | Languages (download or remove), copy at once |
| GIF recording | Show/hide the button, frames per second, maximum length, show the pointer |
| Video recording | Show/hide the button, resolution, frames per second, quality, codec, system sound, microphone, pointer, videos folder |
| Mouse and keys | Highlight, pressed keys, zoom, click sound. *Advanced:* how close the zoom goes |
| Logo and text | Logo, text, colour, place, size, strength; separately for screenshots, GIFs and videos |
| Upload | Your free [ImgBB API key](https://api.imgbb.com/), which enables Upload and Search similar |
| Updates | Check now, install updates, automatic checks on or off, version history, what is planned |
| Recording | Countdown, toolbar / small circle / hidden, ask before discarding. *Advanced:* options bar, big countdown, dashed line, pulse, Move pill |
| Theme | Light or dark. The switch is at the bottom of the Settings sidebar and in the quick-access panel |
| About and support | Start with Windows (on by default, so the hotkeys always work), what works on your version of Windows, links to the author |

Settings are stored in `%APPDATA%\app.oursnip.desktop\settings.json`, together with a backup copy. They are kept across updates.

> [!IMPORTANT]
> Uploaded images are public to anyone who has the link.

## Windows versions and accessibility

**Settings → About and support → This computer** shows what works on your PC. In general:

| Windows | Screenshots, GIF, text | Video | Good to know |
|---|---|---|---|
| 11 (64-bit) | Yes | Yes | Everything works |
| 10, version 2004 and later | Yes | Yes | Windows draws a yellow border around the recorded screen (not in the video) |
| 10, version 1903 and 1909 | Yes | Yes | Windows cannot leave the toolbar out of a recording of the whole screen |
| 10, version 1709 to 1809 | Yes | No | Video needs version 1903 |
| N and KN editions | Yes | With Microsoft's free Media Feature Pack | Settings → Apps → Optional features |
| Windows 11 on ARM | Yes | Yes | Runs through Windows' own x64 emulation |
| 32-bit Windows, Windows 10 on ARM, 8.1 and older | No | No | The installer tells you |

This table comes from Microsoft's documentation and from checking which system functions OurSnip needs. Not every version was tried on a real PC; please [report](https://github.com/Rakibul-Hashan/oursnip/issues) what does not work, with the text from **Copy details**.

**Accessibility:** every control can be reached with the keyboard and has a name for screen readers. Windows contrast themes, reduced motion and display scaling are respected. Selecting an area needs a mouse, pen or touch; <kbd>Ctrl</kbd>+<kbd>A</kbd> selects the whole screen and the arrow keys move a selection.

## Automatic updates

When a new version is published:
- The tray icon shows a **green dot**, and the tray menu shows **Update to vX.Y.Z**.
- **Settings → Updates** shows what's new. Click **Update now** to download, verify and install. OurSnip restarts by itself and opens its window with the changes. The same page lists what is planned next.

OurSnip checks shortly after it starts, every half hour, and when you open the app or the quick-access panel. You can turn this off in Settings. Updates come straight from this repository's [GitHub Releases](https://github.com/Rakibul-Hashan/oursnip/releases). There is no other server, and every update is signature-verified before it installs.

> [!NOTE]
> Versions older than v0.3.0 have no updater. Install a newer version once by hand, and every update after that happens inside the app.

## Troubleshooting

### Print Screen opens the Snipping Tool
Windows 11 assigns <kbd>PrtSc</kbd> to the Snipping Tool by default. Turn it off in **Settings → Accessibility → Keyboard → "Use the Print screen key to open screen capture"**, then restart OurSnip. You can also choose another hotkey in OurSnip's Settings, such as <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>X</kbd>.

### "Could not register Shift+PrintScreen"
Another app already uses that key; Lightshot is a common one. Quit that app, or pick a different hotkey in Settings.

### The app opens and closes immediately
Only one copy of OurSnip runs at a time, so an older copy is probably still running in the tray. Right-click the tray icon → **Quit**, then start OurSnip again.

Always install with **`OurSnip-Setup-x64.exe`**. The bare `oursnip.exe` from build artifacts is only the program, not the installer.

### An old version starts when Windows starts
Uninstall the old version from **Settings → Apps**, install the latest release, and start it once. This refreshes the start-with-Windows entry.

### Scrolling capture stops early or leaves gaps
Lower **Scroll step** or raise **Max wait after each scroll** in Settings. Pages that change while scrolling, such as animations or lazy-loaded content, can confuse the stitching.

## Building from source

**Prerequisites:**
- [Node.js 22 LTS](https://nodejs.org/)
- [Rust](https://rustup.rs/), stable
- [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/), with the *Desktop development with C++* workload

```powershell
git clone https://github.com/Rakibul-Hashan/oursnip.git
cd oursnip
npm install
npm run tauri dev      # run in development mode
npm run tauri build    # build the installer
```

Build output:
- `src-tauri\target\release\oursnip.exe` is the program alone.
- `src-tauri\target\release\bundle\nsis\OurSnip_<version>_x64-setup.exe` is the installer.

**Without a local toolchain:** every push to `main` is built on GitHub Actions. Download the result from **Actions → latest run → Artifacts → `windows-build`**.

**UI work in the browser:**
```bash
npm run dev
```
`npm run dev` serves the pages in a normal browser, with every Rust call mocked in `src/shared/api.ts`:
- `http://localhost:1420/` opens the editor on a mock desktop.
- `/settings.html` opens the Settings page.
- `/?intent=text&shot=/picture.png` tries text capture on a picture of your own (put it in `public/`).
- `/recbar.html?demo=gif|paused|scroll|done|error` opens the recording bar.

### Optional modules
The Cargo features `gif-recording`, `scrolling-capture`, `video-recording` and `auto-update` are on by default. Leave them out for a smaller build:
```powershell
npx tauri build -- --no-default-features                              # screenshots only
npx tauri build -- --no-default-features --features gif-recording     # screenshots + GIF
```
Modules that aren't in the build show as *not in this build* in Settings.

### Renaming and rebranding
| What | Where |
|---|---|
| App name | `src-tauri/tauri.conf.json` (`productName`, `identifier`, window titles), `src-tauri/src/lib.rs` (`APP_NAME`), `src/shared/brand.ts` |
| Colours, fonts, radii | `src/shared/theme.css` (CSS variables) |
| Annotation palette | `PALETTE` in `src/overlay/editor.ts` |
| Icon | `npx tauri icon your-icon.png -o src-tauri/icons` (1024×1024 PNG) |

## Releasing a new version

Releases are built and signed by [`.github/workflows/build-windows.yml`](.github/workflows/build-windows.yml) when a `v*` tag is pushed.

**One-time setup** (repository **Settings → Secrets and variables → Actions**):

| Type | Name | Value |
|---|---|---|
| Variable | `TAURI_UPDATER_PUBKEY` | Contents of `oursnip.key.pub` |
| Secret | `TAURI_SIGNING_PRIVATE_KEY` | Contents of `oursnip.key` |
| Secret | `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | The key's password |

Create the key pair once with `npx tauri signer generate -w "%USERPROFILE%\.tauri\oursnip.key"`. Keep `tauri.conf.json`'s `pubkey` as the placeholder: CI injects the real one from the variable.

> [!WARNING]
> Never commit or share `oursnip.key`, and keep a backup of the key and its password, for example in a password manager. If it is lost, installed copies can no longer accept updates.

**Each release:**
1. Bump the version in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and `package.json`.
2. Commit, tag and push:
   ```bash
   git add .
   git commit -m "vX.Y.Z: short summary"
   git push
   git tag vX.Y.Z
   git push origin vX.Y.Z
   ```
3. After about 40 minutes, the release appears with:
   - the installer, plus a fixed-name copy `OurSnip-Setup-x64.exe` for the website,
   - its `.sig` signature,
   - `latest.json`.

The commit message becomes the *What's new* text in the app. CI stops with a clear error if the tag and version don't match, or if a key is missing.

## Project structure

```
index.html, settings.html       Capture editor and Settings window
recbar.html, recframe.html      Recording bar and recording outline
src/overlay/                    Editor: selection, tools, toolbars, shapes, actions
src/ocr/                        Text from the screen: line finder, reader, worker threads, downloads
ocr/                            The reader and its languages, downloaded by the app when needed
src/settings/                   App window: home, recent files, settings, hotkey recorder
src/recbar/                     Recording toolbar (dock)
src/launcher/, src/alert/       Quick-access panel and alert dialog
src/rectools/                   Tools bar during a recording
src/recboard/, src/recshield/   Drawings and hidden parts on the recorded area
src/recgrip/, src/recframe/     "Move" pill and dashed outline of a recorded area
src/countdown/                  Big 3-2-1 before a recording
src/picker/                     Screen / window picker for video
src/shared/                     IPC + browser mock, theme, brand
src-tauri/src/
  lib.rs          App wiring, plugins, window lifecycle
  capture.rs      Monitor capture under the cursor, overlay placement
  commands.rs     IPC commands (raw bytes, no base64)
  history.rs      Recent files: list, previews, copy, delete
  hotkeys.rs      Global hotkeys
  record.rs       Recording bar, outline and job control
  tools.rs        Hidden parts, drawing board and tools bar (unit-tested)
  mark.rs         Logo and text on captures (unit-tested)
  scene.rs        Layouts for several screens and windows (unit-tested)
  system.rs       What this version of Windows can do (unit-tested)
  webcam.rs       Webcam window: place, size, shape, its buttons (unit-tested)
  effects.rs      Mouse and key effects: camera, drawing, click sound (unit-tested)
  input.rs        Mouse and keyboard watcher while recording (Windows hooks)
  gif_rec.rs      GIF recorder               [feature: gif-recording]
  media/          MP4 encoder (Media Foundation), a crate of its own
  video_rec.rs    MP4 recorder (Windows)     [feature: video-recording]
  video_math.rs   Output size, bit rates, audio resampling (unit-tested)
  scroll_cap.rs   Auto-scroll and capture    [feature: scrolling-capture]
  stitch.rs       Image stitching (unit-tested)
  updater.rs      GitHub Releases updater    [feature: auto-update]
  tray.rs         Tray icon and menu
  panels.rs       Quick-access panel and alert windows
  output.rs       PNG/JPG encoding, saving, clipboard
  settings.rs     Settings file with backup and recovery
src-tauri/windows/hooks.nsh     Installer: comes to the front, checks the Windows version
website/                        Marketing site (deployed separately on Vercel)
```

**Tech stack:** [Tauri 2](https://tauri.app/) (Rust), TypeScript and [Vite](https://vite.dev/), with no UI framework. Capture uses [`xcap`](https://crates.io/crates/xcap), the clipboard uses [`arboard`](https://crates.io/crates/arboard), and GIF encoding uses [`gif`](https://crates.io/crates/gif).

**Why it feels instant:**
- The capture window is created at startup and kept hidden.
- Pixels travel as raw RGBA bytes rather than base64.
- The window only appears after the frame is painted.
- Frame memory is freed as soon as the editor closes.

## Changelog

See [CHANGELOG.md](CHANGELOG.md).

## Known limitations

- Windows only for now. The code is cross-platform, but macOS still needs menu-bar overlay handling and Screen Recording permission. A Mac build is planned.
- With several monitors, only the monitor under the mouse is captured.
- Hidden parts follow a window, not the content that scrolls inside it.
- Content that changes while scrolling (animations, lazy loading) can produce imperfect scrolling captures.

See [`docs/LIGHTSHOT_FEATURES.md`](docs/LIGHTSHOT_FEATURES.md) for a feature comparison with Lightshot.

**Icons:** [Fluent UI System Icons](https://github.com/microsoft/fluentui-system-icons) by Microsoft (MIT).

## Contributing

OurSnip is open source and welcomes help: bug reports, ideas, translations and code. Read [CONTRIBUTING.md](CONTRIBUTING.md) to get started. Issues labelled **good first issue** are a friendly place to begin.

## License

OurSnip is free software under the [GNU General Public License v3.0](LICENSE) (or, at your option, any later version). You may use, study, change and share it, and if you share a changed version you must share its source under the same license.

Third-party parts keep their own licenses, for example the [Fluent UI System Icons](https://github.com/microsoft/fluentui-system-icons) (MIT) and the text reader, [Tesseract](https://github.com/tesseract-ocr/tesseract) (Apache 2.0, see [`ocr/README.md`](ocr/README.md)).

## ☕ Support me, if you like

OurSnip is free. If it saves you time, you can [buy me a coffee](https://www.buymeacoffee.com/rakibulhashanrabbi) or say hello:

[Website](https://rakibulhashanrabbi.com/) | [LinkedIn](https://www.linkedin.com/in/rakibulhashanrabbi/) | [Facebook](https://www.facebook.com/rakibulhashanrabbi/) | [Report a bug](https://github.com/Rakibul-Hashan/oursnip/issues/new)

Made by [Rakibul Hashan Rabbi](https://rakibulhashanrabbi.com/).
