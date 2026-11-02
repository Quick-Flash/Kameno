// Startup animation concepts, drawn the way the panel would: a 240x320
// RGB444 frame, 1-bit masks blitted at integer-ish nearest-neighbour scales,
// filled rects, single pixels and circle outlines. Nothing here needs more
// than the firmware's raster helpers plus a scaled blit.
(function () {
  "use strict";
  const W = 240, H = 320;

  function decodeMask(b64, w) {
    const bytes = Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
    const stride = (w + 7) >> 3, h = (bytes.length / stride) | 0;
    const bits = new Uint8Array(w * h);
    for (let y = 0; y < h; y++)
      for (let x = 0; x < w; x++)
        bits[y * w + x] = (bytes[y * stride + (x >> 3)] >> (7 - (x & 7))) & 1;
    return { w, h, bits };
  }
  const LOGO = decodeMask(window.SUPREN_LOGO_B64, 94);
  const BIRD = decodeMask(window.QUETZAL_B64, 124);
  // Touch-up data, all derived from the original bitmaps so their shapes
  // stay exactly as drawn. Depth: set pixels straight above, so the wings'
  // leading edge is 0 and the trailing membrane is deep.
  function depthFromTop(m) {
    const d = new Uint8Array(m.w * m.h);
    for (let x = 0; x < m.w; x++)
      for (let y = 0, run = 0; y < m.h; y++) {
        run = m.bits[y * m.w + x] ? run + 1 : 0;
        d[y * m.w + x] = run;
      }
    return d;
  }
  const BIRD_DEPTH = depthFromTop(BIRD);
  const LOGO_DEPTH = depthFromTop(LOGO);
  // The two "+" stars in the logo, in logo pixels.
  const LOGO_STARS = [[43, 22], [61, 61]];
  let touched = true;
  window.setTouchedUp = (on) => (touched = on);

  // RGB444 hex -> [r,g,b] 0..255
  const c444 = (h) => [((h >> 8) & 15) * 17, ((h >> 4) & 15) * 17, (h & 15) * 17];
  // Mix two RGB444 colours in 4-bit steps (what the panel can show).
  function mix(a, b, t) {
    t = Math.max(0, Math.min(1, t));
    return a.map((v, i) => Math.round((v + (b[i] - v) * t) / 17) * 17);
  }

  class Frame {
    constructor(ctx) {
      this.ctx = ctx;
      this.img = ctx.createImageData(W, H);
      this.d = this.img.data;
    }
    fill(c) {
      for (let i = 0; i < W * H; i++) {
        this.d[i * 4] = c[0]; this.d[i * 4 + 1] = c[1]; this.d[i * 4 + 2] = c[2]; this.d[i * 4 + 3] = 255;
      }
    }
    px(x, y, c) {
      x |= 0; y |= 0;
      if (x < 0 || y < 0 || x >= W || y >= H) return;
      const i = (y * W + x) * 4;
      this.d[i] = c[0]; this.d[i + 1] = c[1]; this.d[i + 2] = c[2]; this.d[i + 3] = 255;
    }
    rect(x, y, w, h, c) {
      for (let j = Math.max(0, y | 0); j < Math.min(H, (y + h) | 0); j++)
        for (let i = Math.max(0, x | 0); i < Math.min(W, (x + w) | 0); i++) this.px(i, j, c);
    }
    ring(cx, cy, r, c) {
      const n = Math.max(16, (r * 7) | 0);
      for (let k = 0; k < n; k++) {
        const a = (k / n) * Math.PI * 2;
        this.px(cx + Math.cos(a) * r, cy + Math.sin(a) * r, c);
      }
    }
    // Blit `m` centred on (cx, cy) at scale sx, sy. `keep(x, y)` filters
    // source pixels; `color(x, y)` may vary per source pixel.
    mask(m, cx, cy, sx, sy, color, keep) {
      const dw = Math.round(m.w * sx), dh = Math.round(m.h * sy);
      const x0 = Math.round(cx - dw / 2), y0 = Math.round(cy - dh / 2);
      for (let j = 0; j < dh; j++) {
        const y = y0 + j;
        if (y < 0 || y >= H) continue;
        const sy0 = Math.min(m.h - 1, (j / sy) | 0);
        for (let i = 0; i < dw; i++) {
          const x = x0 + i;
          if (x < 0 || x >= W) continue;
          const sx0 = Math.min(m.w - 1, (i / sx) | 0);
          if (!m.bits[sy0 * m.w + sx0]) continue;
          if (keep && !keep(sx0, sy0, x, y)) continue;
          this.px(x, y, typeof color === "function" ? color(sx0, sy0) : color);
        }
      }
    }
    // Full-colour sprite (RGBA, alpha 0 or 255), nearest-neighbour scaled.
    // `keep(lx, ly, x, y)` gets the original-logo coordinates (sprite
    // pixel / spr.k) and the screen pixel.
    sprite(spr, cx, cy, sx, sy, keep) {
      const dw = Math.round(spr.w * sx), dh = Math.round(spr.h * sy);
      const x0 = Math.round(cx - dw / 2), y0 = Math.round(cy - dh / 2), k = spr.k || 1;
      for (let j = 0; j < dh; j++) {
        const y = y0 + j;
        if (y < 0 || y >= H) continue;
        const v = Math.min(spr.h - 1, (j / sy) | 0);
        for (let i = 0; i < dw; i++) {
          const x = x0 + i;
          if (x < 0 || x >= W) continue;
          const u = Math.min(spr.w - 1, (i / sx) | 0);
          const o = (v * spr.w + u) * 4;
          if (!spr.px[o + 3]) continue;
          if (keep && !keep(u / k, v / k, x, y)) continue;
          this.px(x, y, [spr.px[o], spr.px[o + 1], spr.px[o + 2]]);
        }
      }
    }
    // Bresenham line.
    line(x0, y0, x1, y1, c) {
      x0 |= 0; y0 |= 0; x1 |= 0; y1 |= 0;
      const dx = Math.abs(x1 - x0), dy = -Math.abs(y1 - y0), sx = x0 < x1 ? 1 : -1, sy = y0 < y1 ? 1 : -1;
      let e = dx + dy;
      for (let n = 0; n < 2000; n++) {
        this.px(x0, y0, c);
        if (x0 === x1 && y0 === y1) break;
        const e2 = 2 * e;
        if (e2 >= dy) { e += dy; x0 += sx; }
        if (e2 <= dx) { e += dx; y0 += sy; }
      }
    }
    show() { this.ctx.putImageData(this.img, 0, 0); }
  }

  // Deterministic stars.
  function rng(seed) {
    return () => ((seed = (seed * 1103515245 + 12345) & 0x7fffffff) / 0x7fffffff);
  }
  const STARS = (() => {
    const r = rng(7), out = [];
    for (let i = 0; i < 70; i++) out.push({ x: r() * W, y: r() * H, p: r() * 6.28, s: 1.5 + r() * 3 });
    return out;
  })();

  const ease = (t) => 1 - Math.pow(1 - Math.max(0, Math.min(1, t)), 3);
  const clamp01 = (t) => Math.max(0, Math.min(1, t));
  // Wingbeat: squash the top-down sprite horizontally.
  const flap = (t, rate, depth) => 1 - depth * (0.5 + 0.5 * Math.sin(t * rate));
  const LOGO_CX = W / 2, LOGO_CY = 140;
  const logoAngle = (x, y) => (Math.atan2(y - 43, x - 47) + Math.PI * 2.5) % (Math.PI * 2);
  // The wordmark fills rows 30-50; everything else is the ring.
  const logoIsRing = (x, y) => y < 30 || y > 50;

  function loadingBar(f, th, p, y) {
    f.rect(60, y, 120, 2, th.line);
    f.rect(60, y, Math.round(120 * clamp01(p)), 2, th.accent);
  }

  // ---- Colour artwork (touched up) ----------------------------------------
  // New full-colour art. Every colour is snapped to RGB444, what the panel
  // shows; the sprites would ship as RGB444 bitmaps with a 1-bit alpha.
  const hex = (h) => [(h >> 16) & 255, (h >> 8) & 255, h & 255];
  const snap = (c) => c.map((v) => Math.round(v / 17) * 17);
  const lerp = (a, b, t) => a.map((v, i) => v + (b[i] - v) * Math.max(0, Math.min(1, t)));
  // Colour ramp through stops [[t, 0xRRGGBB], ...].
  function ramp(stops, t) {
    for (let i = 1; i < stops.length; i++)
      if (t <= stops[i][0]) {
        const [t0, c0] = stops[i - 1], [t1, c1] = stops[i];
        return lerp(hex(c0), hex(c1), (t - t0) / (t1 - t0));
      }
    return hex(stops[stops.length - 1][1]);
  }
  function hash(x, y) {
    let h = (x * 374761393 + y * 668265263) | 0;
    h = Math.imul(h ^ (h >>> 13), 1274126177);
    return ((h ^ (h >>> 16)) >>> 0) / 4294967295;
  }
  function newSprite(w, h, k) {
    return { w, h, k, px: new Uint8Array(w * h * 4) };
  }
  function put(spr, x, y, c) {
    if (x < 0 || y < 0 || x >= spr.w || y >= spr.h) return;
    const o = (y * spr.w + x) * 4, q = snap(c);
    spr.px[o] = q[0]; spr.px[o + 1] = q[1]; spr.px[o + 2] = q[2]; spr.px[o + 3] = 255;
  }
  // EPX / Scale2x: doubles a 1-bit mask, rounding off its stair steps so
  // the new art keeps the original silhouette with smoother edges.
  function scale2x(m) {
    const w = m.w * 2, h = m.h * 2, bits = new Uint8Array(w * h);
    const g = (x, y) => (x < 0 || y < 0 || x >= m.w || y >= m.h ? 0 : m.bits[y * m.w + x]);
    for (let y = 0; y < m.h; y++)
      for (let x = 0; x < m.w; x++) {
        const P = g(x, y), A = g(x, y - 1), B = g(x + 1, y), C = g(x - 1, y), D = g(x, y + 1);
        const e = [
          C === A && C !== D && A !== B ? A : P,
          A === B && A !== C && B !== D ? B : P,
          D === C && D !== B && C !== A ? C : P,
          B === D && B !== A && D !== C ? D : P,
        ];
        bits[2 * y * w + 2 * x] = e[0]; bits[2 * y * w + 2 * x + 1] = e[1];
        bits[(2 * y + 1) * w + 2 * x] = e[2]; bits[(2 * y + 1) * w + 2 * x + 1] = e[3];
      }
    return { w, h, bits };
  }
  function depthFromBottom(m) {
    const d = new Uint8Array(m.w * m.h);
    for (let x = 0; x < m.w; x++)
      for (let y = m.h - 1, run = 0; y >= 0; y--) {
        run = m.bits[y * m.w + x] ? run + 1 : 0;
        d[y * m.w + x] = run;
      }
    return d;
  }

  // The quetzalcoatlus, painted. Lit from ahead: hot amber leading edges
  // cooling through coral to a violet trailing membrane, a dark wing bone,
  // veins fanning out of it and a row of pale spots; a red crest, ivory
  // beak, eyes with a catchlight, a tan striped neck and a brown body.
  const BIRD_ART = (() => {
    const m = scale2x(BIRD), top = depthFromTop(m), bot = depthFromBottom(m);
    const spr = newSprite(m.w, m.h, 2), cx = m.w / 2;
    const WING = [[0, 0xfff0b8], [0.08, 0xf6b54a], [0.3, 0xe2694f], [0.62, 0xb2406e], [1, 0x4d2f80]];
    for (let y = 0; y < m.h; y++)
      for (let x = 0; x < m.w; x++) {
        if (!m.bits[y * m.w + x]) continue;
        const off = Math.abs(x - cx + 0.5), d = top[y * m.w + x], db = bot[y * m.w + x];
        const n = hash(x, y);
        let c;
        if (off <= 9 && y < 186) {
          if (y < 58) {
            // Beak: ivory with a darker ridge line.
            c = off <= 1 ? hex(0xb8a070) : lerp(hex(0xfff2cc), hex(0xd8c090), off / 9);
          } else if (y < 104) {
            // Head with crest; eyes either side.
            c = lerp(hex(0xff6a4a), hex(0xb02a3a), (y - 58) / 46);
            if (off <= 1) c = hex(0xffb07a);
            if (Math.abs(y - 92) <= 2 && off >= 4 && off <= 7) c = off === 5 && y === 91 ? hex(0xffffff) : hex(0x1a1020);
          } else if (y < 150) {
            c = lerp(hex(0xd89a62), hex(0xa46a42), off / 9);
            if (y % 8 < 2) c = lerp(c, hex(0x6a4028), 0.5);
          } else {
            c = lerp(hex(0xa26c46), hex(0x5e3a28), off / 9);
            if (off <= 2) c = hex(0xc89068);
          }
        } else if (y >= 170 && off <= 22) {
          // Legs and feet.
          c = lerp(hex(0x8a5a3c), hex(0x4a2e22), n * 0.6);
        } else {
          const span = Math.min(1, d / 56);
          c = ramp(WING, span);
          if (d >= 7 && d <= 9) c = lerp(c, hex(0x3a1c3a), 0.75); // wing bone
          if (d > 10 && (x + Math.round(d * 0.8)) % 24 < 1) c = lerp(c, hex(0x2a1840), 0.35); // veins
          if (d > 13 && d < 18 && x % 14 === 0) c = lerp(c, hex(0xfff0d0), 0.6); // spots
          if (db <= 2) c = lerp(c, hex(0x1e1236), 0.6); // trailing edge
          c = lerp(c, hex(0x000000), (n - 0.5) * 0.08);
        }
        put(spr, x, y, c);
      }
    return spr;
  })();

  // The wordmark in a sunset chrome: pale gold at the top of each letter
  // through amber and rose to violet, a bright bevel along every top edge,
  // a dark one under every bottom edge, a black keyline and a soft drop
  // shadow (both baked in).
  function chromeWord(src, k) {
    const pad = 4, w = src.w * k + pad * 2, h = src.h * k + pad * 2;
    const spr = newSprite(w, h, k);
    const on = (x, y) => {
      const sx = Math.floor((x - pad) / k), sy = Math.floor((y - pad) / k);
      return sx >= 0 && sy >= 0 && sx < src.w && sy < src.h && src.bits[sy * src.w + sx] === 1;
    };
    const RAMP = [[0, 0xfff4c0], [0.3, 0xf7b13c], [0.62, 0xe5527a], [1, 0x7a3fb0]];
    // Shadow, then keyline, then the letters.
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++)
      if (on(x - 2, y - 3)) put(spr, x, y, hex(0x140a24));
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++)
      if ([[-1, 0], [1, 0], [0, -1], [0, 1]].some(([dx, dy]) => on(x + dx, y + dy))) put(spr, x, y, hex(0x0c0614));
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
      if (!on(x, y)) continue;
      const t = (y - pad) / (src.h * k);
      let c = ramp(RAMP, t);
      if (!on(x, y - 1) || !on(x, y - 2)) c = lerp(c, hex(0xffffff), 0.7);
      else if (!on(x, y + 1)) c = lerp(c, hex(0x2a1040), 0.6);
      else if (!on(x - 1, y)) c = lerp(c, hex(0xffffff), 0.25);
      put(spr, x, y, c);
    }
    return spr;
  }

  // The full logo: the chrome wordmark over a painted ring. The ring keeps
  // the original's rough, brushed edge (noise eats into it, thinning toward
  // the lower right like a brush stroke running out) and runs through the
  // sunset colours around its circumference.
  const LOGO_K = 2;
  const RING_ART = (() => {
    const w = LOGO.w * LOGO_K, h = LOGO.h * LOGO_K, spr = newSprite(w, h, LOGO_K);
    const cx = w / 2, cy = h / 2;
    const RAMP = [[0, 0xffd37a], [0.25, 0xf27a4a], [0.5, 0xd43f78], [0.75, 0x6a48c0], [1, 0xffd37a]];
    for (let y = 0; y < h; y++)
      for (let x = 0; x < w; x++) {
        const r = Math.hypot(x - cx, y - cy), a = (Math.atan2(y - cy, x - cx) + Math.PI * 2.5) % (Math.PI * 2);
        const stroke = 0.55 + 0.45 * Math.cos(a - Math.PI * 1.25); // thick top left, thin lower right
        const outer = 84 + 0.8 * Math.sin(a * 5), inner = outer - 6 - 8 * stroke;
        const n = hash(x, y), n2 = hash(x >> 2, y >> 2);
        const inBand = r < outer && r > inner;
        const edge = Math.min(outer - r, r - inner);
        if (inBand && !(edge < 2 && n > 0.55 + stroke * 0.3) && !(n2 > 0.95 - (1 - stroke) * 0.12)) {
          let c = ramp(RAMP, a / (Math.PI * 2));
          c = lerp(c, hex(0xffffff), Math.max(0, 0.35 * Math.cos(a - Math.PI * 1.25)) * (1 - edge / 8));
          c = lerp(c, hex(0x000000), n * 0.18);
          put(spr, x, y, c);
        } else if (Math.abs(r - (inner - 5)) < 0.6 && hash(x, y + 7) > 0.35) {
          put(spr, x, y, hex(0x5ad0d8)); // fine inner orbit, dotted
        }
      }
    return spr;
  })();
  const WORD_ART = (() => {
    const top = 30, hh = 21, bits = new Uint8Array(LOGO.w * hh);
    for (let y = 0; y < hh; y++) for (let x = 0; x < LOGO.w; x++) bits[y * LOGO.w + x] = LOGO.bits[(y + top) * LOGO.w + x];
    return chromeWord({ w: LOGO.w, h: hh, bits }, LOGO_K);
  })();

  // A four-point sparkle: gold core, teal tips.
  function sparkle(f, x, y, len) {
    for (let k = -len; k <= len; k++) {
      const c = snap(lerp(hex(0xfff6d0), hex(0x40c8d8), Math.abs(k) / (len + 1)));
      f.px(x + k, y, c); f.px(x, y + k, c);
    }
    if (len > 3) for (const [dx, dy] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) f.px(x + dx, y + dy, hex(0xfff6d0));
  }

  // The quetzal: the colour art, or the original silhouette in `color`.
  function bird(f, th, x, y, sx, sy, color, art = true) {
    if (touched && art && sy >= 0.3) f.sprite(BIRD_ART, x, y, sx / 2, sy / 2);
    else f.mask(BIRD, x, y, sx, sy, color);
  }
  // The logo: the colour art (twice the original size, so it fills the
  // screen's width better), or the original bitmap. `keep` sees original
  // logo coordinates either way.
  function logo(f, th, t, x, y, s, color, keep) {
    if (!touched) {
      f.mask(LOGO, x, y, s, s, color, keep);
      return;
    }
    const k = LOGO_K, glint = (t * 2.2) % (Math.PI * 2);
    f.sprite(RING_ART, x, y, s, s, keep);
    // A glint travelling round the ring.
    for (let d = -10; d <= 10; d++) {
      const a = glint + d * 0.012 - Math.PI / 2;
      for (let r = 74; r < 86; r++) {
        const X = Math.round(x + Math.cos(a) * r * s), Y = Math.round(y + Math.sin(a) * r * s);
        const lx = 47 + Math.cos(a) * r / k, ly = 43 + Math.sin(a) * r / k;
        if (keep && !keep(lx, ly, X, Y)) continue;
        const o = ((Math.round(Y - y + RING_ART.h * s / 2) / s | 0) * RING_ART.w + (Math.round(X - x + RING_ART.w * s / 2) / s | 0)) * 4;
        if (RING_ART.px[o + 3]) f.px(X, Y, snap(lerp(hex(0xffffff), hex(0xffd37a), Math.abs(d) / 10)));
      }
    }
    // The wordmark sits on the ring's centre line, as in the original.
    const wy = y + ((30 + 10.5 - 43) * k) * s;
    f.sprite(WORD_ART, x, wy, s, s, keep && ((lx, ly, X, Y) => keep(lx - 2, Math.min(50, Math.max(30, ly + 30 - 2)), X, Y)));
    LOGO_STARS.forEach(([sx, sy], i) => {
      if (keep && !keep(sx, sy, x, y)) return;
      const g = Math.max(0, Math.sin(t * 3.1 + i * 2.2));
      sparkle(f, Math.round(x + (sx - 47) * k * s), Math.round(y + (sy - 43) * k * s), Math.round(3 + 7 * g));
    });
  }

  // A: the quetzal climbs through a twinkling sky, wingtip trails behind
  // it; the ring draws itself around the climb and the wordmark lands.
  function orbit(f, th, t) {
    f.fill(th.canvas);
    for (const s of STARS) {
      const tw = 0.5 + 0.5 * Math.sin(t * s.s + s.p);
      f.px(s.x, s.y + t * 6 * (s.s / 4), mix(th.line, th.text, tw * 0.8));
    }
    const p = clamp01(t / 1.7);
    const by = 380 - 520 * ease(p);
    const bx = W / 2 + 36 * Math.sin(p * Math.PI * 1.6);
    const sweep = clamp01((t - 0.7) / 1.0) * Math.PI * 2;
    LOGO_DRAW: {
      if (sweep <= 0) break LOGO_DRAW;
      const pop = clamp01((t - 1.55) / 0.25);
      const scale = pop > 0 && pop < 1 ? 1 + 0.12 * Math.sin(pop * Math.PI) : 1;
      logo(f, th, t, LOGO_CX, LOGO_CY, scale, (x, y) => (logoIsRing(x, y) ? th.accent : th.text),
        (x, y) => (logoIsRing(x, y) ? logoAngle(x, y) <= sweep : pop > 0));
    }
    // Trails from the wingtips.
    for (let k = 1; k <= 14; k++) {
      const q = clamp01((t - k * 0.035) / 1.7);
      const ty = 380 - 520 * ease(q) + 20;
      const tx = W / 2 + 36 * Math.sin(q * Math.PI * 1.6);
      const c = mix(th.accent, th.canvas, k / 14);
      f.px(tx - 58, ty, c); f.px(tx + 58, ty, c);
      f.px(tx - 57, ty + 1, c); f.px(tx + 57, ty + 1, c);
    }
    if (p < 1) bird(f, th, bx, by, flap(t, 18, 0.22), 1, th.text);
    loadingBar(f, th, (t - 1.8) / 1.1, 236);
  }

  // B: the quetzal flies at you over a scrolling ground grid, fills the
  // screen as it passes overhead, a flash, then the logo rings out.
  function flyby(f, th, t) {
    f.fill(th.canvas);
    const horizon = 196;
    // Ground: converging lines plus rows that slide toward the viewer.
    for (let k = -7; k <= 7; k++) {
      for (let y = horizon; y < H; y += 1) {
        const d = (y - horizon) / (H - horizon);
        f.px(W / 2 + k * 14 * (0.15 + d * 3.2), y, th.line);
      }
    }
    for (let k = 0; k < 8; k++) {
      const z = ((k + (t * 2.2) % 1) / 8);
      const y = horizon + Math.pow(z, 2.2) * (H - horizon);
      f.rect(0, y, W, 1, mix(th.canvas, th.line, 0.4 + z));
    }
    for (const s of STARS) if (s.y < horizon - 4) f.px(s.x, s.y, mix(th.canvas, th.muted, 0.5 + 0.5 * Math.sin(t * s.s + s.p)));
    const p = clamp01(t / 1.6);
    if (p < 1) {
      const scale = 0.12 * Math.pow(22, Math.pow(p, 1.6));
      const y = 150 - 260 * Math.pow(p, 3);
      // Its shadow on the ground.
      const sh = 0.1 + 0.6 * p;
      f.mask(BIRD, W / 2, horizon + 18 + 110 * Math.pow(p, 1.5), sh, sh * 0.28, th.line);
      bird(f, th, W / 2, y, scale * flap(t, 16, 0.15), scale, th.text);
    }
    const flash = clamp01(1 - (t - 1.55) / 0.3);
    if (t > 1.55 && flash > 0) f.rect(0, 0, W, H, mix(th.canvas, th.accent, flash * 0.9));
    if (t > 1.6) {
      for (let k = 0; k < 3; k++) {
        const r = (t - 1.6 - k * 0.18) * 140;
        if (r > 0 && r < 190) f.ring(LOGO_CX, LOGO_CY, r, mix(th.accent, th.canvas, r / 190));
      }
      logo(f, th, t, LOGO_CX, LOGO_CY, 1, th.text);
      loadingBar(f, th, (t - 1.9) / 1.0, 236);
    }
  }

  // C: dawn. A banded sky, a flock in V formation crossing it, and the
  // logo rising over the hills like the sun.
  const HILLS = (() => {
    const r = rng(3), a = [];
    for (let x = 0; x < W; x++) a.push(0);
    for (const [amp, f0, ph] of [[10, 0.026, r() * 6], [6, 0.061, r() * 6], [3, 0.13, r() * 6]])
      for (let x = 0; x < W; x++) a[x] += amp * Math.sin(x * f0 + ph);
    return a;
  })();
  function dawn(f, th, t) {
    const ground = 222;
    for (let y = 0; y < H; y++) {
      const sky = mix(th.canvas, th.accent, Math.pow(y / ground, 2.4) * 0.55);
      f.rect(0, y, W, 1, y < ground ? sky : th.canvas);
    }
    for (const s of STARS) if (s.y < 110) f.px(s.x, s.y, mix(th.canvas, th.text, (1 - t / 2.4) * (0.5 + 0.5 * Math.sin(t * s.s + s.p))));
    const rise = ease(clamp01((t - 0.3) / 1.6));
    const ly = 290 - (290 - LOGO_CY) * rise;
    logo(f, th, t, LOGO_CX, ly, 1, (x, y) => (logoIsRing(x, y) ? th.accent : th.text), (x, y, X, Y) => Y < ground + HILLS[X] - 8);
    // Hills in front.
    for (let x = 0; x < W; x++) {
      const top = ground - 8 + HILLS[x];
      f.rect(x, top, 1, H - top, th.surface);
      f.px(x, top, th.line);
    }
    // The flock climbs past the logo: a leader and four behind it in a V.
    const p = clamp01(t / 2.6);
    const lx = 52 + 40 * p, lyb = 330 - 460 * p;
    const flock = [[0, 0, 0.5], [-30, 34, 0.32], [30, 34, 0.32], [-56, 62, 0.24], [56, 62, 0.24]];
    flock.forEach(([dx, dy, s], i) => {
      // Rotate the V to the flight direction (up and to the right).
      bird(f, th, lx + dx, lyb + dy, s * flap(t + i * 0.37, 15, 0.3), s, mix(th.canvas, th.text, 0.7 + 0.3 * (i === 0)));
    });
    loadingBar(f, th, (t - 1.9) / 1.0, 290);
  }


  // ---- More startup ideas -------------------------------------------------

  // The wordmark alone, cut out of the original logo (rows 30-50).
  const WORD = (() => {
    const top = 30, h = 21, bits = new Uint8Array(LOGO.w * h);
    for (let y = 0; y < h; y++)
      for (let x = 0; x < LOGO.w; x++) {
        const sy = y + top;
        bits[y * LOGO.w + x] = LOGO.bits[sy * LOGO.w + x] && !logoIsRing(x, sy) ? 1 : 0;
      }
    return { w: LOGO.w, h, bits };
  })();
  const WORD_DEPTH = depthFromTop(WORD);
  // The wordmark: chrome colour art, or the original pixels with a keyline.
  const WORD_CHROME = chromeWord(WORD, 2);
  function word(f, th, x, y, s, color, keep) {
    if (touched) {
      f.sprite(WORD_CHROME, x, y, s / 2, s / 2, keep);
      return;
    }
    for (const [dx, dy] of [[-1, 0], [1, 0], [0, -1], [0, 1], [1, 1]])
      f.mask(WORD, x + dx, y + dy, s, s, th.canvas, keep);
    f.mask(WORD, x, y, s, s, color, keep);
  }
  // Outline points of the quetzal, in order around it: the constellation.
  const BIRD_POINTS = (() => {
    const pts = [];
    for (let y = 0; y < BIRD.h; y++)
      for (let x = 0; x < BIRD.w; x++) {
        if (!BIRD.bits[y * BIRD.w + x]) continue;
        const edge = [[1, 0], [-1, 0], [0, 1], [0, -1]].some(([dx, dy]) => {
          const X = x + dx, Y = y + dy;
          return X < 0 || Y < 0 || X >= BIRD.w || Y >= BIRD.h || !BIRD.bits[Y * BIRD.w + X];
        });
        if (edge) pts.push([x, y, Math.atan2(y - 60, x - 62)]);
      }
    pts.sort((a, b) => a[2] - b[2]);
    const out = [];
    for (let i = 0; i < pts.length; i += Math.ceil(pts.length / 26)) out.push(pts[i]);
    return out;
  })();

  // D: warp. Stars stream out of the centre faster and faster, the
  // quetzal bursts out of the vanishing point, the stars stop dead and
  // the logo is there.
  function warp(f, th, t) {
    f.fill(th.canvas);
    const speed = t < 1.3 ? Math.pow(t / 1.3, 2) : Math.max(0, 1 - (t - 1.3) * 4);
    STARS.forEach((st, i) => {
      const a = st.p * 1.7 + i;
      const r0 = ((st.x / W) * 180 + t * 40 + t * t * 260 * (0.5 + st.s / 6)) % 200;
      const len = 2 + speed * 26;
      const c = mix(th.line, th.text, Math.min(1, r0 / 120));
      f.line(W / 2 + Math.cos(a) * r0, 150 + Math.sin(a) * r0,
        W / 2 + Math.cos(a) * (r0 + len), 150 + Math.sin(a) * (r0 + len), c);
    });
    const p = clamp01((t - 0.6) / 0.9);
    if (p > 0 && p < 1) {
      const sc = 0.05 + 2.4 * Math.pow(p, 2.2);
      bird(f, th, W / 2, 150 - 40 * Math.pow(p, 3), sc * flap(t, 20, 0.2), sc, th.text);
    }
    if (t > 1.45) {
      const r = (t - 1.45) * 220;
      if (r < 200) f.ring(LOGO_CX, LOGO_CY, r, mix(th.text, th.canvas, r / 200));
      logo(f, th, t, LOGO_CX, LOGO_CY, 1, th.text);
      loadingBar(f, th, (t - 1.8) / 1.0, 236);
    }
  }

  // E: HUD. A radar sweeps a reticle, a blip crosses it (the quetzal, seen
  // from far above), corner brackets close in and lock on, and the logo is
  // scanned in line by line.
  function hud(f, th, t) {
    f.fill(th.canvas);
    const cx = W / 2, cy = LOGO_CY, R = 78;
    for (const r of [R, R - 26, R - 52]) f.ring(cx, cy, r, th.line);
    for (let k = 0; k < 36; k++) {
      const a = (k / 36) * Math.PI * 2, l = k % 9 === 0 ? 8 : 3;
      f.line(cx + Math.cos(a) * (R + 3), cy + Math.sin(a) * (R + 3), cx + Math.cos(a) * (R + 3 + l), cy + Math.sin(a) * (R + 3 + l), th.muted);
    }
    f.rect(cx - R - 14, cy, 2 * R + 28, 1, th.line);
    f.rect(cx, cy - R - 14, 1, 2 * R + 28, th.line);
    const sweep = t * 3.2;
    for (let k = 0; k < 10; k++) {
      const a = sweep - k * 0.05;
      f.line(cx, cy, cx + Math.cos(a) * R, cy + Math.sin(a) * R, mix(th.accent, th.canvas, k / 10));
    }
    // The blip: a small quetzal crossing the scope.
    if (t < 1.7) {
      const bx = cx - 90 + t * 100, by = cy + 40 - t * 50;
      bird(f, th, bx, by, 0.22 * flap(t, 18, 0.25), 0.22, th.good, false);
    }
    const lock = ease(clamp01((t - 0.9) / 0.7));
    const bx0 = 6 + (cx - 60 - 6) * lock, by0 = 6 + (cy - 52 - 6) * lock;
    const bx1 = W - 7 - (W - 7 - (cx + 60)) * lock, by1 = H - 7 - (H - 7 - (cy + 52)) * lock;
    const bc = lock >= 1 ? th.accent : th.muted;
    for (const [x, y, sx, sy] of [[bx0, by0, 1, 1], [bx1, by0, -1, 1], [bx0, by1, 1, -1], [bx1, by1, -1, -1]]) {
      f.rect(sx > 0 ? x : x - 11, y, 12, 1, bc); f.rect(sx > 0 ? x : x - 1, sy > 0 ? y : y - 11, 2, 12, bc);
      f.rect(sx > 0 ? x : x - 11, sy > 0 ? y : y - 1, 12, 2, bc);
    }
    if (t > 1.6) {
      const row = (t - 1.6) * 160;
      logo(f, th, t, LOGO_CX, LOGO_CY, 1, th.text, (x, y) => y < row);
      if (row < 90) f.rect(cx - 50, cy - 43 + row, 100, 1, th.accent);
    }
    loadingBar(f, th, (t - 1.9) / 1.0, 250);
  }

  // F: constellation. Stars light up one by one along the quetzal's
  // outline and join into it, the figure fills in and takes off, and the
  // stars it leaves behind become the ring of the logo.
  function constellation(f, th, t) {
    f.fill(th.canvas);
    for (const st of STARS) f.px(st.x, st.y, mix(th.line, th.muted, 0.5 + 0.5 * Math.sin(t * st.s + st.p)));
    const ox = W / 2 - 62, oy = 150 - 60;
    const fly = clamp01((t - 1.7) / 0.8);
    const lift = 260 * Math.pow(fly, 2);
    const shown = clamp01(t / 1.1) * BIRD_POINTS.length;
    if (fly < 1) {
      if (t > 1.2) {
        const fill = clamp01((t - 1.2) / 0.4);
        bird(f, th, W / 2, 150 - lift, flap(Math.max(0, t - 1.7), 18, 0.22 * (fly > 0)), 1,
          mix(th.canvas, th.text, fill), fill >= 1);
      }
      for (let i = 0; i < shown; i++) {
        const [x, y] = BIRD_POINTS[i];
        const [nx, ny] = BIRD_POINTS[(i + 1) % BIRD_POINTS.length];
        if (i + 1 < shown) f.line(ox + x, oy + y - lift, ox + nx, oy + ny - lift, mix(th.canvas, th.accent, 0.6 * (1 - fly)));
        const st = mix(th.accent, th.text, 0.5 + 0.5 * Math.sin(t * 9 + i));
        f.rect(ox + x - 1, oy + y - lift, 3, 1, st); f.rect(ox + x, oy + y - 1 - lift, 1, 3, st);
      }
    }
    if (t > 1.8) {
      const sweep = clamp01((t - 1.8) / 0.6) * Math.PI * 2;
      logo(f, th, t, LOGO_CX, LOGO_CY, 1, (x, y) => (logoIsRing(x, y) ? th.accent : th.text),
        (x, y) => (logoIsRing(x, y) ? logoAngle(x, y) <= sweep : t > 2.3));
      loadingBar(f, th, (t - 2.2) / 0.9, 236);
    }
  }

  // ---- Logo studies --------------------------------------------------------
  // Each keeps the original SUPREN wordmark and builds a new mark round it.

  // Wingmark: the quetzal spread over the wordmark like an arch.
  function logoWing(f, th, t) {
    f.fill(th.canvas);
    bird(f, th, W / 2, 104, 1.3, 1.1, th.text);
    word(f, th, W / 2, 186, 1.6, th.text);
    f.rect(36, 208, 168, 1, th.line);
    f.rect(W / 2 - 18, 208, 36, 1, th.accent);
  }
  // Saturn: a tilted orbit passes behind the letters and in front of them,
  // a satellite riding it.
  function logoOrbit(f, th, t) {
    f.fill(th.canvas);
    const cx = W / 2, cy = 150, rx = 104, ry = 26, tilt = -0.18;
    const at = (a) => [cx + Math.cos(a) * rx * Math.cos(tilt) - Math.sin(a) * ry * Math.sin(tilt),
      cy + Math.cos(a) * rx * Math.sin(tilt) + Math.sin(a) * ry * Math.cos(tilt)];
    const arc = (from, to, c) => {
      for (let a = from; a < to; a += 0.01) { const [x, y] = at(a); f.px(x, y, c); f.px(x, y + 1, c); }
    };
    arc(Math.PI, Math.PI * 2, mix(th.canvas, th.accent, 0.5));
    word(f, th, cx, cy, 1.8, th.text);
    arc(0, Math.PI, th.accent);
    const sa = t * 1.6;
    const [sx, sy] = at(sa);
    if (Math.sin(sa) > 0 || Math.abs(sx - cx) > 86) f.rect(sx - 2, sy - 1, 5, 4, th.text);
    for (const st of STARS.slice(0, 24)) f.px(st.x, st.y, mix(th.line, th.text, 0.5 + 0.5 * Math.sin(t * st.s + st.p)));
  }
  // Ground station: flight-HUD brackets and ticks round the wordmark, a
  // small quetzal as the aircraft symbol.
  function logoHud(f, th, t) {
    f.fill(th.canvas);
    const cx = W / 2, cy = 160;
    word(f, th, cx, cy, 1.6, th.text);
    for (const [x, y, sx, sy] of [[32, 120, 1, 1], [208, 120, -1, 1], [32, 200, 1, -1], [208, 200, -1, -1]]) {
      f.rect(sx > 0 ? x : x - 13, y, 14, 2, th.accent);
      f.rect(sx > 0 ? x : x - 1, sy > 0 ? y : y - 13, 2, 14, th.accent);
    }
    for (let k = -5; k <= 5; k++) f.rect(cx + k * 12, 210, 1, k % 5 === 0 ? 7 : 4, th.muted);
    f.rect(cx - 66, 210, 133, 1, th.line);
    f.rect(cx - 1, 212 + 4 * Math.sin(t * 2), 3, 3, th.accent);
    bird(f, th, cx, 96, 0.34, 0.34, th.text);
    f.ring(cx, 96, 24, th.line);
  }
  // Patch: a mission-badge hexagon, the quetzal huge behind, the wordmark
  // reversed out of an accent banner.
  function logoPatch(f, th, t) {
    f.fill(th.canvas);
    const cx = W / 2, cy = 150;
    const hex = (r) => {
      const p = [];
      for (let k = 0; k < 6; k++) { const a = Math.PI / 6 + (k * Math.PI) / 3; p.push([cx + Math.cos(a) * r, cy + Math.sin(a) * r]); }
      return p;
    };
    const fillHex = (r, c) => {
      const p = hex(r);
      for (let y = cy - r; y <= cy + r; y++) {
        const xs = [];
        for (let k = 0; k < 6; k++) {
          const [x0, y0] = p[k], [x1, y1] = p[(k + 1) % 6];
          if ((y >= y0) !== (y >= y1)) xs.push(x0 + ((y - y0) * (x1 - x0)) / (y1 - y0));
        }
        if (xs.length >= 2) f.rect(Math.min(...xs), y, Math.abs(xs[1] - xs[0]), 1, c);
      }
    };
    fillHex(100, th.accent);
    fillHex(96, th.canvas);
    fillHex(91, th.line);
    fillHex(89, th.surface);
    bird(f, th, cx, cy - 8, 1.25, 1.25, mix(th.surface, th.text, 0.55));
    f.rect(cx - 104, cy + 18, 208, 30, th.accent);
    f.rect(cx - 104, cy + 18, 208, 1, th.text);
    f.mask(WORD, cx, cy + 33, 1.4, 1, th.canvas);
    for (const [x, y] of [[cx - 60, cy - 58], [cx + 58, cy - 40], [cx + 48, cy + 66]]) {
      const g = Math.max(0, Math.sin(t * 2.6 + x));
      const l = 1 + Math.round(3 * g);
      f.rect(x - l, y, 2 * l + 1, 1, th.text); f.rect(x, y - l, 1, 2 * l + 1, th.text);
    }
  }

  const CONCEPTS = {
    orbit: [orbit, 3.4], flyby: [flyby, 3.2], dawn: [dawn, 3.4],
    warp: [warp, 3.0], hud: [hud, 3.2], constellation: [constellation, 3.4],
    "logo-wing": [logoWing, 60], "logo-orbit": [logoOrbit, 60], "logo-hud": [logoHud, 60], "logo-patch": [logoPatch, 60],
  };

  let theme = null;
  window.setStartupTheme = (th) => {
    theme = Object.fromEntries(Object.entries(th).map(([k, v]) => [k, c444(v)]));
  };

  const players = [];
  for (const canvas of document.querySelectorAll("canvas[data-concept]")) {
    const [draw, length] = CONCEPTS[canvas.dataset.concept];
    const frame = new Frame(canvas.getContext("2d"));
    const player = { draw, length, frame, start: performance.now(), canvas };
    players.push(player);
    const button = document.getElementById("replay-" + canvas.dataset.concept);
    if (button) button.addEventListener("click", () => (player.start = performance.now()));
  }
  const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  function tick(now) {
    if (theme) for (const p of players) {
      // Play, hold the last frame 1.2 s, play again.
      const t = still ? p.length : ((now - p.start) / 1000) % (p.length + 1.2);
      p.draw(p.frame, theme, Math.min(t, p.length));
      p.frame.show();
    }
    requestAnimationFrame(tick);
  }
  requestAnimationFrame(tick);
})();
