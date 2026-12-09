# OurSnip (placeholder name)

Lightshot-এর মতো একটি হালকা স্ক্রিনশট অ্যাপ। **PrtSc** চাপলে স্ক্রিন ফ্রিজ হবে, এরিয়া সিলেক্ট করবেন, তার ওপর আঁকবেন, তারপর Copy / Save / Print / Upload করবেন।

- **Stack:** Tauri v2 (Rust) + Vanilla TypeScript + Vite. কোনো React/UI লাইব্রেরি নেই, কারণ লক্ষ্য ১–২ MB সাইজ। পুরো ফ্রন্টএন্ড gzip করলে প্রায় ১৪ KB।
- **Windows-এ যা লাগবে না:** আলাদা কোনো runtime। Windows 10/11-এ WebView2 আগে থেকেই থাকে।
- ফিচার রিসার্চ ও Lightshot-এর সাথে তুলনা: [`docs/LIGHTSHOT_FEATURES.md`](docs/LIGHTSHOT_FEATURES.md)

---

## শর্টকাট

| কী | কাজ |
|---|---|
| `PrtSc` | এরিয়া সিলেক্ট করে স্ক্রিনশট (Settings থেকে বদলানো যায়) |
| `Shift+PrtSc` | পুরো স্ক্রিন সরাসরি ফোল্ডারে সেভ |
| `Ctrl+C` / `Enter` | কপি করে বন্ধ |
| `Ctrl+S` | সেভ |
| `Ctrl+D` | আপলোড করে লিংক কপি (ImgBB key দিলে) |
| `Ctrl+P` | প্রিন্ট |
| `Ctrl+Z` / `Ctrl+Y` | Undo / Redo |
| `Ctrl+A` | পুরো স্ক্রিন সিলেক্ট |
| `P L A R E M T B` | Pen, Line, Arrow, Rect, Ellipse, Marker, Text, Pixelate |
| মাউস হুইল | লাইনের পুরুত্ব / টেক্সট সাইজ |
| `Shift` + ড্র্যাগ | ৪৫° লাইন, বর্গ বা বৃত্ত |
| Arrow কী | সিলেকশন সরানো (Shift দিলে ১০px করে) |
| রাইট-ক্লিক | টুল বাদ, তারপর সিলেকশন বাদ, তারপর বন্ধ |
| `Esc` | বন্ধ |

---

## নতুন (v0.2): স্ক্রলিং স্ক্রিনশট ও GIF রেকর্ডিং

এরিয়া সিলেক্ট করার পর নিচের টুলবারের বাম দিকে দুটি নতুন বাটন পাবেন:

| বাটন | কাজ |
|---|---|
| ⇵ **Scrolling capture** | সিলেক্ট করা অংশটি নিজে থেকে মাউস হুইল দিয়ে স্ক্রল করে, প্রতিটি অংশের স্ক্রিনশট নিয়ে জোড়া লাগিয়ে একটি লম্বা ছবি বানায়। পেজের শেষে পৌঁছালে নিজে থামে। ছবিটা ফোল্ডারে সেভ হয় আর ক্লিপবোর্ডেও কপি হয়। |
| ⏺ **Record GIF** | সিলেক্ট করা অংশটি GIF হিসেবে রেকর্ড করে। রেকর্ডিং বারে **❚❚ Pause / ▶ Resume**, **■ Stop** আর **✕** (বাতিল) আছে। আবার **PrtSc** চাপলেও থামে। Pause থাকা সময়টা GIF-এ আসে না। |

- রেকর্ড করা অংশের **বাইরে** চারপাশে সরু লাল দাগ থাকবে, আর নিচে বা উপরে ছোট একটা বার থাকবে। দাগগুলো অংশটির ওপরে পড়ে না, তাই মাউস ক্লিক বা স্ক্রল ঠিকমতো নিচের অ্যাপে যায়। Windows 10 (2004) বা তার পরের ভার্সনে এগুলো রেকর্ডিংয়ে আসে না।
- GIF-এ মাউস পয়েন্টার দেখায় (Settings থেকে বন্ধ করা যায়)। একই রকম পরপর ফ্রেম একটি ফ্রেমে মিলিয়ে দেওয়া হয়, তাই স্থির স্ক্রিনের GIF ছোট হয়।
- স্ক্রলিং যেকোনো অ্যাপে কাজ করে যেটা মাউস হুইলে স্ক্রল হয়: File Explorer, Settings, ব্রাউজার, এডিটর, চ্যাট। অ্যাপ নিজেই মাউস পয়েন্টার অংশটির উপরের দিকে রেখে স্ক্রল করে, শেষে পয়েন্টার আগের জায়গায় ফিরিয়ে দেয়। স্ক্রলিংয়ের সময় মাউস নাড়াবেন না।
- জোড়া লাগানোর সময় স্টিকি হেডার (যেমন Explorer-এর কলামের নাম), ফুটার বা স্ট্যাটাস বার, স্ক্রলবার, মাউসের নিচে row হাইলাইট আর tooltip আলাদা করে সামলানো হয়।
- এক ধাপে বেশি স্ক্রল হয়ে গেলে অ্যাপ নিজে পেছনে গিয়ে ১ notch করে আবার চেষ্টা করে। তারপরও না মিললে যতটুকু জোড়া লেগেছে ততটুকু সেভ করে কারণ জানায়।
- পাশে স্থির প্যানেল থাকলে (যেমন Explorer-এর বাম দিকের navigation pane) অ্যাপ নিজে বুঝে নেয় কোন অংশটা স্ক্রল হচ্ছে। শুধু সেই অংশ মিলিয়ে জোড়া লাগায়, আর শেষ ছবিও সেটুকুতে কেটে দেয়।
- প্রতিবার স্ক্রলের পর স্ক্রিন স্থির হওয়া পর্যন্ত অপেক্ষা করে (smooth scrolling বা লোডিং শেষ হওয়া পর্যন্ত), তারপর ছবি নেয়।

