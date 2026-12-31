// La buée d'un miroir de douche : son voile, ses gouttes et le passage de la main. Partagée par
// l'animation « Buée » et par les deux effets du diaporama. `p` se mesure en hauteurs d'écran, depuis
// le coin haut gauche.

// Ce qui change la vue en un point : déviation des gouttes, part couverte, reflet, trace nette.
struct Wet { off: vec2f, cover: f32, shine: f32, trail: f32 };
fn lens(e: vec2f, r: f32, w: ptr<function, Wet>) {
  let l = length(e) / r; if (l > 1.0) { return; }
  let k = smoothstep(1.0, 1.0 - 2.5 * px() / r, l); (*w).off = -e * (1.6 + 2.2 * l * l); (*w).cover = max((*w).cover, k);
  // Bord sombre en haut, reflet de la lampe, liseré clair en bas.
  let y = e.y / r; (*w).shine = k * (0.75 * smoothstep(0.42, 0.10, length(e / r - vec2f(-0.32, -0.42))) + 0.34 * smoothstep(0.55, 0.95, l) * smoothstep(0.1, 0.8, y) - 0.42 * smoothstep(0.45, 1.0, l) * smoothstep(0.2, -0.7, y));
}
// Gouttes posées : `n` par hauteur, une case sur `rare`.
fn beads(p: vec2f, n: f32, some: f32, s: f32, w: ptr<function, Wet>) {
  let q = p * n; let id = floor(q); let h = hash2(id + s); if (h.x > some) { return; }
  let g = hash2(id + s + 37.0); let r = (0.10 + 0.26 * g.y * g.y) / n * (0.88 + 0.12 * sin(u.time * 0.4 + h.y * 40.0)); let m = (id + 0.5 + (g - 0.5) * 0.44) / n;
  lens((p - m) * vec2f(1.0, 0.90 + 0.2 * h.y), r, w);
}
// Gouttes qui coulent : elles s'accrochent, puis glissent d'un coup sur les temps.
fn runs(p: vec2f, n: f32, s: f32, some: f32, w: ptr<function, Wet>) {
  let x = p.x * n; let id = floor(x); let h = hash2(vec2f(id, s)); let g = hash2(vec2f(id, s + 11.0)); let pace = 0.045 + 0.075 * h.y;
  let t = u.time * pace + h.x * 9.0; let turn = floor(t); if (hash(vec2f(id + 0.5, turn + s)) > some) { return; }
  let k = fract(t); let y = -0.10 + 1.32 * (k + 0.055 * sin(k * 31.0 + g.x * 6.0) * (1.0 - k)); let r = (0.13 + 0.09 * g.y) / n;
  let sway = (g.x - 0.5) * 0.42 + 0.10 * sin(p.y * 13.0 + g.y * 20.0) + 0.05 * sin(p.y * 37.0 + g.x * 9.0); let mid = (id + 0.5 + sway) / n; let e = vec2f(p.x - mid, p.y - y);
  // Derrière elle, un filet net qui se referme, et quelques perles.
  if (e.y < 0.0) {
    let old = -e.y / 0.62; let wide = r * mix(0.85, 0.35, clamp(old, 0.0, 1.0)); let line = smoothstep(wide, wide * 0.45, abs(e.x)) * clamp(1.0 - old, 0.0, 1.0); (*w).trail = max((*w).trail, line);
    let c = floor(p.y * 46.0); let b = hash2(vec2f(c, id + turn * 7.0)); if (b.x < 0.55 * (1.0 - old)) { lens(vec2f(e.x - (b.y - 0.5) * r * 0.6, (fract(p.y * 46.0) - 0.5) / 46.0), r * (0.22 + 0.25 * b.y), w); }
  }
  lens(e * vec2f(1.0, select(0.62, 1.0, e.y > 0.0)), r, w);
}
// Le voile : plus épais en haut, il monte et respire avec les graves.
fn veil(p: vec2f) -> f32 {
  let drift = vec2f(0.05 * sin(u.time * 0.11), u.time * 0.022); let a = fbm(p * 2.1 + drift); let b = noise(p * 7.0 + drift * 2.6 + 9.0);
  let r = length(p - vec2f(ratio() * 0.5, 0.55)); let puff = exp(-pow((r - u.shape.w * 1.5) * 6.0, 2.0)) * exp(-u.shape.w * 3.0);
  return clamp(0.70 + 0.62 * (a - 0.47) + 0.16 * (b - 0.5) + 0.16 * (0.45 - p.y) - 0.07 * u.level1.x + 0.20 * puff * u.look.y, 0.45, 1.0);
}
// Grain de la condensation : des milliers de perles trop fines pour se détacher.
fn dew(p: vec2f) -> f32 { let q = p * 210.0; let id = floor(q); let h = hash2(id); return h.y * smoothstep(0.46, 0.18, length(fract(q) - 0.5 - (h - 0.5) * 0.4)); }

