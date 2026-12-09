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
index.html / settings.html     দুটি উইন্ডো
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
- macOS: কোড ক্রস-প্ল্যাটফর্ম, তবে মেনুবারের উপরে ওভারলে আর Screen Recording permission-এর কাজ এখনো বাকি।