### ফিচার চালু/বন্ধ (অ্যাপ হালকা রাখতে)
- **Settings থেকে:** "Show the Scrolling capture button" / "Show the Record GIF button" বন্ধ করলে বাটন লুকিয়ে যায়।
- **বিল্ড থেকে বাদ দিলে** exe-ও ছোট হয়:
  ```powershell
  npx tauri build -- --no-default-features                              # শুধু স্ক্রিনশট
  npx tauri build -- --no-default-features --features gif-recording     # স্ক্রিনশট + GIF
  # মডিউলগুলোর নাম: gif-recording, scrolling-capture, auto-update
  ```
  বাদ দেওয়া মডিউলগুলো Settings-এ ধূসর হয়ে "not in this build" দেখায়।

---

## অটো-আপডেট (v0.3 থেকে): GitHub Releases দিয়ে, বিনা খরচে

GitHub-এ নতুন ভার্সন রিলিজ করলে ইনস্টল করা অ্যাপ নিজেই তা ধরবে:
- ট্রে আইকনে **সবুজ ডট** আসবে, ট্রে মেনুতে **⬆ Update to vX…** দেখাবে।
- Settings → **Updates**-এ নতুন কী এসেছে দেখে **Update now** চাপুন।
- আপডেট ব্যাকগ্রাউন্ডে ডাউনলোড হবে, তারপর সিগনেচার মিলিয়ে দেখা হবে, তারপর ইনস্টলার নিজে চলবে। শেষে অ্যাপ আবার খুলবে।
- অ্যাপ চালু হওয়ার ২০ সেকেন্ড পরে একবার আর তারপর প্রতি ৬ ঘণ্টায় নিজে থেকে চেক করে (Settings থেকে বন্ধ করা যায়)।
- কোনো সার্ভার লাগে না। অ্যাপ শুধু `releases/latest/download/latest.json` পড়ে।

### একবারের সেটআপ (৫ মিনিট)
**১. সাইনিং key বানান** (আপনার পিসিতে, প্রজেক্ট ফোল্ডারে):
```powershell
npx tauri signer generate -w "$env:USERPROFILE\.tauri\oursnip.key"
```
একটা পাসওয়ার্ড দিন। এতে দুটি ফাইল তৈরি হবে: `oursnip.key` (প্রাইভেট, **কাউকে দেবেন না**) আর `oursnip.key.pub` (পাবলিক)।

**২. পাবলিক key GitHub-এ রাখুন:** রিপো → **Settings → Secrets and variables → Actions → Variables ট্যাব → New repository variable**
- `TAURI_UPDATER_PUBKEY` = `oursnip.key.pub` ফাইলের পুরো লেখা

(`tauri.conf.json`-এ `PASTE_YOUR_PUBLIC_KEY_HERE` যেমন আছে তেমনই থাকবে। বিল্ডের সময় key এই variable থেকে বসানো হয়, তাই ফাইল বদলালেও key কখনো মুছে যায় না।)

