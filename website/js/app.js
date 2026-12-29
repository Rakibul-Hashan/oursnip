/**
 * OurSnip website — all page behaviour in one plain script.
 *
 * Loaded as a normal <script> (not type="module") so the page also works when
 * index.html is opened straight from disk (file://), where browsers block
 * module files. Three.js is pulled from the CDN with a dynamic import().
 *
 * Sections: 1) download buttons  2) Three.js hero scene  3) motion & interaction
 */
(async () => {
  "use strict";

  // Bangla text for visitors who get it (js/i18n.js); English otherwise.
  const t = window.ourText ?? ((_key, english) => english);

  const THREE_URL = "https://cdn.jsdelivr.net/npm/three@0.187.0/build/three.module.js";

  // ======================================================= 0) tutorial player
  // Opened from disk, YouTube refuses to embed, so there the link simply opens YouTube.
  document.querySelector("[data-video]")?.addEventListener("click", (e) => {
    if (!location.protocol.startsWith("http") || e.ctrlKey || e.metaKey || e.shiftKey) return;
    e.preventDefault();
    const link = e.currentTarget;
    const player = document.createElement("iframe");
    player.src = `https://www.youtube-nocookie.com/embed/${link.dataset.video}?autoplay=1&rel=0`;
    player.title = "OurSnip full tutorial";
    player.allow = "autoplay; encrypted-media; picture-in-picture; fullscreen";
    player.allowFullscreen = true;
    player.referrerPolicy = "strict-origin-when-cross-origin";
    link.replaceWith(player);
    player.focus();
  });

  // ===================================================== 1) download buttons


  /* ------------------------------------------------------------ configure here */
  const REPO = "Rakibul-Hashan/oursnip";

  const PLATFORMS = {
    windows: {
      label: "Download for Windows",
      asset: "OurSnip-Setup-x64.exe",
      // Older releases only had the versioned installer: match it as a fallback.
      match: /-setup\.exe$/i,
      note: t("dl.note", "For Windows 10 and 11. No account needed."),
      steps: [
        t("dl.step1", "Open <b>OurSnip-Setup-x64.exe</b> from your Downloads."),
        t("dl.step2", "If Windows shows “Windows protected your PC”, choose <b>More info → Run anyway</b>."),
        t("dl.step3", "Press <b>PrtSc</b> to take your first snip."),
      ],
    },
    // Set this when a Mac build exists. Nothing else on the page needs to change.
    mac: null,
    /*
    mac: {
      label: "Download for Mac",
      asset: "OurSnip-macOS.dmg",
      match: /\.dmg$/i,
      note: "For macOS 12 and later. Apple silicon and Intel.",
      steps: [
        "Open <b>OurSnip-macOS.dmg</b> and drag OurSnip into Applications.",
        "Open it, then allow <b>Screen Recording</b> when macOS asks.",
      ],
    },
    */
  };

  const RELEASES_PAGE = `https://github.com/${REPO}/releases/latest`;
  const API = `https://api.github.com/repos/${REPO}/releases/latest`;
  const CACHE_KEY = "oursnip:latest-release";
  const CACHE_MS = 5 * 60 * 1000;
  // Last answer that worked, kept across visits. Used when the GitHub API says no
  // (it allows 60 requests an hour per visitor IP) so the button still downloads.
  const LAST_GOOD_KEY = "oursnip:last-good-release";


  /* --------------------------------------------------------- platform sniffing */
  const detectPlatform = () => {
    const uaData = navigator.userAgentData;
    const ua = navigator.userAgent;
    const mobile = Boolean(uaData?.mobile) || /Android|iPhone|iPad|iPod|Mobile/i.test(ua);
    // iPadOS pretends to be a Mac; touch support gives it away.
    const iPad = /Macintosh/.test(ua) && navigator.maxTouchPoints > 1;
    if (mobile || iPad) return "mobile";
    const platform = (uaData?.platform || navigator.platform || ua).toLowerCase();
    if (platform.includes("win")) return "windows";
    if (platform.includes("mac")) return "mac";
    return "other";
  };

  /* ------------------------------------------------ release info (best effort) */
  const fetchRelease = async () => {
    try {
      const cached = JSON.parse(sessionStorage.getItem(CACHE_KEY) || "null");
      if (cached && Date.now() - cached.at < CACHE_MS) return cached.data;
    } catch {
      /* storage unavailable: just fetch */
    }
    try {
      const res = await fetch(API, { headers: { Accept: "application/vnd.github+json" } });
      if (!res.ok) throw new Error(`GitHub API answered ${res.status}`);
      const json = await res.json();
      const data = {
        version: String(json.tag_name || "").replace(/^v/, ""),
        assets: (json.assets || []).map((a) => ({ name: a.name, url: a.browser_download_url, size: a.size })),
      };
      try {
        sessionStorage.setItem(CACHE_KEY, JSON.stringify({ at: Date.now(), data }));
        if (data.assets.length) localStorage.setItem(LAST_GOOD_KEY, JSON.stringify(data));
      } catch {
        /* ignore */
      }
      return data;
    } catch (err) {
      console.warn("[OurSnip] Could not read the latest release:", err);
      const saved = (() => {
        try {
          return JSON.parse(localStorage.getItem(LAST_GOOD_KEY) || "null");
        } catch {
          return null;
        }
      })();
      if (saved) return saved; // versioned download links never expire
      throw err;
    }
  };

  const formatSize = (bytes) => (bytes >= 1048576 ? `${(bytes / 1048576).toFixed(1)} MB` : `${Math.round(bytes / 1024)} KB`);

  /* --------------------------------------------------------- after-click tips */
  const createHelper = () => {
    const el = document.createElement("div");
    el.className = "dl-help";
    el.setAttribute("role", "status");
    el.hidden = true;
    el.innerHTML = `
      <button class="dl-help__close" type="button" aria-label="Close">✕</button>
      <p class="dl-help__title">${t("dl.started", "Your download has started")}</p>
      <ol class="dl-help__steps"></ol>
      <a class="dl-help__alt" href="${RELEASES_PAGE}" rel="noopener">${t("dl.alt", "Didn’t start? Get it from the release page")}</a>`;
    document.body.append(el);
    el.querySelector(".dl-help__close").addEventListener("click", () => hide(el));
    document.addEventListener("keydown", (e) => e.key === "Escape" && hide(el));
    return el;
  };

  const show = (el, steps) => {
    el.querySelector(".dl-help__steps").innerHTML = steps.map((s) => `<li>${s}</li>`).join("");
    el.hidden = false;
    const gsap = window.gsap;
    if (gsap && !matchMedia("(prefers-reduced-motion: reduce)").matches) {
      gsap.fromTo(el, { y: 30, opacity: 0, scale: 0.96 }, { y: 0, opacity: 1, scale: 1, duration: 0.5, ease: "back.out(1.6)" });
    }
  };

  const hide = (el) => {
    if (el.hidden) return;
    const gsap = window.gsap;
    if (gsap) gsap.to(el, { y: 20, opacity: 0, duration: 0.25, onComplete: () => (el.hidden = true) });
    else el.hidden = true;
  };

  /* ---------------------------------------------------------------------- init */
  const initDownloads = () => {
    const buttons = [...document.querySelectorAll("[data-download]")];
    const metas = [...document.querySelectorAll("[data-download-meta]")];
    if (!buttons.length) return;

    const os = detectPlatform();
    // Mac visitors get the Mac build when it exists; everyone else gets Windows.
    const key = os === "mac" && PLATFORMS.mac ? "mac" : "windows";
    const target = PLATFORMS[key];

    let note = target.note;
    if (os === "mac" && !PLATFORMS.mac) note = t("dl.noteMac", "Windows only for now. A Mac version is on the way.");
    if (os === "mobile") note = t("dl.noteMobile", "OurSnip runs on Windows PCs. Open this page on your computer to install.");
    for (const m of metas) m.textContent = note;

    // Phones: the buttons stay plain links to the release page.
    if (os === "mobile") {
      buttons.forEach((b) => (b.href = RELEASES_PAGE));
      return;
    }

    /*
     * Resolve the real file from the latest release (fixed-name file first,
     * then the versioned installer). If GitHub's API is unavailable, use the
     * last release this browser saw, then the fixed-name direct link. The
     * release page is only used when the latest release has no installer.
     */
    const DIRECT = `https://github.com/${REPO}/releases/latest/download/${target.asset}`;
    const resolved = fetchRelease()
      .then((rel) => {
        const asset =
          rel.assets.find((a) => a.name === target.asset) || rel.assets.find((a) => target.match.test(a.name));
        if (!asset) {
          console.warn(`[OurSnip] Release v${rel.version} has no installer attached yet.`);
          return RELEASES_PAGE;
        }
        const extra = `Version ${rel.version}, ${formatSize(asset.size)}`;
        for (const m of metas) m.textContent = `${note} ${extra}.`;
        return asset.url;
      })
      // No answer and nothing saved: the fixed-name file on the latest release
      // (every release from v0.3.6 on carries OurSnip-Setup-x64.exe).
      .catch(() => DIRECT);

    let finalHref = null;
    resolved.then((href) => {
      finalHref = href;
      buttons.forEach((b) => (b.href = href));
    });

    const helper = createHelper();
    const timeout = (ms) => new Promise((r) => setTimeout(() => r(DIRECT), ms));

    for (const btn of buttons) {
      btn.addEventListener("click", async (e) => {
        // Not resolved yet (very fast click, slow network): wait briefly, then go.
        if (!finalHref) {
          e.preventDefault();
          const href = await Promise.race([resolved, timeout(3000)]);
          window.location.href = href;
          if (href !== RELEASES_PAGE) setTimeout(() => show(helper, target.steps), 350);
          return;
        }
        if (finalHref !== RELEASES_PAGE) setTimeout(() => show(helper, target.steps), 350);
      });
    }
  };

  // Download buttons work immediately, before anything else loads.
  initDownloads();

  // ================================================== 2) Three.js hero scene
  let THREE = null;
  try {
    THREE = await import(THREE_URL);
  } catch (err) {
    console.warn("3D scene skipped: Three.js could not be loaded", err);
  }


  const PALETTE = {
    sky: "#22b5ec",
    sea: "#0369a1",
    indigo: "#5b55f0",
    pink: "#ff3d7f",
    peach: "#ffb86b",
    ink: "#0e1726",
    line: "#e3edf5",
  };

  /** Card layouts in world units: [x, y, z, rotZ, scale, variant] */
  const LAYOUT_WIDE = [
    [5.8, 2.8, -1.0, 0.08, 1.15, 0],
    [7.4, -0.3, -3.2, -0.1, 1.0, 1],
    [4.6, -3.1, 0.6, -0.06, 0.95, 2],
    [6.6, 3.6, -5.5, 0.12, 1.1, 3],
    [8.6, -3.4, -2.0, 0.05, 0.85, 4],
    [2.8, 5.0, -6.5, -0.12, 1.0, 5],
    [-10.5, -6.2, -7.5, 0.1, 1.0, 1],
    [10.5, 1.4, -8.0, -0.04, 1.2, 2],
    [-3.5, 4.6, -9.0, 0.06, 1.1, 0],
  ];

  const LAYOUT_NARROW = [
    [1.6, 4.4, -2.5, 0.08, 0.9, 0],
    [-1.8, 5.6, -5.0, -0.1, 0.9, 3],
    [2.2, -4.8, -2.0, -0.06, 0.85, 2],
    [-2.4, -5.6, -5.5, 0.1, 0.9, 1],
  ];

  const roundRect = (ctx, x, y, w, h, r) => {
    ctx.beginPath();
    ctx.roundRect(x, y, w, h, r);
  };

  /** Draw a small fake app window: each variant looks like a different screen. */
  const makeTexture = (variant) => {
    const W = 512;
    const H = 352;
    const c = document.createElement("canvas");
    c.width = W;
    c.height = H;
    const g = c.getContext("2d");

    roundRect(g, 0, 0, W, H, 28);
    g.fillStyle = "#ffffff";
    g.fill();
    g.save();
    g.clip();

    // title bar
    g.fillStyle = "#f4f8fb";
    g.fillRect(0, 0, W, 44);
    ["#ff6b6b", "#ffd166", "#4cd97b"].forEach((col, i) => {
      g.beginPath();
      g.arc(26 + i * 22, 22, 7, 0, Math.PI * 2);
      g.fillStyle = col;
      g.fill();
    });

    const lines = (x, y, n, w, color) => {
      g.fillStyle = color;
      for (let i = 0; i < n; i++) {
        roundRect(g, x, y + i * 26, w * (0.55 + ((i * 37) % 40) / 100), 12, 6);
        g.fill();
      }
    };

    switch (variant) {
      case 0: {
        // chart
        const bars = [0.45, 0.7, 0.55, 0.9, 0.65, 0.8];
        bars.forEach((v, i) => {
          const grad = g.createLinearGradient(0, 300, 0, 300 - 220 * v);
          grad.addColorStop(0, PALETTE.indigo);
          grad.addColorStop(1, PALETTE.sky);
          g.fillStyle = grad;
          roundRect(g, 40 + i * 74, 310 - 230 * v, 46, 230 * v, 8);
          g.fill();
        });
        break;
      }
      case 1: {
        // document
        lines(36, 78, 9, 440, PALETTE.line);
        g.fillStyle = "rgba(255, 228, 0, 0.55)";
        g.fillRect(32, 126, 300, 18);
        break;
      }
      case 2: {
        // photo + caption
        const grad = g.createLinearGradient(0, 60, W, 260);
        grad.addColorStop(0, PALETTE.pink);
        grad.addColorStop(0.5, PALETTE.peach);
        grad.addColorStop(1, PALETTE.sky);
        g.fillStyle = grad;
        roundRect(g, 28, 64, W - 56, 190, 16);
        g.fill();
        lines(28, 276, 2, 400, PALETTE.line);
        break;
      }
      case 3: {
        // chat
        [
          [36, 74, 260, PALETTE.line],
          [216, 128, 260, PALETTE.sky],
          [36, 182, 220, PALETTE.line],
          [176, 236, 300, PALETTE.indigo],
        ].forEach(([x, y, w, col]) => {
          g.fillStyle = col;
          roundRect(g, x, y, w, 40, 20);
          g.fill();
        });
        break;
      }
      case 4: {
        // code
        g.fillStyle = PALETTE.ink;
        g.fillRect(0, 44, W, H);
        const cols = [PALETTE.sky, PALETTE.pink, "#8be9a8", PALETTE.peach];
        for (let i = 0; i < 9; i++) {
          g.fillStyle = cols[i % cols.length];
          roundRect(g, 36 + (i % 3) * 24, 74 + i * 28, 120 + ((i * 53) % 220), 11, 5);
          g.fill();
        }
        break;
      }
      default: {
        // settings list with toggles
        for (let i = 0; i < 5; i++) {
          g.fillStyle = PALETTE.line;
          roundRect(g, 36, 80 + i * 52, 250, 14, 7);
          g.fill();
          g.fillStyle = i % 2 ? "#d7e3ec" : PALETTE.sky;
          roundRect(g, 400, 72 + i * 52, 64, 30, 15);
          g.fill();
          g.fillStyle = "#fff";
          g.beginPath();
          g.arc(i % 2 ? 416 : 448, 87 + i * 52, 11, 0, Math.PI * 2);
          g.fill();
        }
      }
    }
    g.restore();

    // subtle selection marks on some cards: a red annotation box
    if (variant === 1 || variant === 2) {
      g.strokeStyle = "#ff3b30";
      g.lineWidth = 6;
      roundRect(g, variant === 1 ? 24 : 300, variant === 1 ? 116 : 90, variant === 1 ? 320 : 170, 40, 4);
      g.stroke();
    }

    const tex = new THREE.CanvasTexture(c);
    tex.colorSpace = THREE.SRGBColorSpace;
    tex.anisotropy = 4;
    return tex;
  };

  /** Soft drop shadow, shared by all cards. */
  const makeShadowTexture = () => {
    const c = document.createElement("canvas");
    c.width = c.height = 128;
    const g = c.getContext("2d");
    const grad = g.createRadialGradient(64, 64, 10, 64, 64, 64);
    grad.addColorStop(0, "rgba(14, 23, 38, 0.35)");
    grad.addColorStop(1, "rgba(14, 23, 38, 0)");
    g.fillStyle = grad;
    g.fillRect(0, 0, 128, 128);
    const tex = new THREE.CanvasTexture(c);
    tex.colorSpace = THREE.SRGBColorSpace;
    return tex;
  };

  /** Rounded-rectangle plane with UVs mapped 0..1 across its bounds. */
  const makeCardGeometry = (w, h, r) => {
    const s = new THREE.Shape();
    const x = -w / 2;
    const y = -h / 2;
    s.moveTo(x + r, y);
    s.lineTo(x + w - r, y);
    s.quadraticCurveTo(x + w, y, x + w, y + r);
    s.lineTo(x + w, y + h - r);
    s.quadraticCurveTo(x + w, y + h, x + w - r, y + h);
    s.lineTo(x + r, y + h);
    s.quadraticCurveTo(x, y + h, x, y + h - r);
    s.lineTo(x, y + r);
    s.quadraticCurveTo(x, y, x + r, y);
    const geo = new THREE.ShapeGeometry(s, 8);
    const pos = geo.attributes.position;
    const uv = geo.attributes.uv;
    for (let i = 0; i < pos.count; i++) {
      uv.setXY(i, (pos.getX(i) - x) / w, (pos.getY(i) - y) / h);
    }
    return geo;
  };

  const createScene = (canvas, { reduced = false } = {}) => {
    const renderer = new THREE.WebGLRenderer({ canvas, alpha: true, antialias: true, powerPreference: "high-performance" });
    renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 1.75));
    renderer.outputColorSpace = THREE.SRGBColorSpace;

    const scene = new THREE.Scene();
    const camera = new THREE.PerspectiveCamera(35, 1, 0.1, 100);
    camera.position.set(0, 0, 16);

    const world = new THREE.Group();
    scene.add(world);

    const narrow = window.matchMedia("(max-width: 760px)").matches;
    const layout = narrow ? LAYOUT_NARROW : LAYOUT_WIDE;
    const geo = makeCardGeometry(3.2, 2.2, 0.18);
    const shadowGeo = new THREE.PlaneGeometry(4.6, 3.6);
    const shadowTex = makeShadowTexture();
    const textures = new Map();

    const cards = layout.map(([x, y, z, rot, scale, variant], i) => {
      if (!textures.has(variant)) textures.set(variant, makeTexture(variant));
      const holder = new THREE.Group();
      const card = new THREE.Mesh(geo, new THREE.MeshBasicMaterial({ map: textures.get(variant), transparent: true }));
      const shadow = new THREE.Mesh(
        shadowGeo,
        new THREE.MeshBasicMaterial({ map: shadowTex, transparent: true, depthWrite: false }),
      );
      shadow.position.set(0.15, -0.35, -0.05);
      holder.add(shadow, card);
      holder.position.set(x, y, z);
      holder.rotation.z = rot;
      holder.scale.setScalar(scale);
      world.add(holder);
      return {
        holder,
        base: new THREE.Vector3(x, y, z),
        rot,
        phase: i * 1.37,
        speed: 0.35 + (i % 4) * 0.08,
        // direction cards fly toward as the visitor scrolls past the hero
        spread: new THREE.Vector3(Math.sign(x || 1) * (1.5 + (i % 3)), (y > 0 ? 1 : -1) * 2, 3 + (i % 4)),
        materials: [card.material, shadow.material],
      };
    });

    const pointer = { x: 0, y: 0, tx: 0, ty: 0 };
    let progress = 0;
    let running = false;
    let raf = 0;
    const clock = new THREE.Clock();

    const resize = () => {
      const { clientWidth: w, clientHeight: h } = canvas;
      if (!w || !h) return;
      renderer.setSize(w, h, false);
      camera.aspect = w / h;
      // keep the composition similar on tall screens
      camera.position.z = camera.aspect < 1 ? 22 : 16;
      camera.updateProjectionMatrix();
    };

    const render = () => {
      const t = clock.getElapsedTime();
      pointer.x += (pointer.tx - pointer.x) * 0.05;
      pointer.y += (pointer.ty - pointer.y) * 0.05;
      world.rotation.y = pointer.x * 0.12;
      world.rotation.x = -pointer.y * 0.08;
      camera.position.x = pointer.x * 0.6;
      camera.position.y = -pointer.y * 0.4;
      camera.lookAt(0, 0, 0);

      const fade = 1 - progress * 0.9;
      for (const c of cards) {
        const bob = reduced ? 0 : Math.sin(t * c.speed + c.phase) * 0.22;
        c.holder.position.set(
          c.base.x + c.spread.x * progress,
          c.base.y + bob + c.spread.y * progress,
          c.base.z + c.spread.z * progress,
        );
        c.holder.rotation.z = c.rot + (reduced ? 0 : Math.sin(t * c.speed * 0.7 + c.phase) * 0.04) + progress * c.rot * 4;
        c.holder.rotation.x = reduced ? 0 : Math.cos(t * c.speed * 0.5 + c.phase) * 0.08;
        for (const m of c.materials) m.opacity = fade;
      }
      renderer.render(scene, camera);
    };

    const loop = () => {
      render();
      raf = requestAnimationFrame(loop);
    };

    const start = () => {
      if (running) return;
      running = true;
      if (reduced) {
        render(); // one still frame
        return;
      }
      clock.start();
      loop();
    };

    const stop = () => {
      running = false;
      cancelAnimationFrame(raf);
    };

    resize();
    window.addEventListener("resize", () => {
      resize();
      if (!running || reduced) render();
    });

    return {
      start,
      stop,
      /** -1..1 pointer position over the hero */
      setPointer: (x, y) => {
        pointer.tx = x;
        pointer.ty = y;
      },
      /** 0..1 how far the hero has scrolled away */
      setProgress: (p) => {
        progress = p;
        if (reduced) render();
      },
    };
  };

  // ============================================== 3) motion & interaction


  const { gsap, ScrollTrigger, SplitText } = window;
  gsap.registerPlugin(ScrollTrigger, SplitText);

  // One motion system: shared durations and easings.
  const EASE_OUT = "power4.out";
  const EASE_IO = "power2.inOut";
  const D_FAST = 0.35;
  const D = 0.8;
  const D_SLOW = 1.2;

  const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const finePointer = window.matchMedia("(pointer: fine)").matches;
  const $ = (sel, root = document) => root.querySelector(sel);
  const $$ = (sel, root = document) => [...root.querySelectorAll(sel)];

  $("[data-year]").textContent = String(new Date().getFullYear());

  /* ------------------------------------------------------------ smooth scroll */
  if (!reduced && window.Lenis) {
    const lenis = new window.Lenis({ lerp: 0.1, anchors: { offset: -80 } });
    lenis.on("scroll", ScrollTrigger.update);
    gsap.ticker.add((time) => lenis.raf(time * 1000));
    gsap.ticker.lagSmoothing(0);
  }

  /* --------------------------------------------------- nav hides on scroll down */
  const nav = $("[data-nav]");
  ScrollTrigger.create({
    start: 0,
    end: "max",
    onUpdate: (self) => nav.classList.toggle("is-hidden", self.direction === 1 && self.scroll() > 240),
  });

  /* ------------------------------------------------------------ Three.js hero */
  const hero = $("[data-hero]");
  // Three.js may fail to load (offline, blocked CDN): the page works without it.
  const scene = THREE
    ? createScene($("[data-scene]"), { reduced })
    : { start() {}, stop() {}, setPointer() {}, setProgress() {} };

  new IntersectionObserver(([entry]) => (entry.isIntersecting ? scene.start() : scene.stop())).observe(hero);
  document.addEventListener("visibilitychange", () => (document.hidden ? scene.stop() : scene.start()));

  ScrollTrigger.create({
    trigger: hero,
    start: "top top",
    end: "bottom top",
    scrub: true,
    onUpdate: (self) => scene.setProgress(self.progress),
  });

  /* ------------------------------------------------------------ the "snip" */
  const snip = (() => {
    const svg = $("[data-snip]");
    const hole = $("[data-snip-hole]");
    const dim = $("[data-snip-dim]");
    const edge = $("[data-snip-edge]");
    const ants = $("[data-snip-ants]");
    const handles = $("[data-snip-handles]");
    const arrow = $("[data-snip-arrow]");
    const size = $("[data-snip-size]");
    const toast = $("[data-snip-toast]");
    const NS = "http://www.w3.org/2000/svg";
    const HANDLE = 8;

    const handleEls = Array.from({ length: 8 }, () => {
      const r = document.createElementNS(NS, "rect");
      r.setAttribute("class", "snip__handle");
      r.setAttribute("width", HANDLE);
      r.setAttribute("height", HANDLE);
      handles.append(r);
      return r;
    });

    const setAttrs = (el, x, y, w, h) => {
      el.setAttribute("x", x);
      el.setAttribute("y", y);
      el.setAttribute("width", Math.max(0, w));
      el.setAttribute("height", Math.max(0, h));
    };

    /** Draw the selection box (hero coordinates, CSS px). */
    const draw = ({ x, y, w, h }) => {
      for (const el of [hole, edge, ants]) setAttrs(el, x, y, w, h);
      const pts = [
        [x, y], [x + w / 2, y], [x + w, y], [x + w, y + h / 2],
        [x + w, y + h], [x + w / 2, y + h], [x, y + h], [x, y + h / 2],
      ];
      pts.forEach(([px, py], i) => {
        handleEls[i].setAttribute("x", px - HANDLE / 2);
        handleEls[i].setAttribute("y", py - HANDLE / 2);
      });
      // Size label in device pixels, like the real app shows.
      const dpr = window.devicePixelRatio || 1;
      size.textContent = `${Math.round(w * dpr)} × ${Math.round(h * dpr)}`;
      const above = y - 28 > 70;
      gsap.set(size, { x, y: above ? y - 28 : y + 6 });
    };

    const show = (on, duration = D_FAST) =>
      gsap.to([edge, ants, handles, size], { opacity: on ? 1 : 0, duration, overwrite: true });

    const setDim = (amount, duration = D_FAST) => gsap.to(dim, { opacity: amount, duration, overwrite: true });

    const popToast = (x, y, text = "Copied to clipboard") => {
      toast.textContent = text;
      gsap.set(toast, { x, y });
      gsap.fromTo(
        toast,
        { opacity: 0, scale: 0.9, yPercent: 30 },
        { opacity: 1, scale: 1, yPercent: 0, duration: D_FAST, ease: "back.out(2)", overwrite: true },
      );
      gsap.to(toast, { opacity: 0, duration: D_FAST, delay: 1.8 });
    };

    /** Curved annotation arrow from (x1,y1) to (x2,y2) bending through (mx,my). */
    const drawArrow = (x1, y1, x2, y2, mx = x1, my = y2, delay = 0) => {
      const ang = Math.atan2(y2 - my, x2 - mx);
      const L = 18;
      const head = (a) => `${x2 - L * Math.cos(ang + a)} ${y2 - L * Math.sin(ang + a)}`;
      arrow.setAttribute("d", `M${x1} ${y1} Q${mx} ${my} ${x2} ${y2} M${head(0.5)} L${x2} ${y2} L${head(-0.5)}`);
      const len = arrow.getTotalLength() + 60;
      gsap.fromTo(
        arrow,
        { strokeDasharray: len, strokeDashoffset: len, opacity: 1 },
        { strokeDashoffset: 0, duration: D, ease: EASE_IO, delay },
      );
    };

    const hideArrow = () => gsap.to(arrow, { opacity: 0, duration: D_FAST, overwrite: true });

    gsap.set([edge, ants, handles, size, arrow], { opacity: 0 });
    return { svg, draw, show, setDim, popToast, drawArrow, hideArrow };
  })();

  /** Rect of an element relative to the hero. */
  const heroRect = (el, pad = 0) => {
    const h = hero.getBoundingClientRect();
    const r = el.getBoundingClientRect();
    return { x: r.left - h.left - pad, y: r.top - h.top - pad, w: r.width + pad * 2, h: r.height + pad * 2 };
  };

  /* ------------------------------------------------------------ hero intro */
  /** Selection around the headline, kept clear of the paragraph below it. */
  const titleRect = () => {
    const r = heroRect($("[data-hero-title]"), 16);
    const sub = heroRect($(".hero__sub", hero));
    r.h = Math.min(r.h, sub.y - r.y - 10);
    return r;
  };

  const intro = () => {
    const title = $("[data-hero-title]");
    const reveals = $$("[data-reveal]", hero);
    const cta = $(".hero__actions .btn", hero);
    const hint = $("[data-hint]");

    if (reduced) {
      const r = titleRect();
      snip.draw(r);
      snip.show(true, 0);
      return;
    }

    const split = new SplitText(title, { type: "lines", mask: "lines" });
    const tl = gsap.timeline({ defaults: { ease: EASE_OUT } });

    tl.from(split.lines, { yPercent: 110, duration: D_SLOW, stagger: 0.12 })
      .from(reveals, { y: 24, opacity: 0, duration: D, stagger: 0.08 }, "-=0.8")
      // The page "takes a screenshot of itself": dim, then select the headline.
      .add(() => snip.setDim(1, 0.4), "+=0.15")
      .add(() => {
        const target = titleRect();
        const box = { x: target.x, y: target.y, w: 0, h: 0 };
        snip.show(true);
        gsap.to(box, {
          w: target.w,
          h: target.h,
          duration: 0.9,
          ease: "power3.inOut",
          onUpdate: () => snip.draw(box),
        });
      })
      .add(() => {
        // From under the selection, down the clear space right of the paragraph,
        // into the button. Skipped where there is no clear space (phones).
        const t = titleRect();
        const c = heroRect(cta);
        const sub = heroRect($(".hero__sub", hero));
        const sx = sub.x + sub.w + 48;
        if (sx > t.x + t.w - 20) return;
        snip.drawArrow(sx, t.y + t.h + 10, c.x + c.w + 14, c.y + c.h / 2, sx, c.y + c.h / 2);
      }, "+=1.0")
      .add(() => {
        const t = titleRect();
        snip.popToast(t.x + t.w - 190, t.y - 52);
      }, "+=0.5")
      .add(() => snip.setDim(0, 0.6), "+=1.2")
      .to(hint, { opacity: 1, y: -4, duration: D }, "<")
      .eventCallback("onComplete", () => split.revert());
  };

  /* ---------------------------------------------- drag to snip on the hero */
  const enableHeroSnip = () => {
    const readout = $("[data-cursor-read]");
    let start = null;

    const local = (e) => {
      const r = hero.getBoundingClientRect();
      return { x: e.clientX - r.left, y: e.clientY - r.top };
    };

    hero.addEventListener("pointermove", (e) => {
      const p = local(e);
      const r = hero.getBoundingClientRect();
      scene.setPointer((p.x / r.width) * 2 - 1, (p.y / r.height) * 2 - 1);

      if (finePointer && !start) {
        const dpr = window.devicePixelRatio || 1;
        readout.textContent = `x ${Math.round(p.x * dpr)}  y ${Math.round(p.y * dpr)}`;
        gsap.set(readout, { x: p.x + 16, y: p.y + 18, opacity: 1 });
      }
      if (start) {
        const rect = {
          x: Math.min(start.x, p.x),
          y: Math.min(start.y, p.y),
          w: Math.abs(p.x - start.x),
          h: Math.abs(p.y - start.y),
        };
        snip.draw(rect);
      }
    });

    hero.addEventListener("pointerleave", () => gsap.to(readout, { opacity: 0, duration: 0.2 }));

    hero.addEventListener("pointerdown", (e) => {
      if (e.button !== 0 || e.target.closest("a, button")) return;
      if (e.pointerType === "touch") return; // keep vertical scrolling on phones
      e.preventDefault();
      start = local(e);
      gsap.to(readout, { opacity: 0, duration: 0.15 });
      gsap.to("[data-hint]", { opacity: 0, duration: D_FAST });
      snip.hideArrow();
      snip.setDim(1, 0.2);
      snip.draw({ ...start, w: 0, h: 0 });
      snip.show(true, 0.1);
      hero.setPointerCapture(e.pointerId);
    });

    const finish = (e) => {
      if (!start) return;
      const p = local(e);
      const w = Math.abs(p.x - start.x);
      const h = Math.abs(p.y - start.y);
      const x = Math.min(start.x, p.x);
      const y = Math.min(start.y, p.y);
      start = null;
      if (w < 12 || h < 12) {
        snip.show(false);
        snip.setDim(0);
        return;
      }
      snip.popToast(x, Math.max(70, y - 48));
      gsap.delayedCall(1.4, () => snip.setDim(0, 0.6));
    };

    hero.addEventListener("pointerup", finish);
    hero.addEventListener("pointercancel", finish);
  };

  /* --------------------------------------------- section headings & leads */
  const revealSections = () => {
    if (reduced) return;

    $$("[data-split]").forEach((el) => {
      const split = new SplitText(el, { type: "lines", mask: "lines" });
      gsap.from(split.lines, {
        yPercent: 110,
        duration: D_SLOW,
        ease: EASE_OUT,
        stagger: 0.1,
        scrollTrigger: { trigger: el, start: "top 85%", end: "bottom 20%", toggleActions: "play none none none" },
        onComplete: () => split.revert(),
      });
    });

    ScrollTrigger.batch("main [data-reveal]", {
      start: "top 90%",
      onEnter: (batch) => gsap.from(batch, { y: 20, opacity: 0, duration: D, ease: EASE_OUT, stagger: 0.08 }),
    });
  };

  /* -------------------------------------------------- infinite card strip */
  const marquee = () => {
    const box = $("[data-marquee]");
    const track = $("[data-marquee-track]");
    // Clone once so the strip can loop seamlessly at -50%.
    [...track.children].forEach((li) => {
      const clone = li.cloneNode(true);
      clone.setAttribute("aria-hidden", "true");
      track.append(clone);
    });

    if (reduced) {
      box.style.overflowX = "auto";
      return;
    }

    const loop = gsap.to(track, { xPercent: -50, duration: 48, ease: "none", repeat: -1 });

    // Speed = base (1, or slow on hover) + a boost from scroll velocity that decays.
    let base = 1;
    let boost = 0;
    let speed = 1;
    let direction = 1;

    box.addEventListener("pointerenter", () => (base = 0.15));
    box.addEventListener("pointerleave", () => (base = 1));

    ScrollTrigger.create({
      trigger: box,
      start: "top bottom",
      end: "bottom top",
      onUpdate: (self) => {
        boost = Math.min(7, Math.abs(self.getVelocity()) / 250);
        direction = self.direction;
      },
    });

    gsap.ticker.add(() => {
      boost *= 0.93;
      const target = (base + boost) * direction;
      speed += (target - speed) * 0.08;
      loop.timeScale(speed);
    });

    // Little loops inside the cards.
    $$(".demo-annotate", track).forEach((demo) => {
      const tl = gsap.timeline({ repeat: -1, repeatDelay: 0.8 });
      const arrowPaths = $$(".demo-arrow path", demo);
      arrowPaths.forEach((p) => {
        const len = p.getTotalLength();
        gsap.set(p, { strokeDasharray: len, strokeDashoffset: len });
      });
      tl.fromTo($(".demo-box", demo), { scaleX: 0 }, { scaleX: 1, duration: 0.6, ease: "power3.out" })
        .to(arrowPaths, { strokeDashoffset: 0, duration: 0.6, ease: EASE_IO, stagger: 0.25 }, "+=0.1")
        .to([$(".demo-box", demo), ...arrowPaths], { opacity: 0, duration: 0.4 }, "+=1.6")
        .set($(".demo-box", demo), { opacity: 1, scaleX: 0 })
        .set(arrowPaths, { opacity: 1, strokeDashoffset: (i, el) => el.getTotalLength() });
    });

    $$(".demo-rec time", track).forEach((time) => {
      let s = 0;
      gsap.to({}, {
        duration: 1,
        repeat: -1,
        onRepeat: () => {
          s = (s + 1) % 60;
          time.textContent = `00:${String(s).padStart(2, "0")}`;
        },
      });
    });
  };

  /* ------------------------------------------------ "four ways" tabs */
  const waysTabs = () => {
    const tabs = $$("[role=tab]");
    const select = (tab, focus = false) => {
      tabs.forEach((other) => {
        const on = other === tab;
        other.setAttribute("aria-selected", String(on));
        other.tabIndex = on ? 0 : -1;
        document.getElementById(other.getAttribute("aria-controls")).hidden = !on;
      });
      if (focus) tab.focus();
      if (!reduced) {
        const panel = document.getElementById(tab.getAttribute("aria-controls"));
        gsap.fromTo($(".ways__shot", panel), { y: 18, opacity: 0 }, { y: 0, opacity: 1, duration: 0.5, ease: EASE_OUT });
      }
      ScrollTrigger.refresh(); // panels differ in height on phones
    };
    tabs.forEach((tab, i) => {
      tab.addEventListener("click", () => select(tab));
      tab.addEventListener("keydown", (e) => {
        const to = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: tabs.length - 1 }[e.key];
        if (to === undefined) return;
        e.preventDefault();
        select(tabs[(to + tabs.length) % tabs.length], true);
      });
    });
  };

  /* ------------------------------------ mouse, keys, zoom and sound demo */
  const effectsDemo = () => {
    const stage = $("[data-fx-stage]");
    const world = $("[data-fx-world]");
    const pointer = $("[data-fx-pointer]");
    const ring = $("[data-fx-ring]");
    const keys = $("[data-fx-keys]");
    const sound = $("[data-fx-sound]");
    const items = $$("[data-fx]");
    const order = items.map((el) => el.dataset.fx);
    // Places in the picture, in percent: a card, then the tall bar.
    const FROM = { left: "34%", top: "72%" };
    const TARGET = { left: "63%", top: "46%" };

    const mark = (name) => {
      stage.dataset.show = name;
      items.forEach((el) => el.setAttribute("aria-pressed", String(el.dataset.fx === name)));
    };

    if (reduced) {
      gsap.set(pointer, TARGET);
      items.forEach((el) => el.addEventListener("click", () => mark(el.dataset.fx)));
      return;
    }

    let visible = false;
    let tl = null;

    const play = (name) => {
      tl?.kill();
      mark(name);
      gsap.set(world, { scale: 1 });
      gsap.set([keys, sound], { opacity: 0, y: 12 });
      gsap.set(ring, { scale: 0.2, opacity: 0 });
      gsap.set(pointer, { ...FROM, scale: 1 });

      const click = (at) => {
        tl.to(pointer, { scale: 0.86, duration: 0.1, yoyo: true, repeat: 1 }, at);
        if (name !== "keys") tl.fromTo(ring, { scale: 0.2, opacity: 1 }, { scale: 1.5, opacity: 0, duration: 0.7, ease: "power2.out" }, at);
      };

      tl = gsap.timeline({ paused: !visible, onComplete: () => play(order[(order.indexOf(name) + 1) % order.length]) });
      tl.to(pointer, { ...TARGET, duration: 1.1, ease: EASE_IO }, 0.3);
      click(1.5);
      if (name === "mouse") click(2.4);
      if (name === "keys") tl.to(keys, { opacity: 1, y: 0, duration: 0.3 }, 1.6);
      if (name === "zoom") tl.to(world, { scale: 1.8, duration: 1, ease: EASE_IO }, 1.6);
      if (name === "sound") {
        tl.to(sound, { opacity: 1, y: 0, duration: 0.2 }, 1.5).fromTo(
          sound.children,
          { scaleY: 0.2 },
          { scaleY: 1, duration: 0.16, stagger: 0.05, yoyo: true, repeat: 5 },
          1.5,
        );
      }
      tl.to({}, { duration: 1.6 });
      if (name === "zoom") tl.to(world, { scale: 1, duration: 0.8, ease: EASE_IO });
    };

    play(order[0]);
    items.forEach((el) => el.addEventListener("click", () => play(el.dataset.fx)));
    new IntersectionObserver(([entry]) => {
      visible = entry.isIntersecting;
      tl.paused(!visible);
    }).observe(stage);
  };

  /* ------------------------------------------------ light / dark app window */
  const appTheme = () => {
    const stage = $("[data-app-stage]");
    const picks = $$("[data-theme-pick]");
    const images = $$("img", stage);
    picks.forEach((btn) =>
      btn.addEventListener("click", () => {
        const theme = btn.dataset.themePick;
        stage.dataset.theme = theme;
        picks.forEach((p) => p.setAttribute("aria-pressed", String(p === btn)));
        images.forEach((img) => (img.src = img.dataset[theme]));
      }),
    );
  };

  /* ------------------------------------------------------- magnetic buttons */
  const magnetic = () => {
    if (reduced || !finePointer) return;
    $$("[data-magnetic]").forEach((btn) => {
      const xTo = gsap.quickTo(btn, "x", { duration: 0.5, ease: "power3.out" });
      const yTo = gsap.quickTo(btn, "y", { duration: 0.5, ease: "power3.out" });
      btn.addEventListener("pointermove", (e) => {
        const r = btn.getBoundingClientRect();
        xTo((e.clientX - (r.left + r.width / 2)) * 0.25);
        yTo((e.clientY - (r.top + r.height / 2)) * 0.35);
      });
      btn.addEventListener("pointerleave", () => {
        xTo(0);
        yTo(0);
      });
    });
  };

  /* ------------------------------------------------------------- CTA card */
  const ctaCard = () => {
    if (reduced) return;
    gsap.fromTo(
      "[data-cta]",
      { scale: 0.92, borderRadius: 64 },
      {
        scale: 1,
        borderRadius: 32,
        ease: "none",
        scrollTrigger: { trigger: "[data-cta]", start: "top bottom", end: "top 40%", scrub: 1 },
      },
    );
  };

  /* ---------------------------------------------------------------- boot */
  // Controls work even while the fonts are still loading.
  waysTabs();
  effectsDemo();
  appTheme();

  document.fonts.ready.then(() => {
    intro();
    enableHeroSnip();
    revealSections();
    marquee();
    magnetic();
    ctaCard();
    ScrollTrigger.refresh();
  });
})();