// Le passage de la main : part effacée, puis l'eau repoussée sur les bords.
struct Wipe { clear: f32, rim: f32 };
const HOLD = 3.1; const BACK = 7.2;
// `ago` : secondes depuis que la main est passée ici ; `d` : distance au bord de sa trace, négative
// dedans ; `along` et `across` : repère de son geste.
fn passed(ago: f32, d: f32, along: f32, across: f32, p: vec2f, w: ptr<function, Wipe>) {
  // Trop loin de la trace, ou la buée déjà revenue : rien à voir.
  if (ago < 0.0 || d > 0.07 || ago > BACK + 0.85) { return; }
  // Les doigts laissent des filets, la buée revient par plaques en partant des bords.
  let film = 0.30 * smoothstep(0.45, 0.85, noise(vec2f(across * 85.0, along * 2.2))) + 0.12 * smoothstep(0.55, 0.9, noise(vec2f(across * 210.0, along * 5.0)));
  let ragged = d + 0.020 * (noise(p * 26.0) - 0.5) + 0.012 * (noise(vec2f(across * 60.0, along * 3.0)) - 0.5); let k = smoothstep(0.004, -0.010, ragged);
  let back = smoothstep(HOLD, BACK, ago + 1.7 * (noise(p * 5.0) - 0.5) + 1.3 * smoothstep(-0.10, 0.0, d)); let on = k * (1.0 - back) * smoothstep(0.0, 0.05, ago);
  (*w).clear = max((*w).clear, on * (1.0 - film)); (*w).rim = max((*w).rim, exp(-abs(ragged) * 120.0) * (1.0 - back) * smoothstep(0.02, 0.10, ago));
}
fn wiped(p: vec2f, t: f32, turn: f32, mid: vec2f) -> Wipe {
  var w = Wipe(0.0, 0.0); if (t > BACK + 3.4) { return w; }
  let r = ratio(); let h = hash2(vec2f(turn, 5.0)); let what = i32(turn) % 3;
  if (what == 0) {
    // En entier : quatre allers-retours, de haut en bas.
    let long = 2.7; for (var i = 0; i < 4; i++) {
      let k = f32(i); let x = p.x / r; let go_ = select(1.0 - x, x, i % 2 == 0); let y = 0.125 + 0.25 * k + 0.030 * sin(x * 3.1 + k * 2.0 + h.x * 6.0) + 0.03 * (x - 0.5); let s = go_ * go_ * (3.0 - 2.0 * go_);
      passed(t - (k + mix(go_, s, -0.35)) * long / 4.0, abs(p.y - y) - 0.142, x * r, p.y - y, p, &w);
    }
  } else if (what == 1) {
    // En partie : un grand arc, aller et retour, comme un essuie-glace.
    let c = vec2f(r * (0.40 + 0.20 * h.x), 1.16); let e = p - c; let l = length(e); let a = atan2(e.x, -e.y); let wide = 0.95; let k = (a / wide + 1.0) * 0.5; if (k < -0.02 || k > 1.02) { return w; }
    passed(t - 0.95 * k, max(abs(l - 0.90) - 0.125, abs(a) * l - wide * l), a * l, l, p, &w); passed(t - 0.95 - 0.95 * (1.0 - k), max(abs(l - 0.67) - 0.125, abs(a) * l - wide * l), a * l, l, p, &w);
  } else {
    // En partie : la main frotte en rond, et le trou s'agrandit.
    let e = (p - mid) * vec2f(0.78, 1.0); let l = length(e); let a = atan2(e.y, e.x); let size = 0.34; let k = l / size; let ago = t - 0.25 - 1.7 * k * k;
    // Des traits de travers, comme une main qui tourne sans suivre un cercle parfait.
    let u_ = e + 0.045 * vec2f(sin(e.y * 9.0 + h.x * 6.0), cos(e.x * 8.0 + h.y * 6.0)); passed(ago, l - size, length(u_ - 0.05) * 3.0, length(u_) + 0.05 * sin(a * 2.0 + h.x * 6.0) * k, p, &w);
  }
  return w;
}
// Eau chassée par la main : elle dégouline sous le bord d'une trace. `y0` : hauteur de ce bord.
fn drip(p: vec2f, y0: f32, t: f32, s: f32, w: ptr<function, Wet>) {
  if (t < 0.0 || p.y < y0 - 0.02) { return; }
  let n = 9.0; let id = floor(p.x * n); let h = hash2(vec2f(id, s + 3.0)); if (h.x > 0.42) { return; }
  let long = (0.10 + 0.55 * h.y) * (1.0 - exp(-max(t - h.x * 1.4, 0.0) * (0.35 + 0.5 * h.y))); let e = vec2f(p.x - (id + 0.3 + 0.4 * h.y) / n - 0.004 * sin(p.y * 40.0 + h.x * 9.0), p.y - y0 - long); let r = 0.0085 + 0.005 * h.y;
  if (e.y < 0.0) { (*w).trail = max((*w).trail, smoothstep(r * 0.75, r * 0.3, abs(e.x)) * smoothstep(9.0, 5.0, t)); } if (long > 0.012) { lens(e * vec2f(1.0, select(0.6, 1.0, e.y > 0.0)), r * smoothstep(9.0, 7.0, t), w); }
}