**৩. প্রাইভেট key GitHub-এ রাখুন:** রিপো → **Settings → Secrets and variables → Actions → New repository secret**
- `TAURI_SIGNING_PRIVATE_KEY` = `oursnip.key` ফাইলের পুরো লেখা
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` = ধাপ ১-এর পাসওয়ার্ড

> ⚠ প্রাইভেট key আর পাসওয়ার্ড কোথাও ব্যাকআপ রাখুন (যেমন পাসওয়ার্ড ম্যানেজার)। হারিয়ে গেলে আগে ইনস্টল করা অ্যাপগুলো আর আপডেট নিতে পারবে না, তখন সবাইকে আবার হাতে করে ইনস্টল করাতে হবে।

### প্রতিবার নতুন ভার্সন রিলিজ করতে
1. ভার্সন বাড়ান, যেমন `0.3.0` থেকে `0.4.0`, এই তিন জায়গায়: `src-tauri/tauri.conf.json`, `package.json`, `src-tauri/Cargo.toml`
2. Commit আর push করুন। তারপর ট্যাগ দিন:
   ```bash
   git tag v0.4.0
   git push origin v0.4.0
   ```
3. ১০–১৫ মিনিট পর GitHub Releases-এ ইনস্টলার, সিগনেচার আর `latest.json` চলে আসবে। চালু থাকা অ্যাপগুলো ৬ ঘণ্টার মধ্যে আপডেট দেখাবে, আর **Check now** চাপলে সাথে সাথে দেখাবে।

ট্যাগ আর ভার্সন না মিললে বা key সেট না থাকলে CI পরিষ্কার error দিয়ে থেমে যাবে। commit message-টাই আপডেটের "What's new" হিসেবে দেখাবে।

> প্রথমবার: v0.3.0 নিজে হাতে একবার ইনস্টল করতে হবে, কারণ আগের ভার্সনে updater ছিল না। এরপর থেকে সব আপডেট অ্যাপের ভেতর থেকেই হবে।

---

## Windows-এ চালানো (প্রথমবার)

### ১. টুল ইনস্টল (একবারই করতে হবে)
1. **Node.js 22 LTS** — https://nodejs.org
2. **Rust** — https://rustup.rs থেকে `rustup-init.exe` চালান (default অপশন রাখুন)
3. **Microsoft C++ Build Tools** — https://visualstudio.microsoft.com/visual-cpp-build-tools/ → ইনস্টলারে *“Desktop development with C++”* টিক দিন

### ২. প্রজেক্ট চালানো
```powershell
cd oursnip
npm install
npm run tauri dev      # ডেভেলপমেন্ট মোড (প্রথমবার Rust কম্পাইলে কয়েক মিনিট লাগবে)
```
অ্যাপটি ট্রে-তে (ঘড়ির পাশে) চলে যাবে। প্রথমবার Settings উইন্ডো খুলবে। এরপর `PrtSc` চাপুন।

### ৩. ইনস্টলার বানানো
```powershell
npm run tauri build
```
আউটপুট:
- `src-tauri\target\release\oursnip.exe` — শুধু exe (portable)
- `src-tauri\target\release\bundle\nsis\OurSnip_0.1.0_x64-setup.exe` — ইনস্টলার

### ⚠ নতুন exe খুলে সাথে সাথে বন্ধ হয়ে গেলে
OurSnip একসাথে একটাই চলে। পুরনো কোনো কপি ট্রে-তে চালু থাকলে নতুনটা খোলার সাথে সাথে বন্ধ হয়ে যায়। ট্রে আইকনে রাইট-ক্লিক → **Quit**, তারপর আবার খুলুন। ইনস্টল করতে সবসময় **`OurSnip_x.y.z_x64-setup.exe`** চালাবেন। `oursnip.exe` শুধু অ্যাপ, ইনস্টলার নয়।

### ⚠ PrtSc কাজ না করলে (Windows 11)
Windows 11-এ PrtSc কী ডিফল্টভাবে Snipping Tool-কে দেওয়া থাকে। বন্ধ করতে:
**Settings → Accessibility → Keyboard → “Use the Print screen key to open screen capture” → Off**, তারপর অ্যাপটি রিস্টার্ট করুন।
অথবা অ্যাপের Settings থেকে অন্য কোনো কী সেট করুন (যেমন `Ctrl+Shift+X`)।

---

## নিজের পিসিতে বিল্ড ছাড়াই exe পাওয়া (GitHub Actions)
`.github/workflows/build-windows.yml` আগেই দেওয়া আছে। রিপোটি GitHub-এ পুশ করলে Windows মেশিনে নিজে থেকে বিল্ড হবে।
তারপর **Actions → সর্বশেষ run → Artifacts → `windows-build`** থেকে exe আর ইনস্টলার ডাউনলোড করুন। এই ধাপে exe আর ইনস্টলারের আসল সাইজও দেখাবে।

---

## ব্রাউজারে UI ডেভেলপ করা (Tauri ছাড়া)
```bash
npm run dev
```
- http://localhost:1420/ — ক্যাপচার এডিটর, একটি নকল ডেস্কটপ ইমেজ দিয়ে
- http://localhost:1420/settings.html — সেটিংস পেজ

`src/shared/api.ts` ব্রাউজারে সব Rust কল mock করে, তাই টুলবার বা ডিজাইনের কাজ শুধু ব্রাউজারেই করা যায়।

---

## নাম ও রঙ বদলানো
| কী বদলাবেন | কোথায় |
|---|---|
| অ্যাপের নাম | `src-tauri/tauri.conf.json` (`productName`, `identifier`, উইন্ডো `title`) · `src-tauri/src/lib.rs` (`APP_NAME`) · `src/shared/brand.ts` |
| সব রঙ, ফন্ট, রেডিয়াস | `src/shared/theme.css` (CSS variables) |
| টীকার রঙের প্যালেট | `src/overlay/editor.ts` → `PALETTE` |
| আইকন | ১০২৪×১০২৪ PNG বানিয়ে `npx tauri icon your-icon.png -o src-tauri/icons` |

---

## প্রজেক্ট স্ট্রাকচার
```
index.html / settings.html     ক্যাপচার এডিটর ও সেটিংস
recbar.html / recframe.html    রেকর্ডিং বার ও লাল ফ্রেম
src/recbar/     রেকর্ডিং বারের লজিক
src/overlay/
  editor.ts     সিলেকশন, হ্যান্ডেল, টুল, টুলবার, কীবোর্ড, রেন্ডারিং
  shapes.ts     প্রতিটি টীকা কীভাবে আঁকা হয় (pen, arrow, pixelate…)
  geometry.ts   rect/point হেল্পার
  actions.ts    copy / save / upload / search / print
  icons.ts      inline SVG আইকন
