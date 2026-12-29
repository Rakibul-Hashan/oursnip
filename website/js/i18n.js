/**
 * OurSnip website: Bangla text.
 *
 * English lives in index.html. Visitors with a Bangla browser, or whose clock is
 * set to Bangladesh, get the text below instead. App names, keys and buttons stay
 * in English on purpose, because that is what people see in the app.
 *
 * No location service is used. Order: ?lang=bn|en, the visitor's own choice, then
 * the browser. To add text: give the element data-i18n="key" and add the key here.
 */
(() => {
  "use strict";

  const KEY = "oursnip:lang";

  const BN = {
    "nav.ways": "কী কী পারে",
    "nav.fx": "Tutorial-এর জন্য",
    "nav.video": "Video দেখুন",
    "nav.faq": "প্রশ্ন-উত্তর",

    "hero.kicker": "Windows-এর জন্য ফ্রি screen capture app",
    "hero.title": "একটা key চাপুন।<br />যা খুশি snip করুন।",
    "hero.sub":
      "Screen-এর যেকোনো অংশ drag করে নিন, arrow বা লেখা বসান, গোপন তথ্য ঝাপসা করুন, তারপর যেখানে দরকার paste করুন। Video, GIF আর scrolling capture সাথেই আছে।",
    "hero.hint": "এই screen-এর যেকোনো জায়গায় drag করে দেখুন",

    "cap.title": "বলে বোঝানোর চেয়ে<br />দেখিয়ে দিন",
    "cap.lead": "Mouse রাখলে ধীরে চলবে, দ্রুত scroll করলে দ্রুত।",
    "tile.1": "দশটা রং। Mouse wheel ঘোরালে মোটা-চিকন হয়।",
    "tile.2": "পুরো page বা লম্বা file list একটাই ছবিতে।",
    "tile.3": "মাঝখানে থামানো যায়। Mouse pointer-ও দেখা যায়।",
    "tile.4": "এক টানে email আর password ঝাপসা।",
    "tile.5": "লেখার ওপর রং পড়ে, লেখা ঢাকে না।",
    "tile.6": "নতুন version এলে tray-তে সবুজ dot। এক click-এই update।",

    "ways.title": "Screen ধরে রাখার<br />চারটা উপায়",
    "ways.lead": "একটা বেছে নিন। কখন লাগে আর কীভাবে করবেন, দেখে নিন।",
    "ways.key": "Shortcut",
    "ways.screenshot.for": "Bug দেখানো, class-এর note বা কাউকে চট করে কিছু বোঝানোর জন্য।",
    "ways.screenshot.1": "Key চাপুন। Screen থেমে যাবে।",
    "ways.screenshot.2": "যতটুকু দরকার, drag করে নিন।",
    "ways.screenshot.3": "Arrow বা লেখা বসান, দরকারে pixelate করুন। তারপর <kbd>Ctrl</kbd> <kbd>C</kbd> চেপে paste করুন।",
    "ways.video.for": "Tutorial, demo বা class record করার জন্য। MP4 হিসেবে save হয়।",
    "ways.video.1": "Key চেপে একটা জায়গা drag করুন, অথবা পুরো screen বা একটা window বেছে নিন।",
    "ways.video.2": "Computer-এর sound, microphone আর quality ঠিক করে Start চাপুন।",
    "ways.video.3": "Stop চাপুন। File পাবেন <b>Videos\\OurSnip</b> folder-এ।",
    "ways.gif.for": "ছোট কিছু দেখানোর জন্য। Chat বা document-এ নিজে থেকেই চলে।",
    "ways.gif.1": "Key চেপে ছোট একটা জায়গা drag করুন।",
    "ways.gif.2": "Start চেপে যা দেখাতে চান করুন। দরকার হলে pause করুন।",
    "ways.gif.3": "Stop চাপুন। GIF পাঠানোর জন্য তৈরি।",
    "ways.scrolling.for": "লম্বা page, chat বা file list, যা এক screen-এ ধরে না।",
    "ways.scrolling.1": "Key চেপে যে অংশটা scroll হয়, সেটা drag করুন।",
    "ways.scrolling.2": "Mouse ছেড়ে দিন। OurSnip নিজেই scroll করবে।",
    "ways.scrolling.3": "পুরোটা একটা লম্বা ছবি হয়ে save আর copy হয়ে যাবে।",

    "fx.title": "কোথায় click করছেন,<br />দর্শক দেখবে",
    "fx.lead": "Tutorial বানাচ্ছেন? Record করার আগে এগুলো চালু করুন, পরে আর edit করতে হবে না।",
    "fx.mouse": "Mouse চোখে পড়বে",
    "fx.mouse.text": "Pointer-এর চারপাশে হালকা গোল দাগ, আর প্রতি click-এ একটা ring।",
    "fx.keys": "কোন key চাপলেন, দেখাবে",
    "fx.keys.text": "<kbd>Ctrl</kbd> <kbd>C</kbd> চাপলে দর্শকও দেখবে। “Shortcuts only” রাখলে আপনার type করা লেখা কখনো দেখাবে না।",
    "fx.zoom": "কাজের জায়গায় zoom",
    "fx.zoom.text": "যেখানে কাজ করছেন, ছবি সেখানে এগিয়ে যায়। শুধু video-তে।",
    "fx.sound": "Click-এর শব্দ",
    "fx.sound.text": "Video-তে হালকা click-এর শব্দ যোগ হয়।",

    "app.title": "সহজে খুঁজে পাবেন,<br />চোখেও আরাম",
    "app.light": "Light",
    "app.dark": "Dark",
    "app.recent": "আগের সব এক জায়গায়",
    "app.recent.text": "সব screenshot, video আর GIF থাকে Recent page-এ। সেখান থেকেই খুলুন, copy করুন বা folder দেখুন।",
    "app.simple": "শুরুতে শুধু দরকারিটুকু",
    "app.simple.text": "বেশিরভাগ মানুষের যা লাগে, শুরুতে শুধু তাই থাকে। বাকিটা একটা switch-এই।",
    "app.tray": "ঘড়ির পাশেই থাকে",
    "app.tray.text": "ঘড়ির পাশের icon-এ click করলেই panel খোলে। সব shortcut সেখানেই লেখা।",

    "vid.title": "১৫ মিনিটে<br />সবটা দেখে নিন",
    "vid.lead": "প্রথম screenshot থেকে video record করা পর্যন্ত, পুরোটা।",

    "next.title": "Open source,<br />আরও আসছে",
    "next.lead": "সামনে এগুলো করার পরিকল্পনা আছে। আপনার idea বা code দিয়েও সাহায্য করতে পারেন।",
    "next.hide": "Record করার সময় তথ্য লুকানো",
    "next.hide.text": "Account number video-তে ঢাকা থাকবে, আপনি ঠিকই দেখবেন।",
    "next.logo": "সব capture-এ আপনার logo",
    "next.logo.text": "কোনায় logo বা এক লাইন লেখা, পরে edit করা লাগবে না।",
    "next.cam": "Video-তে webcam",
    "next.cam.text": "Screen record-এর সময় কোনায় আপনার মুখ।",
    "next.mac": "Mac-এর জন্য OurSnip",
    "next.mac.text": "একই app, macOS-এ।",
    "next.link": "GitHub-এ code দেখুন, ভালো লাগলে star দিন",

    "faq.title": "যা জানা দরকার",
    "faq.free": "আসলেই ফ্রি?",
    "faq.free.a": "হ্যাঁ। Account লাগে না, watermark নেই, trial-ও না। OurSnip GPL-3.0 license-এ open source, তাই code যে কেউ দেখতে পারে।",
    "faq.safe": "Windows warning দেয় কেন?",
    "faq.safe.a": "Installer নতুন, এখনো code-signed না। এমন সব app-এই Windows warning দেয়। শুধু এই page বা GitHub থেকে download করুন। এরপর কী করবেন, নিচের download button-এর নিচে লেখা আছে।",
    "faq.data": "আমার screenshot কি online-এ চলে যায়?",
    "faq.data.a": "না। সব আপনার PC-তেই থাকে। App online-এ যায় update আছে কি না দেখতে। আর ছবি পাঠায় শুধু আপনি Upload বা Search similar images চাপলে।",
    "faq.prtsc": "PrtSc চাপলে Snipping Tool খোলে, কী করব?",
    "faq.prtsc.a": "Windows 11-এ Settings, Accessibility, Keyboard-এ গিয়ে “Use the Print screen key to open screen capture” বন্ধ করুন। তারপর OurSnip আবার চালু করুন। চাইলে OurSnip-এ অন্য key-ও দিতে পারেন।",
    "faq.pc": "কোন computer-এ চলবে?",
    "faq.pc.a": "Windows 10 আর 11, 64-bit। Installer প্রায় 1.5 MB। Mac version-এর পরিকল্পনা আছে।",

    "cta.title": "Screen তৈরি,<br />আপনি তৈরি?",
    "cta.help": "Edge বা Windows আটকে দিচ্ছে?",
    "cta.why":
      'OurSnip নতুন, এখনো code-signing certificate নেই। তাই Edge আর Windows warning দেয়। <a href="https://github.com/Rakibul-Hashan/oursnip" rel="noopener">GitHub</a>-এ যে file আছে, এটা সেটাই। Code-ও সেখানে সবার জন্য খোলা।',
    "cta.edge":
      "<strong>Edge-এ:</strong> downloads খুলে file-এর পাশের <strong>&hellip;</strong> চাপুন, <strong>Keep</strong> দিন, তারপর <strong>Show more</strong> আর <strong>Keep anyway</strong>।",
    "cta.run":
      "<strong>চালানোর সময়:</strong> “Windows protected your PC” দেখালে <strong>More info</strong>, তারপর <strong>Run anyway</strong> চাপুন।",

    "foot.line": "একটা key চাপুন। যা খুশি snip করুন।",
    "foot.product": "OurSnip",
    "foot.help": "সাহায্য",
    "foot.made": "বানিয়েছেন",

    // Used by app.js
    "dl.note": "Windows 10 আর 11-এর জন্য। Account লাগে না।",
    "dl.noteMac": "এখন শুধু Windows-এ চলে। Mac version-ও আসবে।",
    "dl.noteMobile": "OurSnip চলে Windows PC-তে। Install করতে এই page computer-এ খুলুন।",
    "dl.started": "Download শুরু হয়েছে",
    "dl.alt": "শুরু হয়নি? Release page থেকে নিন",
    "dl.step1": "Downloads থেকে <b>OurSnip-Setup-x64.exe</b> খুলুন।",
    "dl.step2": "“Windows protected your PC” দেখালে <b>More info → Run anyway</b> চাপুন।",
    "dl.step3": "<b>PrtSc</b> চেপে প্রথম snip নিন।",
  };

  const params = new URLSearchParams(location.search);

  const saved = () => {
    try {
      return localStorage.getItem(KEY);
    } catch {
      return null;
    }
  };

  const detect = () => {
    const languages = navigator.languages?.length ? navigator.languages : [navigator.language || ""];
    if (languages.some((l) => /^bn\b/i.test(l))) return "bn";
    try {
      const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
      return zone === "Asia/Dhaka" || zone === "Asia/Dacca" ? "bn" : "en";
    } catch {
      return "en";
    }
  };

  const lang = [params.get("lang"), saved()].find((l) => l === "bn" || l === "en") ?? detect();

  /** Text for scripts: the English is the fallback. */
  window.ourText = (key, english) => (lang === "bn" && BN[key]) || english;

  const button = document.querySelector("[data-lang-switch]");

  if (lang === "bn") {
    document.documentElement.lang = "bn";
    // Bangla fonts are fetched only for people who need them.
    const fonts = document.createElement("link");
    fonts.rel = "stylesheet";
    fonts.href = "https://fonts.googleapis.com/css2?family=Anek+Bangla:wght@500;700&family=Hind+Siliguri:wght@400;500;600&display=swap";
    document.head.append(fonts);

    for (const el of document.querySelectorAll("[data-i18n]")) {
      const text = BN[el.dataset.i18n];
      // The word joiner keeps endings such as "video-তে" on one line.
      if (text) el.innerHTML = text.replace(/-(?=[\u0980-\u09FF])/g, "-\u2060");
      else console.warn(`[OurSnip] No Bangla text for "${el.dataset.i18n}"`);
    }
    if (button) {
      button.textContent = "English";
      button.lang = "en";
    }
  }

  button?.addEventListener("click", () => {
    const next = lang === "bn" ? "en" : "bn";
    const url = new URL(location.href);
    try {
      localStorage.setItem(KEY, next);
      url.searchParams.delete("lang");
    } catch {
      url.searchParams.set("lang", next); // storage blocked: keep the choice in the address
    }
    // A fresh load keeps the split and animated headings simple.
    if (url.href === location.href) location.reload();
    else location.replace(url);
  });
})();
