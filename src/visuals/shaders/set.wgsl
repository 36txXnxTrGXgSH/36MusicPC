// Un téléviseur à tube : son signal qui grésille, son verre bombé, son meuble. La scène qui s'en sert
// fournit `signal(q, ch)` : l'image d'une chaîne, `q` de (0, 0) en haut à gauche à (1, 1) ; `mood(ch)` :
// la lumière qu'elle répand ; `pick(id, h, x)` : ce que montre un poste du mur.
const LINES = 250.0;
// Force du brouillage : un fond qui suit les aigus, un sursaut aux coups forts et aux changements.
fn rough() -> f32 { return clamp((0.10 + 0.22 * u.up.z + 0.42 * u.up.y + 0.75 * u.ahead.y + 0.9 * exp(-since() * 5.5)) * u.look.y, 0.0, 1.6); }
fn ticks(rate: f32) -> f32 { return floor(u.time * rate); }
fn snow(q: vec2f, seed: f32) -> f32 { let g = floor(q * vec2f(LINES * 1.25, LINES)); return hash(g * 0.73 + vec2f(ticks(24.0) * 7.0 + seed * 31.0, ticks(24.0) * 3.0)); }
// L'image reçue : lignes déchirées, image qui saute, fantôme, neige. `k` : brouillage, `cut` : 1 au
// moment où la chaîne change.
fn received(q0: vec2f, ch: f32, k: f32, cut: f32) -> vec3f {
  var q = q0; let t = ticks(24.0); let line = floor(q.y * LINES);
  let slab = floor(q.y * 9.0 + 3.0 * hash(vec2f(t, 2.0))); let torn = step(1.0 - 0.30 * k, hash(vec2f(slab, t))) * (hash(vec2f(slab + 40.0, t)) - 0.5);
  q.x += (hash(vec2f(line, t)) - 0.5) * 0.007 * k + torn * 0.13 * k + 0.004 * sin(q.y * 9.0 + u.time * 2.0) + 0.05 * k * exp(-(1.0 - q.y) * 26.0);
  // L'image décroche et roule, puis se recale.
  let slip_ = cut * 0.9 + 0.55 * u.ahead.y * k; let y = q.y + slip_ * (0.7 + 0.3 * sin(u.time * 9.0)); q.y = fract(y); let bar_ = smoothstep(0.035, 0.010, min(q.y, 1.0 - q.y)) * step(0.02, slip_);
  let a = signal(q, ch); let b = signal(q - vec2f(0.010 + 0.022 * k, 0.0), ch); var c = vec3f(mix(a.r, b.r, 0.75), a.g, mix(a.b, b.b, 0.35)) + b * 0.10;
  let n = snow(q0, ch); let s = clamp(0.09 + 0.30 * k + cut, 0.0, 1.0); c = mix(c * (0.90 + 0.25 * n), vec3f(n * n * 1.05), s * s * 0.95);
  // Une barre de brouillage remonte l'écran.
  let hum = exp(-pow((fract(q0.y - u.time * 0.13) - 0.5) * 7.0, 2.0)); c = c * (1.0 + 0.20 * hum) + 0.10 * hum * n * (0.5 + k);
  return c * (1.0 - 0.92 * bar_);
}
// Lignes et points lumineux du tube, à la taille où il est montré. `tall` : sa hauteur, l'écran valant 1.
fn phosphor(c: vec3f, q: vec2f, at: vec2f, tall: f32) -> vec3f {
  let n = min(LINES, floor(tall * u.size.y / 3.0)); let y = fract(q.y * n) - 0.5; let l = luma(c); let line = exp(-y * y * mix(13.0, 5.0, clamp(l, 0.0, 1.0)));
  let m = max(1.0, round(tall * u.size.y / 950.0)); let s = i32(floor(at.x / m)) % 3; let mask = select(select(vec3f(0.72, 0.72, 1.32), vec3f(0.72, 1.32, 0.72), s == 1), vec3f(1.32, 0.72, 0.72), s == 0);
  return c * mask * (0.42 + 0.95 * line) * (0.97 + 0.03 * sin(u.time * 75.0));
}
// Bords bombés du tube : `p` depuis le milieu de l'écran, `half_` ses demi-dimensions.
fn bulge(p: vec2f, half_: vec2f) -> vec2f { let s = p / half_; return s * (1.0 + vec2f(0.050, 0.062) * s.yx * s.yx); }
fn tube(s: vec2f, half_: vec2f) -> f32 { return box(s * half_, half_, 0.13 * half_.y * 2.0); }
// Tout l'écran, verre compris. `glare` : une fenêtre et la pièce s'y reflètent.
fn lit_tube(p: vec2f, half_: vec2f, at: vec2f, ch: f32, k: f32, cut: f32, power: f32, glare: f32) -> vec3f {
  let s = bulge(p, half_); let q = vec2f(s.x, -s.y) * 0.5 + 0.5; var c = vec3f(0.018, 0.021, 0.022);
  if (power > 0.02) {
    // À l'allumage, un trait s'ouvre en image.
    let open_ = smoothstep(0.0, 1.0, power); let z = vec2f(0.5, 0.5) + (q - 0.5) / vec2f(mix(0.6, 1.0, open_), mix(0.02, 1.0, open_ * open_)); let in_ = step(abs(z.x - 0.5), 0.5) * step(abs(z.y - 0.5), 0.5);
    c += phosphor(received(clamp(z, vec2f(0.0), vec2f(1.0)), ch, k, cut), q, at, half_.y * 2.0) * in_ * (1.0 + 2.0 * (1.0 - open_));
  }
  let r = length(s * vec2f(0.72, 0.72)); c *= 1.0 - 0.42 * smoothstep(0.55, 1.05, r);
  let g = p / half_.y; let win = max(abs(g.x + 0.62 + 0.10 * g.y) - 0.20, abs(g.y - 0.52 - 0.12 * g.x) - 0.22); let cross_ = min(abs(g.x + 0.62 + 0.10 * g.y), abs(g.y - 0.52 - 0.12 * g.x)); c += vec3f(0.55, 0.66, 0.80) * smoothstep(0.03, -0.02, win) * smoothstep(0.010, 0.022, cross_) * 0.055 * glare;
  return c + vec3f(0.80, 0.86, 0.92) * smoothstep(0.93, 1.03, max(abs(s.x), abs(s.y))) * 0.05 * glare;
}
fn wood(p: vec2f, seed: f32) -> vec3f { let w = p * vec2f(1.6, 9.0) + seed; let ring = fract(noise(w * vec2f(1.0, 0.55)) * 4.0 + 0.7 * noise(w * vec2f(5.0, 7.0))); return mix(vec3f(0.30, 0.155, 0.070), vec3f(0.50, 0.285, 0.140), smoothstep(0.1, 0.9, ring)) * (0.86 + 0.22 * noise(p * vec2f(12.0, 330.0) + seed)); }
fn knob(p: vec2f, r: f32, turn_: f32, light: vec3f) -> vec4f {
  let l = length(p); let a = covered(l - r); if (l > r * 1.8) { return vec4f(0.0); } let shade = smoothstep(r * 1.7, r * 0.8, length(p + vec2f(-0.15, 0.30) * r)) * 0.6; let e = rot(-turn_) * p; let ridge = 0.84 + 0.16 * sin(atan2(p.y, p.x) * 30.0 - turn_ * 30.0) * smoothstep(0.72, 0.80, l / r); var c = vec3f(0.80, 0.77, 0.70) * ridge * (0.55 + 0.55 * dot(p / r, vec2f(-0.45, 0.75)) + 0.35);
  c = mix(c, vec3f(0.93, 0.90, 0.82) * (0.78 + 0.35 * dot(p / r, vec2f(0.4, -0.7))), covered(l - r * 0.70)); c = mix(c, vec3f(0.12), covered(box(e - vec2f(0.0, r * 0.42), vec2f(r * 0.055, r * 0.22), 0.0))); return vec4f(mix(vec3f(0.0), c * light, a), max(a, shade));
}
// Le meuble autour de l'écran : bois verni, cadre sombre, colonne de réglages. `half_` : l'écran ;
// `side` : largeur de la colonne. Rend la couleur et la part couverte.
fn cabinet(p: vec2f, half_: vec2f, side: f32, light: vec3f, glow: vec3f, seed: f32, paint: vec3f, painted: f32) -> vec4f {
  let rim = half_.y * 0.115; let mid = vec2f(side * 0.5, 0.0); let whole_ = vec2f(half_.x + rim + side * 0.5, half_.y + rim); let d = box(p - mid, whole_, half_.y * 0.13); if (d > 0.003) { return vec4f(0.0); }
  let e = p - mid; var body = mix(wood(p / half_.y * 0.42, seed), paint, painted); let gloss = smoothstep(-rim * 0.55, 0.0, d); body *= 0.62 + 0.30 * smoothstep(-whole_.y, whole_.y, e.y) + 0.55 * gloss * smoothstep(0.2, 1.0, e.y / whole_.y); var c = body * light + body * 0.55 * smoothstep(-0.0030, -0.0006, d) * light;
  let s = bulge(p, half_); let ds = tube(s, half_); let edge = rim * 0.62; let mask = covered(ds - edge); let depth = clamp(ds / edge, 0.0, 1.0); let slope = normalize(p / half_ + 1e-4); let lit = 0.30 + 0.60 * clamp(-slope.y * 0.8 + 0.2, 0.0, 1.0);
  c = mix(c, vec3f(0.060, 0.056, 0.052) * (0.45 + lit) * light * (0.55 + 0.75 * depth) + glow * 0.14 * (1.0 - depth) * (1.0 - depth), mask); c = mix(c, vec3f(0.86, 0.80, 0.64) * light * (0.55 + 0.75 * lit), covered(abs(ds - edge) - half_.y * 0.007));
  if (side > 0.02) {
    let q = p - vec2f(half_.x + rim * 0.75 + side * 0.5, 0.0); let hb = vec2f(side * 0.44, half_.y * 0.94); let pan = box(q, hb, side * 0.08); c = mix(c, vec3f(0.115, 0.095, 0.080) * (0.8 + 0.4 * noise(q * 900.0)) * light, covered(pan)); c = mix(c, vec3f(0.86, 0.80, 0.64) * light * 0.75, covered(abs(pan) - half_.y * 0.005));
    // Haut-parleur : ses fentes tremblent avec les graves.
    let g = q + vec2f(0.0, half_.y * 0.44); let area = box(g, vec2f(side * 0.34, half_.y * 0.38), side * 0.04); let slot = abs(fract((g.y + 0.0035 * u.bass * sin(g.x / side * 9.0 + u.time * 40.0)) / half_.y * 15.0) - 0.5); c = mix(c, mix(vec3f(0.62, 0.50, 0.33), vec3f(0.030), smoothstep(0.30, 0.20, slot)) * light, covered(area));
    let r = side * 0.30; let n = u.eye.x; let k1 = knob(q - vec2f(0.0, half_.y * 0.66), r, (n - 1.0 + slip(0.0, 0.16, since())) * 0.785, light); c = mix(c, k1.rgb, k1.a); let k2 = knob(q - vec2f(0.0, half_.y * 0.23), r * 0.86, (u.energy - 0.5) * 3.6, light); c = mix(c, k2.rgb, k2.a);
    for (var i = 0; i < 8; i++) { let a = f32(i) * 0.785; let t = length(q - vec2f(0.0, half_.y * 0.66) - vec2f(sin(a), cos(a)) * r * 1.28) - r * 0.055; c = mix(c, vec3f(0.90, 0.86, 0.74) * light, covered(t)); }
    let led = length(q - vec2f(0.0, half_.y * 0.005)) - side * 0.040; c = mix(c, u.accent.rgb * (0.35 + 0.9 * u.beat), covered(led)); c += u.accent.rgb * exp(-max(led, 0.0) * 120.0) * 0.30 * u.beat;
  }
  return vec4f(c, covered(d));
}
// Antennes télescopiques posées sur le poste.
fn antenna(p: vec2f, tall: f32, light: vec3f) -> vec4f {
  let sway = 0.006 * sin(u.time * 3.0) * u.bass; var c = vec3f(0.0); var a = 0.0;
  for (var i = 0; i < 2; i++) { let s = select(-1.0, 1.0, i == 1); let tip = vec2f(s * tall * 0.80 + sway, tall * select(0.92, 1.05, i == 1)); let t = clamp(dot(p, tip) / dot(tip, tip), 0.0, 1.0); let d = length(p - tip * t); let r = mix(0.0036, 0.0016, floor(t * 4.0) / 4.0); let k = covered(d - r); c = mix(c, vec3f(0.80, 0.82, 0.85) * light * (0.6 + 0.9 * smoothstep(r, -r, dot(p - tip * t, normalize(vec2f(tip.y, -tip.x))) * s)), k); a = max(a, k); let ball = covered(length(p - tip) - 0.0060); c = mix(c, vec3f(0.9) * light, ball); a = max(a, ball); }
  let foot = covered(max(length(p * vec2f(1.0, 1.6)) - 0.045, -p.y)); c = mix(c, vec3f(0.07, 0.065, 0.06) * light * (1.0 + 1.5 * p.y / 0.04), foot); return vec4f(c, max(a, foot));
}
fn plant(p: vec2f, light: vec3f) -> vec4f {
  var c = vec3f(0.0); var a = 0.0; for (var i = 0; i < 9; i++) { let k = f32(i); let s = (k - 4.0) / 4.0; let sway = 0.010 * sin(u.time * 0.9 + k) * (0.6 + u.level1.y); let tip = vec2f(s * 0.17 + sway, 0.31 - 0.13 * s * s + 0.02 * fract(k * 0.37)); let bend = vec2f(s * 0.045, 0.17); let t = clamp(p.y / max(tip.y, 0.01), 0.0, 1.0); let m = mix(mix(vec2f(0.0), bend, t), mix(bend, tip, t), t); let r = 0.021 * sin(3.14159 * pow(t, 0.75)); let d = abs(p.x - m.x) - r; let k_ = covered(d * 0.9) * step(0.0, p.y) * step(p.y, tip.y); c = mix(c, mix(vec3f(0.06, 0.17, 0.08), vec3f(0.18, 0.36, 0.13), 0.35 + 0.65 * fract(k * 0.61)) * (0.55 + 0.75 * t) * light * (0.85 + 0.35 * step(m.x, p.x)), k_); a = max(a, k_); }
  let pot = max(abs(p.x) - 0.065 - 0.16 * (p.y + 0.13), max(p.y - 0.005, -0.13 - p.y)); let k = covered(pot); c = mix(c, vec3f(0.62, 0.31, 0.20) * light * (0.70 - 3.4 * p.x) , k); return vec4f(c, max(a, k));
}
// Le salon autour du poste : papier peint, lampe, plante, meuble bas, et la lumière de l'écran sur tout.
// `e` : place depuis le milieu de l'écran, `low` : hauteur du meuble.
fn parlor(p: vec2f, e: vec2f, half_: vec2f, side: f32, low: f32, glow: vec3f) -> vec3f {
  let rim = half_.y * 0.115; let mid = vec2f(side * 0.5, 0.0); let whole_ = vec2f(half_.x + rim + side * 0.5, half_.y + rim); let lamp_at = vec2f(-ratio() * 0.5 + 0.20, 0.10); let far_ = length(max(abs(e - mid) - whole_ * 0.9, vec2f(0.0)));
  let warm = vec3f(1.0, 0.66, 0.34) * (0.34 + 0.05 * u.beat); let lamp_d = length((p - lamp_at) * vec2f(1.0, 0.85)); let light = vec3f(0.030, 0.032, 0.046) + glow * (0.10 + 0.30 * exp(-far_ * 5.0)) + warm * (0.95 * exp(-lamp_d * 3.6) + 0.10);
  let g = p * 7.0; let cell = vec2f(g.x, g.y + 0.5 * floor(g.x)); let f = fract(cell) - 0.5; let petal = length(f) - 0.30 - 0.10 * cos(atan2(f.y, f.x) * 4.0); var wall = mix(vec3f(0.44, 0.36, 0.26), vec3f(0.52, 0.30, 0.17), smoothstep(0.03, -0.03, petal)); wall = mix(wall, vec3f(0.66, 0.52, 0.30), smoothstep(0.03, -0.03, length(f) - 0.13)); wall *= 0.92 + 0.10 * noise(p * vec2f(300.0, 40.0)); var c = wall * light * 1.05;
  // Meuble bas : le dessus renvoie l'écran.
  if (p.y < low) { let y = low - p.y; let w = wood(vec2f(p.x * 0.9, y * 3.4), 3.0); let refl = exp(-y * 17.0) * smoothstep(half_.x * 1.42, half_.x * 0.70, abs(e.x)); c = w * (light * 1.15 + 0.02) + glow * refl * 0.30 * (0.7 + 0.5 * noise(vec2f(p.x * 60.0, y * 14.0))); c *= 1.0 - 0.55 * exp(-y * 50.0) * smoothstep(whole_.x + 0.04, whole_.x - 0.12, abs(e.x - mid.x)); if (y > 0.062) { c = wood(vec2f(p.x * 0.7, y * 1.5), 8.0) * light * 0.75 * (1.0 - 0.5 * smoothstep(0.072, 0.062, y)); } }
  // Ombre du poste sur le mur, puis la lampe et la plante.
  c *= 1.0 - 0.40 * smoothstep(0.10, -0.02, box(e - mid - vec2f(0.02, -0.02), whole_, 0.05)) * step(low, p.y);
  let l = p - lamp_at; let shade = max(abs(l.x) - 0.082 + 0.34 * l.y, abs(l.y) - 0.082); let foot = min(max(abs(l.x) - 0.0065, max(l.y, low - lamp_at.y - l.y)), max(length((l - vec2f(0.0, low - lamp_at.y + 0.10)) * vec2f(1.0, 0.62)) - 0.062, 0.0)); c = mix(c, vec3f(0.30, 0.34, 0.30) * light * (1.3 - 7.0 * l.x), covered(foot) * step(low, p.y)); c = mix(c, vec3f(1.0, 0.70, 0.38) * (0.95 + 0.14 * u.beat - 2.6 * abs(l.y + 0.01) - 18.0 * l.x * l.x), covered(shade)); c += vec3f(1.0, 0.62, 0.30) * exp(-max(shade, 0.0) * 22.0) * 0.16;
  let pl = plant(p - vec2f(ratio() * 0.5 - 0.17, low + 0.13), light * 1.25); c = mix(c, pl.rgb, pl.a);
  let ant = antenna(e - vec2f(mid.x - 0.025, whole_.y - 0.012), 0.155, light * 1.6 + 0.10); c = mix(c, ant.rgb, ant.a);
  for (var i = 0; i < 2; i++) { let x = mid.x + select(-1.0, 1.0, i == 1) * (whole_.x - 0.09); let leg = max(abs(e.x - x) - 0.014, max(e.y + whole_.y - 0.01, p.y * -1.0 + low)); c = mix(c, vec3f(0.20, 0.11, 0.06) * light, covered(leg)); }
  let b = cabinet(e, half_, side, light * 1.35 + 0.035 + warm * 0.16, glow, 2.0, vec3f(0.0), 0.0); return mix(c, b.rgb, b.a);
}
// Un mur de postes dépareillés. `ch` : la chaîne ; `over` : une seule image pour tout le mur ; `cut` :
// brouillage du changement ; `tone` : clarté.
struct Pick { ch: f32, over: bool, cut: f32, tone: f32 };
fn rack(p: vec2f, at: vec2f) -> vec3f {
  let tall = 0.336; let wide = 0.428; let g = vec2f(p.x / wide + 0.5, p.y / tall + 0.5); let id = floor(g); let e = (g - id - 0.5) * vec2f(wide, tall); let h = hash2(id + 21.5); let side = select(0.0, 0.050, h.x > 0.45); let half_ = vec2f(0.189 - side * 0.52, 0.1375) * (0.965 + 0.035 * h.y); let q = e + vec2f(side * 0.5, 0.0); let what = pick(id, h, id.x * wide / ratio() + 0.5);
  let glow = mood(what.ch) * what.tone; let light = vec3f(0.17, 0.16, 0.17) + glow * 0.20 + vec3f(0.30, 0.28, 0.30) * (0.35 + 0.5 * p.y); let paint = mix(select(vec3f(0.62, 0.16, 0.10), vec3f(0.82, 0.76, 0.62), h.x > 0.62), vec3f(0.10, 0.10, 0.11), step(0.80, h.y));
  // Étagères de bois sombre, éclairées par les postes.
  var c = wood(p * vec2f(0.8, 1.6) + id.y, 5.0) * (0.10 + glow * 0.16) * (0.35 + 0.65 * smoothstep(tall * 0.5, tall * 0.44, abs(e.y))); let b = cabinet(q, half_, side, light, glow, h.x * 40.0, paint, step(0.42, h.y)); c = mix(c, b.rgb, b.a); let s = bulge(q, half_); let d = tube(s, half_);
  if (d < 0.004) {
    let k = rough() * (0.5 + 0.8 * h.x) + 0.8 * step(0.95, hash(id + floor(u.time * 0.5)));
    if (what.over) {
      // Une image pour tous, coupée par les cadres.
      let z = vec2f(s.x, -s.y) * 0.5 + 0.5; let w = vec2f((id.x + z.x - 0.5) * wide, -(id.y - z.y + 0.5) * tall); let v = phosphor(received(vec2f(w.x / 1.333, w.y) + 0.5, what.ch, k * 0.5, what.cut), z, at, half_.y * 2.0); c = mix(c, v * (1.0 - 0.35 * smoothstep(0.6, 1.1, length(s))) * what.tone, covered(d));
    } else { c = mix(c, lit_tube(q, half_, at, what.ch, k, what.cut, 1.0, 0.8) * what.tone, covered(d)); }
  }
  return c;
}
