// ClipMorph's website. Plain JavaScript, no libraries, no network requests except one check that the
// installer is on this server. Everything copied or typed here stays in memory in this tab.
{
  const $ = (id) => document.getElementById(id);
  const still = matchMedia("(prefers-reduced-motion: reduce)");
  const animate = (e, frames, options) => (still.matches || !e.animate ? { finished: Promise.resolve() } : e.animate(frames, options));
  const ease = "cubic-bezier(.2,.8,.2,1)";
  const icon = (name) => `<svg aria-hidden="true"><use href="#i-${name}"/></svg>`;
  const esc = (s) => s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);

  function toast(text) {
    const p = document.createElement("p");
    p.textContent = text;
    $("toasts").append(p);
    animate(p, [{ opacity: 0, transform: "translateY(10px)" }, { opacity: 1, transform: "none" }], { duration: 200, easing: ease });
    while ($("toasts").children.length > 1) $("toasts").firstChild.remove();
    setTimeout(() => p.remove(), 3400);
  }

  let ownCopy = false;
  async function toClipboard(text) {
    ownCopy = true;
    try {
      if (navigator.clipboard) { await navigator.clipboard.writeText(text); return true; }
      throw new Error();
    } catch {
      const t = document.createElement("textarea");
      t.value = text;
      t.style.cssText = "position:fixed;opacity:0";
      document.body.append(t);
      t.select();
      const ok = document.execCommand("copy");
      t.remove();
      return ok;
    } finally {
      ownCopy = false;
    }
  }

  // ---- What is it? A small version of the app's rules.
  const SECRETS = [
    ["Private key", /-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?(?:-----END [A-Z ]*PRIVATE KEY-----|$)/g, 0],
    ["Password in a link", /\b[a-z][a-z0-9+.-]*:\/\/[^\s:/@]+:([^\s@/]+)@/gi, 1],
    ["Access key", /\b(?:sk|pk|rk)_(?:live|test)_[A-Za-z0-9]{8,}|\bgh[pousr]_[A-Za-z0-9]{16,}|\bAKIA[A-Z0-9]{12,}|\bsk-[A-Za-z0-9_-]{10,}/g, 0],
    ["Password or key", /\b[\w-]*(?:password|passwd|pwd|secret|token|api[_-]?key|_key)\s*[=:]\s*["']?([^\s"']{4,})/gi, 1],
    ["Card number", /\b(?:\d[ -]?){12,18}\d\b/g, 0],
  ];
  const luhn = (s) => {
    const d = s.replace(/\D/g, "");
    let sum = 0;
    for (let i = 0; i < d.length; i++) {
      let n = +d[d.length - 1 - i];
      if (i % 2 && (n *= 2) > 9) n -= 9;
      sum += n;
    }
    return sum % 10 === 0;
  };
  function inspect(text) {
    const found = new Set(), out = [...text];
    for (const [name, re, group] of SECRETS) {
      for (const m of text.matchAll(re)) {
        if (name === "Card number" && !luhn(m[0])) continue;
        const from = m.index + (group ? m[0].lastIndexOf(m[group]) : 0);
        const hidden = m[group];
        if (/^\*+$/.test(hidden)) continue;
        for (let i = from; i < from + hidden.length; i++) if (!/\s/.test(text[i])) out[i] = "*";
        found.add(name);
      }
    }
    // "Password or key" is the general rule; a specific name says more.
    if (found.size > 1) found.delete("Password or key");
    return { labels: [...found], masked: out.join("") };
  }
  function classify(text) {
    const t = text.trim();
    if (/^#(?:[0-9a-f]{3}|[0-9a-f]{6})$/i.test(t)) return { kind: "colour", title: t.toUpperCase(), note: "Colour", colour: t };
    if (/^(?:rgb|hsl)a?\([\d\s.,%/deg]+\)$/i.test(t)) return { kind: "colour", title: t, note: "Colour", colour: t };
    if (/^https?:\/\/\S+$/i.test(t)) {
      try { const u = new URL(t); return { kind: "link", title: u.host, note: u.pathname === "/" ? "Link" : u.pathname }; } catch { /* not a link after all */ }
    }
    const signs = [/[{};]\s*$/m, /\b(?:const|let|function|return|import|def|class|SELECT|FROM|WHERE)\b/, /=>|\(\)|::|<\/\w+>/, /^\s{2,}\S/m, /^\s*(?:git|npm|cargo|pip|docker|sudo|curl) \S/m].filter((r) => r.test(t)).length;
    if (signs >= 2 || /^\s*(?:git|npm|cargo|pip|docker|sudo|curl) \S/.test(t)) return { kind: "code", title: t.split("\n")[0].trim(), note: `Code, ${t.split("\n").length === 1 ? "1 line" : t.split("\n").length + " lines"}` };
    return { kind: "text", title: t.replace(/\s+/g, " ").slice(0, 140), note: "Text" };
  }

  // ---- The live vault
  const PICTURE = '<svg class="pic" viewBox="0 0 42 42" aria-hidden="true"><path fill="#F7F5EF" d="M0 0h42v42H0z"/><path fill="#2F4B7C" d="M0 0h42v13H0z"/><path fill="#F2A541" d="M4 18h16v19H4z"/><path fill="#D45D79" d="M23 18h15v19H23z"/></svg>';
  let nextId = 1, filter = "all";
  const clips = [];
  const add = (text, extra = {}) => {
    const same = clips.findIndex((c) => c.text === text && !c.held);
    if (same >= 0) { const [c] = clips.splice(same, 1); clips.unshift(c); return { clip: c, again: true }; }
    const { labels, masked } = inspect(text);
    const clip = { id: nextId++, text, pinned: false, ...classify(text), ...(labels.length && { held: true, masked, label: labels.join(", ") }), ...extra };
    clips.unshift(clip);
    if (clips.length > 60) clips.splice(clips.findLastIndex((c) => !c.pinned), 1);
    return { clip, again: false };
  };
  add("Harbour festival budget. Lighting. Stage crew.", { kind: "image", title: "Budget poster", note: "Image, 1100 × 640", words: "Harbour festival budget lighting stage crew" });
  add("SELECT venue, SUM(amount) AS total\nFROM costs\nWHERE year = 2026\nGROUP BY venue;");
  add("Book the harbour hall for the spring festival. Ask Priya about the lighting quote.").clip.pinned = true;
  add("Train to Mysuru leaves at 08:15, platform 2");

  const distance = (a, b) => {
    let row = Array.from({ length: b.length + 1 }, (_, i) => i);
    for (let i = 1; i <= a.length; i++) {
      const next = [i];
      for (let j = 1; j <= b.length; j++) next[j] = Math.min(next[j - 1] + 1, row[j] + 1, row[j - 1] + (a[i - 1] !== b[j - 1]));
      row = next;
    }
    return row[b.length];
  };
  function search(query) {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    const pool = clips.filter((c) => c.held || filter === "all" || c.kind === filter);
    if (!words.length) return { items: pool, near: false };
    const body = (c) => (c.held ? c.masked : `${c.text} ${c.words ?? ""} ${c.title}`).toLowerCase();
    const exact = pool.filter((c) => words.every((w) => body(c).includes(w)));
    if (exact.length) return { items: exact, near: false };
    const close = pool.filter((c) => words.every((w) => w.length > 3 && body(c).split(/[^\p{L}\p{N}]+/u).some((x) => distance(w, x) <= (w.length > 6 ? 2 : 1))));
    return { items: close, near: close.length > 0 };
  }
  const marked = (text, query) => {
    const w = query.trim().split(/\s+/)[0];
    const i = w ? text.toLowerCase().indexOf(w.toLowerCase()) : -1;
    return i < 0 ? esc(text) : `${esc(text.slice(0, i))}<mark>${esc(text.slice(i, i + w.length))}</mark>${esc(text.slice(i + w.length))}`;
  };
  const TILE = { link: icon("link"), code: icon("code"), text: icon("text"), image: PICTURE };
  const tile = (c) => (c.kind === "colour" && !c.held ? `<span class="tile" style="background:${esc(c.colour)}"></span>` : `<span class="tile">${c.held ? icon("shield") : TILE[c.kind]}</span>`);
  function row(c, query) {
    if (c.held) return `<li class="clip held" data-id="${c.id}">${tile(c)}<div><b>This looks like a secret</b><small>${esc(c.label)}. Not saved.</small></div><span></span><pre style="grid-column:1/-1">${esc(c.masked)}</pre><div class="choice"><button class="button" data-do="discard" type="button">Discard</button><button class="button teal" data-do="mask" type="button">Save masked copy</button></div></li>`;
    const name = esc(c.title);
    return `<li class="clip" data-id="${c.id}">${tile(c)}<div><b class="${c.kind === "code" ? "mono" : ""}">${marked(c.title, query)}</b><small>${esc(c.note)}</small></div><div class="tools"><button type="button" data-do="pin" aria-pressed="${c.pinned}" aria-label="Pin ${name}" title="Pin">${icon("pin")}</button><button type="button" data-do="copy" aria-label="Copy ${name}" title="Copy">${icon("copy")}</button><button type="button" data-do="delete" aria-label="Delete ${name}" title="Delete">${icon("trash")}</button></div></li>`;
  }
  const list = $("clips");
  /** Redraws the list and slides rows from where they were to where they are now. */
  function draw(freshId) {
    const before = new Map([...list.children].map((e) => [e.dataset.id, e.getBoundingClientRect().top]));
    const query = $("find").value;
    const { items, near } = search(query);
    const shown = query ? items : [...items].sort((a, b) => b.pinned - a.pinned || 0).sort((a, b) => (b.id === freshId) - (a.id === freshId));
    list.innerHTML = shown.map((c) => row(c, near ? "" : query)).join("") || `<li class="none">Nothing matches. Try fewer words, or show all clips.</li>`;
    $("count").textContent = `${items.length} ${items.length === 1 ? "clip" : "clips"}${near ? ". No exact matches; these are spelled similarly." : ""}`;
    for (const e of list.children) {
      const was = before.get(e.dataset.id);
      if (e.dataset.id === String(freshId)) {
        e.classList.add("fresh");
        animate(e, [{ opacity: 0, transform: "scale(.96)" }, { opacity: 1, transform: "none" }], { duration: 260, easing: ease });
        setTimeout(() => e.classList.remove("fresh"), 1600);
      } else if (was !== undefined) {
        const dy = was - e.getBoundingClientRect().top;
        if (dy) animate(e, [{ transform: `translateY(${dy}px)` }, { transform: "none" }], { duration: 280, easing: ease });
      }
    }
  }
  const KINDS = [["all", "All"], ["text", "Text"], ["code", "Code"], ["image", "Images"], ["link", "Links"], ["colour", "Colours"]];
  const pickers = (box, options, current, onPick) => {
    box.innerHTML = options.map(([v, label]) => `<button type="button" data-v="${esc(v)}" aria-pressed="${v === current}">${esc(label)}</button>`).join("");
    box.addEventListener("click", (e) => {
      const b = e.target.closest("button");
      if (!b) return;
      for (const x of box.children) x.setAttribute("aria-pressed", x === b);
      onPick(b.dataset.v);
    });
  };
  pickers($("kinds"), KINDS, "all", (v) => { filter = v; draw(); });
  $("find").addEventListener("input", () => draw());

  const isLocked = () => !$("locked").hidden;
  /** Everything copied on the page arrives here. `from` is where it flies in from. */
  async function capture(text, from) {
    text = text.trim();
    if (!text) return;
    if (isLocked()) return toast("The demo vault is locked, so that wasn't saved.");
    if (text.length > 5000) text = text.slice(0, 5000);
    $("find").value = "";
    if (filter !== "all") $("kinds").firstChild.click();
    const { clip, again } = add(text);
    if (from) await fly(text, from);
    draw(clip.id);
    list.scrollTop = 0;
    toast(clip.held ? "Possible secret copied. It wasn't saved." : again ? "Already saved. Moved to the top." : `${{ link: "Link", colour: "Colour", code: "Code", text: "Text", image: "Image" }[clip.kind]} saved in the demo vault`);
  }
  async function fly(text, from) {
    const to = $("vault").getBoundingClientRect();
    if (still.matches || !from.width || to.top > innerHeight || to.bottom < 0) return;
    const ghost = document.createElement("div");
    ghost.className = "flying";
    ghost.textContent = text.split("\n")[0].slice(0, 40);
    const c = classify(text);
    if (c.kind === "colour") ghost.style.background = c.colour;
    Object.assign(ghost.style, { left: `${from.left}px`, top: `${from.top}px`, width: `${Math.min(from.width, 320)}px`, height: `${Math.min(from.height, 46)}px` });
    document.body.append(ghost);
    const dx = to.left + 16 - from.left, dy = to.top + 128 - from.top;
    // Lifts off the page like a slip of paper, then settles into the list.
    await ghost.animate([{ transform: "none" }, { transform: `translate(${dx * 0.45}px, ${dy * 0.45 - 46}px) rotate(-5deg) scale(1.06)`, offset: 0.5 }, { transform: `translate(${dx}px, ${dy}px) rotate(0) scale(1)`, opacity: 1, offset: 0.92 }, { transform: `translate(${dx}px, ${dy}px)`, opacity: 0 }], { duration: 560, easing: "cubic-bezier(.45,.05,.25,1)" }).finished.catch(() => {});
    ghost.remove();
  }
  list.addEventListener("click", async (e) => {
    const b = e.target.closest("[data-do]");
    if (!b) return;
    const id = b.closest("li").dataset.id;
    const i = clips.findIndex((c) => String(c.id) === id), c = clips[i];
    const what = b.dataset.do;
    if (what === "pin") c.pinned = !c.pinned;
    if (what === "delete" || what === "discard") clips.splice(i, 1);
    if (what === "mask") { Object.assign(c, { text: c.masked, held: false }, classify(c.masked)); toast("Masked copy saved. The original is gone."); }
    if (what === "discard") toast("Discarded. Nothing was saved.");
    if (what === "copy") return toast((await toClipboard(c.text)) ? "Copied" : "Your browser blocked copying.");
    draw();
    (list.querySelector(`[data-id="${id}"] [data-do="${what}"]`) ?? $("find")).focus({ preventScroll: true });
  });
  $("lock").addEventListener("click", () => {
    $("locked").hidden = false;
    animate($("locked"), [{ clipPath: "inset(0 0 100% 0)" }, { clipPath: "inset(0)" }], { duration: 320, easing: ease });
    $("unlock").focus({ preventScroll: true });
  });
  $("unlock").addEventListener("click", async () => {
    await animate($("locked"), [{ clipPath: "inset(0)" }, { clipPath: "inset(0 0 100% 0)" }], { duration: 260, easing: ease }).finished;
    $("locked").hidden = true;
    $("lock").focus({ preventScroll: true });
  });
  document.addEventListener("copy", () => {
    if (ownCopy) return;
    const field = document.activeElement?.matches?.("input,textarea") ? document.activeElement : null;
    const text = field ? field.value.slice(field.selectionStart, field.selectionEnd) : getSelection().toString();
    const box = !field && getSelection().rangeCount ? getSelection().getRangeAt(0).getBoundingClientRect() : null;
    void capture(text, box);
  });

  const SLIPS = ["https://example.com/rota", "#E98F72", "git switch -c feature/clip-search", "Doors open at 17:30", "STRIPE_KEY=sk_live_51HxQ2eLkdIwHu7ixT"];
  $("slips").innerHTML = SLIPS.map((s, i) => `<button type="button" data-i="${i}" aria-label="Copy ${esc(s)}">${s[0] === "#" ? `<i style="background:${s}"></i>` : icon(i === 4 ? "shield" : classify(s).kind)}<span>${esc(s)}</span></button>`).join("");
  $("slips").addEventListener("click", (e) => {
    const b = e.target.closest("button");
    if (!b) return;
    const text = SLIPS[b.dataset.i];
    void toClipboard(text);
    void capture(text, b.getBoundingClientRect());
  });
  draw();

  // ---- Secrets
  const SAMPLES = [["DB_PASSWORD=harbour-lights-2026", "Password"], ["postgres://priya:tide-table-9@db.example.com/festival", "Database link"], ["Card 4242 4242 4242 4242, exp 04/29", "Card number"], ["Meet at the harbour gate at six", "Nothing secret"]];
  const check = () => {
    const { labels, masked } = inspect($("secret").value);
    $("verdict").textContent = labels.length ? `Held back: ${labels.join(", ").toLowerCase()}` : "Nothing found. This would be saved as it is.";
    $("masked").textContent = masked;
    $("masked").parentElement.classList.toggle("safe", !labels.length);
  };
  pickers($("samples"), SAMPLES, SAMPLES[0][0], (v) => { $("secret").value = v; check(); animate($("masked"), [{ opacity: 0.2, filter: "blur(5px)" }, { opacity: 1, filter: "none" }], { duration: 320 }); });
  $("secret").value = SAMPLES[0][0];
  $("secret").addEventListener("input", () => { for (const b of $("samples").children) b.setAttribute("aria-pressed", b.dataset.v === $("secret").value); check(); });
  check();

  // ---- Colours, compared in OKLab, where distance is close to how different two colours look
  const COLOURS = "69B8AE E98F72 24372F AFC6B2 F2A541 D45D79 2F4B7C F7F5EF 8AD5C8 429C91 C5482B FBE6DD 7D9A6A D9B45B 8FA8D8 C58FB5 1C2D26 5E8575 A94A28 F3D9A4 6B4E71 3E7CB1 B8D8D8 7A1F3D EFC07E 9CC7F2 F0A3BF A5D6A0 4A6B4F 21736A 8F4D0F 255C99 E4572E 76B041 FFC914 17BEBB".split(" ").map((h) => `#${h}`);
  const lab = (hex) => {
    const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
    const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b), m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b), s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
    return [0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s, 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s, 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s];
  };
  const apart = (a, b) => Math.hypot(...lab(a).map((v, i) => v - lab(b)[i]));
  const swatches = $("swatches");
  swatches.innerHTML = COLOURS.map((c) => `<button type="button" data-c="${c}" style="background:${c}" aria-label="${c}" aria-pressed="false"></button>`).join("");
  const light = (hex) => { const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4)); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
  /** Whichever text colour reads better on this one. */
  const ink = (hex) => (light(hex) > 0.18 ? "#14211b" : "#ffffff");
  /** The picked colour spreads from the point that was pressed until it fills the sheet. */
  const flood = (hex, x, y) => {
    const sheet = $("colour-sheet"), wave = $("wave"), box = sheet.firstElementChild.getBoundingClientRect();
    const paint = () => { sheet.style.setProperty("--pick", hex); wave.getAnimations?.().forEach((a) => a.cancel()); };
    document.getElementById("colours").dataset.ground = hex;
    sheet.style.setProperty("--on-pick", ink(hex));
    if (still.matches || x === undefined) return paint();
    wave.style.background = hex;
    const at = `${x - box.left}px ${y - box.top}px`, run = wave.animate([{ clipPath: `circle(0px at ${at})` }, { clipPath: `circle(${Math.hypot(box.width, box.height)}px at ${at})` }], { duration: 850, easing: "cubic-bezier(.5,0,.2,1)", fill: "forwards" });
    run.finished.then(paint).catch(() => {});
  };
  const pickColour = (hex, focus, x, y) => {
    const all = [...swatches.children], was = new Map(all.map((e) => [e, e.getBoundingClientRect()]));
    all.sort((a, b) => apart(hex, a.dataset.c) - apart(hex, b.dataset.c));
    swatches.append(...all);
    all.forEach((e, i) => {
      e.setAttribute("aria-pressed", e.dataset.c === hex);
      const a = was.get(e), b = e.getBoundingClientRect();
      if (a.left !== b.left || a.top !== b.top) animate(e, [{ transform: `translate(${a.left - b.left}px, ${a.top - b.top}px)` }, { transform: "none" }], { duration: 420, delay: Math.min(i * 7, 160), easing: ease, fill: "backwards" });
    });
    flood(hex, x, y);
    $("picked-name").textContent = hex;
    if (focus) all[0].focus({ preventScroll: true });
  };
  swatches.addEventListener("click", (e) => { const b = e.target.closest("button"); if (!b) return;
    const r = b.getBoundingClientRect();
    pickColour(b.dataset.c, true, e.clientX || r.left + r.width / 2, e.clientY || r.top + r.height / 2);
    follow();
  });
  pickColour("#9CC7F2");
  $("copy-hex").addEventListener("click", () => { const c = $("picked-name").textContent; void toClipboard(c); void capture(c); });

  // ---- Translate. These are the app's real results for the sentence shown.
  const RESULTS = {
    hi: ["Hindi", "हॉल शुक्रवार शाम के लिए बुक किया गया है। कृपया रोशनी और ध्वनि प्रणाली लाएं। आपकी मदद के लिए धन्यवाद।"],
    ta: ["Tamil", "வெள்ளிக்கிழமை மாலை மண்டபத்திற்கு முன்பதிவு செய்யப்பட்டுள்ளது. தயவுசெய்து விளக்குகள் மற்றும் ஒலி அமைப்பைக் கொண்டு வாருங்கள். உங்கள் உதவிக்கு நன்றி."],
    kn: ["Kannada", "ಶುಕ್ರವಾರ ಸಂಜೆ ಸಭಾಂಗಣಕ್ಕೆ ಬುಕ್ ಮಾಡಲಾಗಿದೆ. ದಯವಿಟ್ಟು ದೀಪಗಳು ಮತ್ತು ಧ್ವನಿ ವ್ಯವಸ್ಥೆಯನ್ನು ತನ್ನಿ. ನಿಮ್ಮ ಸಹಾಯಕ್ಕಾಗಿ ಧನ್ಯವಾದಗಳು."],
    es: ["Spanish", "El salón está reservado para el viernes por la noche. Por favor, traiga las luces y el sistema de sonido. Gracias por tu ayuda."],
    fr: ["French", "La salle est réservée pour le vendredi soir. Veuillez apporter les lumières et le système de son. Merci de votre aide."],
    ja: ["Japanese", "金曜日の夜にホールが予約されています。 ライトとサウンドシステムを持参してください。 ご協力ありがとうございます。"],
  };
  const say = (code) => {
    const target = $("target");
    target.lang = code;
    target.innerHTML = RESULTS[code][1].split(/(?<=\s)/).map((w) => `<span>${esc(w)}</span>`).join("");
    [...target.children].forEach((e, i) => animate(e, [{ opacity: 0, transform: "rotateX(-95deg) translateY(.5em)" }, { opacity: 1, transform: "none" }], { duration: 620, delay: i * 38, easing: ease, fill: "backwards" }));
  };
  pickers($("langs"), Object.entries(RESULTS).map(([k, v]) => [k, v[0]]), "hi", say);
  say("hi");

  // ---- Privacy: drag to compare
  $("plain").innerHTML = ["Book the harbour hall for the spring festival", "#69B8AE", "https://example.com/rota"].map((t) => { const c = classify(t); return `<div class="clip">${tile(c)}<div><b>${esc(c.title)}</b><small>${esc(c.note)}</small></div></div>`; }).join("");
  // The noise is live: a few characters change on every frame while it is on screen.
  const canvas = $("cipher"), pen = canvas.getContext("2d"), HEX = "0123456789abcdef";
  const CELL = [15, 24], TINT = ["#1f5a52", "#2f8177", "#69b8ae", "#afc6b2"];
  let cols = 0, rows = 0;
  const cell = () => {
    const c = (Math.random() * cols) | 0, r = (Math.random() * rows) | 0;
    pen.clearRect(c * CELL[0], r * CELL[1], ...CELL);
    if (c % 3 === 2) return;
    pen.fillStyle = TINT[(Math.random() ** 2 * 4) | 0];
    pen.fillText(HEX[(Math.random() * 16) | 0], c * CELL[0] + 3, r * CELL[1] + 18);
  };
  const size = () => {
    const w = canvas.clientWidth, h = canvas.clientHeight, d = Math.min(devicePixelRatio || 1, 2);
    if (!w) return;
    canvas.width = w * d; canvas.height = h * d;
    pen.scale(d, d);
    pen.font = "500 16px 'JetBrains Mono Variable', monospace";
    cols = Math.ceil(w / CELL[0]); rows = Math.ceil(h / CELL[1]);
    for (let i = 0; i < cols * rows * 5; i++) cell();
  };
  new ResizeObserver(size).observe(canvas);
  document.fonts?.ready.then(size);
  let noisy = false;
  const churn = () => { if (!noisy) return; for (let i = 0; i < 46; i++) cell(); requestAnimationFrame(churn); };
  new IntersectionObserver(([e]) => { const on = e.isIntersecting && !still.matches; if (on && !noisy) { noisy = true; churn(); } noisy = on; }).observe(canvas);
  const reveal = $("reveal"), setReveal = (v) => $("compare").style.setProperty("--at", `${v}%`);
    reveal.addEventListener("input", () => { reveal.dataset.touched = "1"; setReveal(reveal.value); });

  // ---- Screenshots
  const SHOTS = [["clips", "Clips, with a code snippet open"], ["image-details", "Text found inside an image, and its palette"], ["colours", "Every colour you've saved"], ["palette-dark", "Ctrl K finds clips and runs commands"], ["collections", "Collections, including ones that fill themselves"], ["overview-dark", "Overview, in the dark theme"], ["privacy", "Everything about capture and secrets in one place"]];
  const reel = $("reel");
  reel.innerHTML = SHOTS.map(([f, text]) => `<figure><img src="assets/${f}.webp" alt="${esc(text)}" width="1280" height="820" loading="lazy"></figure>`).join("");
  let shot = 0;
  const showShot = (i) => { shot = i; $("caption").textContent = SHOTS[i][1]; $("prev").disabled = i === 0; $("next").disabled = i === SHOTS.length - 1; };
  const toShot = (i) => { const f = reel.children[Math.max(0, Math.min(SHOTS.length - 1, i))]; reel.scrollTo({ left: f.offsetLeft - reel.offsetLeft - (reel.clientWidth - f.clientWidth) / 2, behavior: still.matches ? "auto" : "smooth" }); };
  $("prev").addEventListener("click", () => toShot(shot - 1));
  $("next").addEventListener("click", () => toShot(shot + 1));
  reel.addEventListener("keydown", (e) => { if (e.key === "ArrowRight" || e.key === "ArrowLeft") { e.preventDefault(); toShot(shot + (e.key === "ArrowRight" ? 1 : -1)); } });
  const nearest = () => {
    // At either end the first or last picture can't reach the middle, so the ends count as those.
    const end = reel.scrollWidth - reel.clientWidth - reel.scrollLeft < 4;
    const mid = reel.scrollLeft + reel.clientWidth / 2 + reel.offsetLeft;
    const i = reel.scrollLeft < 4 ? 0 : end ? SHOTS.length - 1 : [...reel.children].reduce((best, f, k, a) => (Math.abs(f.offsetLeft + f.clientWidth / 2 - mid) < Math.abs(a[best].offsetLeft + a[best].clientWidth / 2 - mid) ? k : best), 0);
    if (i !== shot) showShot(i);
  };
  reel.addEventListener("scroll", nearest, { passive: true });
  showShot(0);

  // ---- The paper tab follows the section being read
  const links = [...document.querySelectorAll(".bar nav a")], tab = document.querySelector(".tab");
  const marks = [...document.querySelectorAll(".at")];
  function follow() {
    const line = innerHeight * 0.4;
    const end = innerHeight + scrollY >= document.documentElement.scrollHeight - 4;
    const here = end ? marks.at(-1) : marks.findLast((m) => m.getBoundingClientRect().top <= line);
    const a = links.find((l) => l.hash === `#${here?.id}`);
    for (const l of links) if (l === a) l.setAttribute("aria-current", "true"); else l.removeAttribute("aria-current");
    tab.style.opacity = a ? 1 : 0;
    if (!a) return;
    const nav = tab.parentElement.style;
    nav.setProperty("--here", here.dataset.ground);
    nav.setProperty("--tab-ink", ink(here.dataset.ground));
    tab.classList.toggle("night", light(here.dataset.ground) < 0.05);
    tab.style.width = `${a.offsetWidth}px`;
    tab.style.transform = `translateX(${a.offsetLeft}px)`;
  }
  addEventListener("scroll", follow, { passive: true });
  addEventListener("resize", follow);
  document.fonts?.ready.then(follow);
  follow();

  // ---- Downloads
  const agent = navigator.userAgent;
  const os = /Android|iPhone|iPad/.test(agent) ? "phone" : /Windows/.test(agent) ? "windows" : /Mac OS X/.test(agent) ? "mac" : /Linux|X11/.test(agent) ? "linux" : "windows";
  document.querySelector(`[data-os="${os}"]`)?.classList.add("here");
  const hero = document.querySelector(".hero [data-download]");
  if (os === "linux") {
    const linux = document.querySelector('.get [data-download="linux"]');
    hero.href = linux.href;
    hero.dataset.download = "linux";
    hero.lastElementChild.textContent = "Download for Linux";
    $("hero-note").textContent = "Free and open source. 13 MB, .deb.";
  } else if (os === "mac" || os === "phone") {
    $("hero-note").textContent = os === "mac" ? "There's no macOS version yet." : "ClipMorph runs on a computer. Open this page there to install it.";
  }
  document.addEventListener("click", (e) => {
    const a = e.target.closest("[data-download]");
    if (!a) return;
    if (a.dataset.missing) { e.preventDefault(); toast("This copy of the page doesn't include the download."); }
    else toast("Your download is starting.");
  });
  if (/^http/.test(location.protocol)) for (const a of document.querySelectorAll("[data-download]")) {
    fetch(a.href, { method: "HEAD" }).then((r) => { if (!r.ok || /html/.test(r.headers.get("content-type") ?? "")) a.dataset.missing = "1"; }).catch(() => { a.dataset.missing = "1"; });
  }
  for (const b of document.querySelectorAll("[data-sum]")) b.addEventListener("click", async () => toast((await toClipboard(b.dataset.sum)) ? "SHA-256 copied" : `SHA-256: ${b.dataset.sum}`));
}
