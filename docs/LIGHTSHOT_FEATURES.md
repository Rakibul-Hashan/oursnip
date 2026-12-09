# Lightshot feature research → OurSnip v0.1 parity

Research date: 2026-12-09. "Source" = public reviews/guides that describe Lightshot.
Lightshot's own docs are thin, so anything marked *unverified* comes from general
knowledge and should be double-checked against the real app.

## 1. What Lightshot does

| Area | Lightshot behaviour | Source |
|---|---|---|
| Launch | Sits in the system tray; claims the **PrtSc** key on install | Softpedia review, TheWindowsClub |
| Hotkeys | **PrtSc** = select area, **Shift+PrtSc** = instant full-screen save; both re-assignable in Options → Hotkeys | ArkThinker guide, Softpedia |
| In-editor keys | **Ctrl+C** copy, **Ctrl+S** save, **Ctrl+D** upload, **Ctrl+E** open in online editor | codegenes.net guide (secondary source) |
| Selection | Drag a region; pixel size is shown while dragging; region can be moved/resized afterwards | ScreenSnap review, AlternativeTo |
| Annotation | Pen, line, arrow, rectangle, marker (highlighter), text, colour picker, undo | ScreenSnap review, AlternativeTo |
| Output | Save to disk, copy to clipboard, print | BetaNews, Softpedia |
| Cloud | Upload to prnt.sc → short public link; "search similar images"; share to social networks | Chrome Web Store listing, Software Advice |
| Formats | PNG or JPEG configurable | FileHorse |
| Known gaps users complain about | No text size/font control, no step-number tool, weak multi-monitor support, prnt.sc links are guessable (privacy) | AlternativeTo, ScreenSnap |

## 2. OurSnip v0.1 status

| Feature | Status | Notes |
|---|---|---|
| Tray icon, left-click = capture, menu (capture / full screen / folder / settings / quit) | ✅ | |
| PrtSc area capture, Shift+PrtSc instant save, both re-assignable | ✅ | Recorder UI in Settings |
| Dimmed overlay, drag-select, live `W × H` label | ✅ | Physical pixels (HiDPI correct) |
| Move / 8-handle resize selection | ✅ | + arrow keys nudge (Shift = 10 px) |
| Pen, line, arrow, rectangle, marker, text, colour, undo | ✅ | Same set as Lightshot |
| Copy (Ctrl+C / Enter), Save (Ctrl+S), Print (Ctrl+P), Close (Esc) | ✅ | Save dialog or silent auto-save (setting) |
| Upload (Ctrl+D) → short link | ✅ *(optional)* | Uses ImgBB with your own free key instead of prnt.sc. Off by default — nothing leaves the PC unless you set a key. **Not tested against the live API yet.** |
| Search similar images | ✅ *(optional)* | Uploads via ImgBB, then opens Google Lens with the image URL |
| PNG / JPG + quality | ✅ | |
| Share to social networks | ❌ later | |
| Ctrl+E online editor | ❌ not planned | Editing happens in-app |
| Span all monitors in one overlay | ❌ later | v0.1 captures the monitor under the mouse |

### Improvements over Lightshot already in v0.1
- **Ellipse** and **Pixelate** (hide passwords/emails) tools
- **Redo** (Ctrl+Y / Ctrl+Shift+Z)
- **Text size and line width** via mouse wheel (Lightshot users ask for this)
- Shift = 45° lines / perfect squares and circles; Shift while selecting = square
- Ctrl+A = whole screen; single-letter tool keys (P L A R E M T B)
- Right-click steps back: tool → selection → close
- Private by default (no account, no telemetry, no upload unless configured)
- Light/dark aware settings, all colours in one theme file

## 3. ShareX comparison (from getsharex.com, checked 2026-12-09)

ShareX is much bigger than Lightshot. Its capture methods include Fullscreen, Active window,
Active monitor, Region, Last region, Screen recording, Screen recording (GIF), Scrolling capture
and Auto capture. Its region tools add Speech balloon, Step, Magnify, Spotlight, Blur, Pixelate,
Highlight and more. After-capture tasks include Pin to screen, Recognize text (OCR) and Scan QR code.

| ShareX feature | OurSnip | Cost to add | Worth it? |
|---|---|---|---|
| Scrolling capture | ✅ v0.2 | — | — |
| Screen recording (GIF) | ✅ v0.2 | — | — |
| Pixelate | ✅ v0.1 | — | — |
| Last region (re-capture same area) | ❌ | very small | **yes, next** |
| Active window / active monitor capture | ❌ | small | yes |
| Step numbers (1, 2, 3 badges) | ❌ | small | **yes** — top request for tutorials |
| Blur, Highlight, Spotlight, Magnify | ❌ | small each | yes |
| Pin to screen | ❌ | small | yes |
| Recognize text (OCR) | ❌ | medium (Windows has a built-in OCR API) | yes |
| Scan QR code | ❌ | small–medium | maybe |
| Delay timer (3/5/10 s) | ❌ | very small | yes |
| Screen recording to MP4 | ❌ | large (encoder adds MBs) | as an optional module |
| Auto capture, image effects, workflows | ❌ | large | no — that is what makes ShareX heavy |

## 4. Roadmap ideas
1. Multi-monitor overlay spanning the whole virtual desktop
2. Window/element auto-detect on hover (snap selection to a window)
3. Step-number badges (1, 2, 3…) and a blur brush
4. Pin screenshot to screen (always-on-top floating image)
5. OCR (copy text from screenshot) — Windows has a built-in OCR API
6. Capture history panel
7. ~~Scrolling capture~~ / ~~GIF recording~~ — done in v0.2
8. MP4 screen recording as an optional module (Windows Media Foundation encoder, no bundled ffmpeg)
9. "Smart zoom" recorder: log cursor and clicks during recording, then auto-zoom and pan toward
   the cursor in a post-processing step (like Screen Studio). Builds on #8.
10. macOS port: overlay above the menu bar, Screen Recording permission prompt, transparent
    frame window needs `macOSPrivateApi`
