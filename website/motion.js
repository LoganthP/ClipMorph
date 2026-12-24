// Movement for ClipMorph's website. Everything here is decoration: the page works without it, and it
// doesn't run at all when the visitor asks for reduced motion.
if (document.documentElement.classList.contains("motion")) {
  const $ = (id) => document.getElementById(id);
  const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
  const mix = (a, b, t) => a + (b - a) * t;
  const smooth = (t) => t * t * (3 - 2 * t);
  const out = (t) => 1 - (1 - t) ** 4;
  const span = (p, a, b) => clamp((p - a) / (b - a));
  const wide = matchMedia("(min-width: 900px) and (min-height: 600px)");

  // ---- Headings: letters and words get their own boxes; screen readers still get the sentence
  const title = $("title");
  title.setAttribute("aria-label", title.textContent);
  let n = 0;
  for (const line of title.children) {
    line.ariaHidden = "true";
    line.innerHTML = [...line.textContent].map((c) => `<i style="--i:${n++}">${c}</i>`).join("");
  }
  for (const h of document.querySelectorAll(".rise")) {
    h.setAttribute("aria-label", h.textContent);
    h.innerHTML = h.textContent.split(" ").map((w, i) => `<span aria-hidden="true"><span style="--i:${i}">${w}</span></span>`).join(" ");
  }
  const seen = new IntersectionObserver((all) => { for (const e of all) if (e.isIntersecting) { e.target.classList.add("in"); seen.unobserve(e.target); } }, { threshold: 0.35 });
  document.querySelectorAll(".rise").forEach((h) => seen.observe(h));

  // ---- The things you copy, floating in space. Position is in % of the view from its centre.
  const colour = (hex) => ["col", `<span>${hex}</span>`, `background:${hex};color:${hex === "#2F4B7C" || hex === "#D45D79" ? "#fff" : "#14211b"}`];
  const BITS = [
    [-43, -36, 60, -9, ...colour("#E98F72")], [-27, -57, -260, 7, "lnk", '<svg><use href="#i-link"/></svg>example.com', "background:#69b8ae"], [1, -53, -120, -5, ...colour("#F2A541")],
    [27, -41, 20, 6, "code", '<b>const</b> palette = <b>await</b>\n  load(<u>"harbour"</u>);'], [57, -24, -180, 11, "note", "Train to Mysuru, 08:15", "background:#f7f5ef"], [44, 6, 90, -8, ...colour("#69B8AE")],
    [40, 33, -60, 9, "pic", '<svg viewBox="0 0 190 132"><path fill="#F7F5EF" d="M0 0h190v132H0z"/><path fill="#2F4B7C" d="M0 0h190v44H0z"/><path fill="#F2A541" d="M16 58h72v58H16z"/><path fill="#D45D79" d="M102 58h72v58h-72z"/></svg>'],
    [21, 42, -240, -6, "key", "sk_live_***************"], [-15, 44, 40, 5, ...colour("#2F4B7C")], [-27, 38, -100, -10, "note", "हॉल शुक्रवार शाम के लिए बुक है", "background:#f2a541"],
    [-44, 27, 110, 8, "code", "git switch -c\n  <u>clip-search</u>"], [-46, -3, -160, -7, "note", "Doors open at 17:30", "background:#afc6b2"], [-52, 20, -620, 14, ...colour("#D45D79")],
    [62, 4, -680, -12, ...colour("#AFC6B2")], [56, 52, -760, 9, "note", "Ask Priya about the lights", "background:#f7f5ef"], [-62, 74, -700, -9, "lnk", '<svg><use href="#i-link"/></svg>github.com', "background:#f7f5ef"],
  ];
  const air = $("air"), vault = $("vault"), hero = $("hero"), opening = $("opening"), pitch = $("pitch"), trying = $("try");
  const bits = BITS.map(([x, y, z, r, kind, html, style = ""], i) => {
    const e = document.createElement("div");
    e.className = `bit ${kind}`;
    e.style.cssText = style;
    e.innerHTML = html;
    air.append(e);
    return { e, x, y, z, r, i, seed: i * 1.7, landed: false };
  });

  // ---- Measurements, taken only when the layout can have changed
  const sheets = [...document.querySelectorAll(".sheet")].map((s) => ({ s, face: s.firstElementChild, mark: s.previousElementSibling }));
  const key = $("bigkey"), KEY = "sk_live_51HxQ2eLkdIw";
  key.innerHTML = [...KEY].map((c) => `<span>${c}</span>`).join("");
  const letters = [...key.children], figures = [...$("reel").children], reel = $("reel"), compare = $("compare"), reveal = $("reveal");
  let vw = 0, vh = 0, goal = { x: 0, y: 0 };
  const measure = () => {
    vw = innerWidth; vh = innerHeight;
    for (const { s, face } of sheets) { const top = Math.min(60, vh - face.offsetHeight); if (s.dataset.top !== String(top)) { s.dataset.top = top; s.style.setProperty("--stick", `${top}px`); } }
    // Where the vault will be, whatever its transform is now.
    let x = 0, y = 0;
    for (let e = vault; e && e !== air.parentElement; e = e.offsetParent) { x += e.offsetLeft; y += e.offsetTop; }
    goal = { x: x + vault.offsetWidth / 2 - vw / 2, y: y + vault.offsetHeight / 2 - air.offsetHeight / 2 };
  };
  new ResizeObserver(measure).observe(document.body);
  addEventListener("resize", measure);
  measure();

  const mouse = { x: 0, y: 0, ex: 0, ey: 0, px: -1e4, py: -1e4 };
  addEventListener("pointermove", (e) => { if (e.pointerType === "touch") return; mouse.x = e.clientX / vw - 0.5; mouse.y = e.clientY / vh - 0.5; mouse.px = e.clientX; mouse.py = e.clientY; }, { passive: true });

  // ---- Hero: chaos, then order
  const progress = () => (wide.matches ? clamp(-hero.getBoundingClientRect().top / (hero.offsetHeight - vh || 1) + 60 / (hero.offsetHeight - vh || 1)) : 0);
  let p = progress(), born = performance.now();
  const drawHero = (now) => {
    const t = (now - born) / 1000, pinned = wide.matches, H = air.offsetHeight, k = clamp(vw / 1440, 0.56, 1.25), tall = H > vw;
    mouse.ex = mix(mouse.ex, mouse.x, 0.06); mouse.ey = mix(mouse.ey, mouse.y, 0.06);
    for (const b of bits) {
      if (tall && Math.abs(b.y) < 29) { b.e.style.opacity = 0; continue; }
      const intro = out(clamp((t - 0.15 - b.i * 0.05) / 1.5)), g = pinned ? smooth(span(p, 0.1 + b.i * 0.016, 0.36 + b.i * 0.016)) : 0;
      const depth = 1 + b.z / 700;
      const fx = Math.sin(t * 0.55 + b.seed) * 14 - mouse.ex * 90 * depth, fy = Math.cos(t * 0.7 + b.seed) * 16 - mouse.ey * 70 * depth;
      const x = mix((b.x / 100) * vw * intro + fx, goal.x, g), y = mix((b.y / 100) * H * intro + fy, goal.y, g) - Math.sin(g * Math.PI) * 140;
      const z = mix(mix(-1500, b.z, intro), -40, g), turn = b.r + Math.sin(t * 0.4 + b.seed) * 4, spin = 1 - g;
      const s = k * mix(1, 0.42, g);
      b.e.style.transform = `translate3d(${x}px, ${y}px, ${z}px) translate(-50%, -50%) rotateY(${(Math.sin(t * 0.5 + b.seed) * 16 + mouse.ex * 30) * spin + Math.sin(g * Math.PI) * 180}deg) rotateX(${(-mouse.ey * 24) * spin}deg) rotate(${turn * spin}deg) scale(${s})`;
      b.e.style.opacity = Math.min(intro * 1.6, 1) * (1 - span(g, 0.9, 1));
      const landed = g > 0.96;
      if (landed && !b.landed) { vault.classList.remove("hit"); void vault.offsetWidth; vault.classList.add("hit"); }
      b.landed = landed;
    }
    if (!pinned) { if (opening.style.transform) for (const e of [opening, vault, pitch, ...title.children]) e.style.cssText = ""; return; }
    const away = smooth(span(p, 0.06, 0.34));
    title.children[0].style.transform = `translate3d(${-away * 75}vw, 0, 0) rotate(${-away * 8}deg)`;
    title.children[1].style.transform = `translate3d(${away * 75}vw, 0, 0) rotate(${away * 8}deg)`;
    opening.style.opacity = 1 - span(p, 0.14, 0.32);
    opening.style.transform = "translateZ(0)";
    opening.style.pointerEvents = p > 0.12 ? "none" : "";
    const up = out(span(p, 0.18, 0.55));
    vault.style.transform = `translate3d(0, ${(1 - up) * 105}vh, 0) rotateX(${(1 - up) * 58}deg) rotateY(${mix(0, -mouse.ex * 7, up)}deg) rotateZ(${(1 - up) * -7}deg)`;
    const inn = out(span(p, 0.36, 0.64));
    pitch.style.transform = `translate3d(${(1 - inn) * -50}vw, 0, 0)`;
    pitch.style.opacity = inn;
    trying.classList.toggle("ready", p > 0.5);
  };

  // ---- Sheets slide over each other; the one underneath sinks back
  const drawSheets = () => {
    let hidden = -1;
    sheets.forEach(({ face, mark }, i) => {
      const top = mark.getBoundingClientRect().top, next = sheets[i + 1]?.mark.getBoundingClientRect().top;
      const under = wide.matches && next !== undefined ? clamp((vh - 44 - next) / (vh - 104)) : 0;
      if (top < vh && under < 1) {
        face.style.transform = under ? `scale(${1 - under * 0.07})` : "";
        face.style.setProperty("--cover", under * 0.5);
      }
      if (top < vh * 0.7) hidden = i;
    });
    // The key is covered up as its sheet arrives.
    const kr = key.getBoundingClientRect(), at = Math.round(span(kr.top + kr.height / 2, vh * 0.82, vh * 0.3) * letters.length);
    if (key.dataset.at !== String(at)) { key.dataset.at = at; letters.forEach((l, i) => { l.classList.toggle("hid", i >= 8 && i < at); l.classList.toggle("now", i === at); }); }
    if (!reveal.dataset.touched && hidden >= 0) {
      const c = compare.getBoundingClientRect(), v = Math.round(mix(100, 46, smooth(span(c.top + c.height / 2, vh * 1.02, vh * 0.52))) * 10) / 10;
      if (compare.dataset.v !== String(v)) { compare.dataset.v = v; compare.style.setProperty("--at", `${v}%`); reveal.value = v; }
    }
  };

  // ---- Screenshots turn towards you as they reach the middle
  const drawReel = () => {
    const mid = vw / 2;
    for (const f of figures) {
      const r = f.getBoundingClientRect(), d = clamp((r.left + r.width / 2 - mid) / r.width, -1.4, 1.4);
      f.firstElementChild.style.transform = `translateX(${-d * 11}%) translateZ(${-Math.abs(d) * 260}px) rotateY(${-d * 38}deg)`;
      f.style.zIndex = 10 - Math.round(Math.abs(d) * 5);
    }
  };
  reel.addEventListener("scroll", drawReel, { passive: true });
  addEventListener("resize", drawReel);
  drawReel();

  // ---- The wordmark's letters gain weight near the pointer
  const word = $("wordmark");
  word.innerHTML = [...word.textContent].map((c) => `<span>${c}</span>`).join("");
  const glyphs = [...word.children].map((e) => ({ e, w: 400 }));
  let wordOn = false;
  new IntersectionObserver(([e]) => { wordOn = e.isIntersecting; }).observe(word);
  const drawWord = (now) => {
    for (const [i, g] of glyphs.entries()) {
      const r = g.e.getBoundingClientRect(), near = mouse.py > r.top - 160 ? clamp(1 - Math.abs(mouse.px - r.left - r.width / 2) / (vw * 0.16)) : 0;
      const want = mix(330 + (Math.sin(now / 900 - i * 0.55) + 1) * 90, 700, smooth(near));
      g.w = mix(g.w, want, 0.12);
      g.e.style.fontWeight = Math.round(g.w);
      g.e.style.transform = `translateY(${-(g.w - 330) / 370 * 0.09}em)`;
    }
  };

  // ---- Buttons lean towards the pointer
  for (const b of document.querySelectorAll(".big")) {
    b.addEventListener("pointermove", (e) => { const r = b.getBoundingClientRect(); b.style.transform = `translate(${(e.clientX - r.left - r.width / 2) * 0.16}px, ${(e.clientY - r.top - r.height / 2) * 0.3}px)`; });
    b.addEventListener("pointerleave", () => { b.style.transform = ""; });
  }

  // Tabbing to something that is off stage or under another sheet brings it into view.
  document.addEventListener("focusin", (e) => {
    if (!wide.matches || !e.target.matches(":focus-visible")) return;
    const travel = hero.offsetTop + hero.offsetHeight - vh;
    if (trying.contains(e.target)) { if (progress() < 0.8) scrollTo({ top: travel }); return; }
    if (opening.contains(e.target)) { if (progress() > 0.1) scrollTo({ top: 0 }); return; }
    const i = sheets.findIndex(({ s }) => s.contains(e.target)), next = sheets[i + 1]?.mark.getBoundingClientRect().top;
    if (i >= 0 && next !== undefined && e.target.getBoundingClientRect().bottom > next - 20) {
      const { face, mark } = sheets[i], inside = e.target.getBoundingClientRect().top - face.getBoundingClientRect().top;
      scrollTo({ top: scrollY + mark.getBoundingClientRect().top + Math.max(0, inside - vh * 0.5) - 60 });
    }
  });

  let last = -1;
  const frame = (now) => {
    const want = progress();
    p = Math.abs(want - p) < 0.0004 ? want : mix(p, want, 0.13);
    if (hero.getBoundingClientRect().bottom > 0) drawHero(now);
    if (scrollY !== last) { last = scrollY; drawSheets(); }
    if (wordOn) drawWord(now);
    requestAnimationFrame(frame);
  };
  requestAnimationFrame(frame);
}