src/settings/   সেটিংস UI + হটকি রেকর্ডার
src/shared/     api (IPC + mock), theme, brand
src-tauri/src/
  lib.rs        অ্যাপ ওয়্যারিং, প্লাগইন, উইন্ডো লাইফসাইকেল
  capture.rs    কার্সরের নিচের মনিটর ক্যাপচার (xcap), ওভারলে দেখানো
  commands.rs   IPC কমান্ড (raw bytes, JSON নয়)
  hotkeys.rs    গ্লোবাল হটকি
  record.rs     রেকর্ডিং বার, ফ্রেম, start/stop (GIF ও স্ক্রলিংয়ে একসাথে ব্যবহৃত)
  gif_rec.rs    GIF রেকর্ডার    [feature: gif-recording]
  scroll_cap.rs অটো-স্ক্রল + ক্যাপচার    [feature: scrolling-capture]
  stitch.rs     ছবি জোড়া লাগানোর অ্যালগরিদম (unit test সহ)
  updater.rs    GitHub Releases থেকে আপডেট    [feature: auto-update]
  tray.rs       ট্রে আইকন ও মেনু
  output.rs     PNG/JPG এনকোড, ফাইল সেভ, ক্লিপবোর্ড
  settings.rs   JSON সেটিংস (%APPDATA%\app.oursnip.desktop\settings.json)
```

### কেন দ্রুত চলে
- ক্যাপচার শুরুতেই ওভারলে উইন্ডো তৈরি হয়ে লুকানো থাকে, তাই PrtSc চাপলে নতুন উইন্ডো বানাতে সময় লাগে না।
- পিক্সেল **raw RGBA bytes** হিসেবে IPC দিয়ে যায়। ৪K স্ক্রিনে base64 বা PNG round-trip হয় না।
- ছবি পেইন্ট হওয়ার পরই উইন্ডো দেখানো হয়, ফলে আগের পুরনো ফ্রেম ঝলক দেয় না।
- ওভারলে বন্ধ হলে ফ্রেমের মেমরি (৪K-তে প্রায় ৩০ MB) ছেড়ে দেওয়া হয়।

---

## জানা সীমাবদ্ধতা (v0.1)
- **আসল Windows মেশিনে এখনো টেস্ট হয়নি।** Rust কোড Linux-এ কম্পাইল হয়েছে, আর এডিটর UI ব্রাউজারে টেস্ট করা হয়েছে। Windows-এ প্রথম রানে কোনো সমস্যা হলে error মেসেজটি পাঠান।
- একাধিক মনিটর থাকলে শুধু মাউস যে মনিটরে আছে সেটিই ক্যাপচার হয়।
- ImgBB আপলোড লাইভ API-এর বিরুদ্ধে টেস্ট করা হয়নি।
- স্ক্রলিং ক্যাপচার ও GIF আসল Windows-এ এখনো টেস্ট হয়নি। জোড়া লাগানোর অ্যালগরিদম আর GIF এনকোডার unit test-এ পাস করেছে। যেসব পেজ স্ক্রল করার সময় নিজের চেহারা বদলায় (অ্যানিমেশন, lazy-load), সেখানে ফলাফল খারাপ হতে পারে।
- macOS: কোড ক্রস-প্ল্যাটফর্ম, তবে মেনুবারের উপরে ওভারলে আর Screen Recording permission-এর কাজ এখনো বাকি।
