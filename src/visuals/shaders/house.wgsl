// « Maison 3D » : un immeuble et sa rue, du matin à la nuit, par tous les temps. Chaque appartement a
// sa lumière et sa bande du spectre ; le jour, les stores et les habitants prennent le relais.
// Tout est calculé rayon par rayon : des boîtes, des toits, et de vraies pièces derrière les vitres.
const HOUSES = 7;
struct Block { x0: f32, x1: f32, tall: f32, z0: f32, z1: f32, cols: f32, base: f32 };
var<private> STREET: array<Block, 7> = array<Block, 7>(Block(-0.95, 0.95, 2.60, 0.0, 1.25, 4.0, 0.62), Block(-2.24, -0.95, 1.98, 0.10, 1.2, 3.0, 0.50), Block(0.95, 2.24, 2.46, 0.06, 1.2, 3.0, 0.52), Block(-3.92, -2.24, 2.54, 0.22, 1.3, 4.0, 0.60), Block(2.24, 3.66, 1.50, 0.18, 1.2, 3.0, 0.50), Block(-6.60, -3.92, 1.52, 0.10, 1.2, 6.0, 0.50), Block(3.66, 6.60, 2.55, 0.10, 1.3, 7.0, 0.60));
fn block(i: i32) -> Block { return STREET[i]; }
const FLOOR = 0.466;

// --- Les lumières --------------------------------------------------------------------------------
fn choreo(cell: vec2f, size: vec2f) -> f32 {
  let n = u.subject.w; let k = i32(floor(u.eye.x / 3.0)) % 6; let q = (cell + 0.5) / size;
  switch k {
    case 1: { return step(q.y * 0.92, band(q.x * 0.85) + 0.06); }
    case 2: { return smoothstep(0.30, 0.0, abs(fract((cell.x + cell.y) / 6.0 - n * 0.25 - 0.25 * min(u.shape.w * 3.0, 1.0)) - 0.5)); }
    case 4: { return f32((i32(cell.x) + i32(cell.y) + i32(n)) % 2); }
    case 5: { return smoothstep(0.26, 0.05, abs(length((q - vec2f(0.5, 0.35)) * vec2f(1.0, 1.2)) - u.shape.w * 2.2)) + 0.15; }
    default: { return -1.0; }
  }
}
// Lumière d'un appartement : couleur, force ; `style` choisit ce qui l'éclaire.
struct Lamp { c: vec3f, k: f32, style: i32, b: f32 };
fn lamp_of(id: vec2f, cell: vec2f, size: vec2f) -> Lamp {
  let h = hash2(id + 0.5); let g = hash2(id + 40.5 + u.walk.z * 3.0); let b = band(h.x * 0.85); let style = i32(g.x * 7.99); var on = smoothstep(0.12, 0.30, b - 0.34 * h.y + 0.16 * u.beat * step(0.5, g.y)); let free = 1.0 - smoothstep(0.35, 0.60, u.energy) * 0.85; let c_ = choreo(cell, size); if (c_ >= 0.0) { on = mix(on, c_, 1.0 - free); }
  // En plein jour on n'allume que par temps gris ; tard, quelques fenêtres dorment.
  let need = clamp(1.0 - day() * (1.12 - 0.62 * u.sky.y), 0.0, 1.0); let asleep = step(0.90, g.y) * step(0.5, h.x); var c = vec3f(1.0, 0.76, 0.46); var k = 0.42 + 0.75 * b;
  switch style {
    case 1: { c = mix(tint(h.y), hue(h.y), 0.35) * 1.15; k = 0.30 + 0.95 * b; }
    case 2: { c = hue(fract(h.y + floor(u.subject.w) * 0.17)); k = 0.45 + 0.75 * u.beat; }
    case 3: { c = vec3f(0.42, 0.62, 1.0); k = 0.30 + 0.55 * noise(vec2f(u.time * 7.0, h.x * 50.0)) + 0.35 * u.level1.y; }
    case 4: { c = tint(0.5 + 0.5 * sin(u.time * 0.3 + h.y * 6.0)); k = 0.40 + 0.40 * u.level1.y; }
    case 5: { c = vec3f(0.80, 0.90, 1.0); k = 0.18 + 1.05 * u.up.z * step(0.3, b) + 0.3 * u.up.y; }
    case 6: { c = mix(vec3f(1.0, 0.72, 0.44), hue(fract(h.y + u.time * 0.05)), 0.45); k = 0.55 + 0.35 * u.beat; }
    case 7: { c = vec3f(1.0, 0.50, 0.18); k = 0.35 + 0.22 * noise(vec2f(u.time * 9.0, h.y * 60.0)) + 0.25 * b; }
    default: {}
  }
  return Lamp(c, 1.75 * k * (0.08 + 0.92 * on) * need * (1.0 - asleep) * u.look.y, style, b);
}
fn seg(p: vec2f, a: vec2f, b: vec2f) -> f32 { let e = b - a; return length(p - a - e * clamp(dot(p - a, e) / dot(e, e), 0.0, 1.0)); }
fn quaver(q: vec2f) -> f32 { return min(min(length((q - vec2f(-0.30, -0.42)) * vec2f(1.0, 1.3)) - 0.17, length((q - vec2f(0.34, -0.30)) * vec2f(1.0, 1.3)) - 0.17), min(min(seg(q, vec2f(-0.16, -0.40), vec2f(-0.16, 0.44)), seg(q, vec2f(0.48, -0.28), vec2f(0.48, 0.56))), seg(q, vec2f(-0.16, 0.44), vec2f(0.48, 0.56))) - 0.055); }
// Un habitant de face, pieds en bas : silhouette qui danse.
fn dancer(q: vec2f, h: f32) -> f32 {
  let hop = 0.016 * u.up.x + 0.006 * abs(sin(u.time * 4.0 + h * 9.0)); let lean = 0.35 * sin(u.go.x * 0.45 + h * 20.0); let p = vec2f(q.x - lean * max(q.y, 0.0) * 0.35, q.y - hop); let head = length(p - vec2f(0.0, 0.235)) - 0.028; let body = seg(p, vec2f(0.0, 0.09), vec2f(0.0, 0.175)) - 0.030; let legs = min(seg(p, vec2f(0.0, 0.09), vec2f(-0.024, 0.0)), seg(p, vec2f(0.0, 0.09), vec2f(0.024, 0.0))) - 0.011;
  let up = 0.05 + 0.10 * u.beat; let arms = min(seg(p, vec2f(0.0, 0.18), vec2f(-0.075, 0.13 + up * step(0.4, h))), seg(p, vec2f(0.0, 0.18), vec2f(0.075, 0.13 + up))) - 0.010; return min(min(head, body), min(legs, arms));
}

// --- Une pièce derrière sa vitre ------------------------------------------------------------------
// `a` : place sur la vitre, depuis le milieu de la case ; `r` : rayon dans le repère de la façade.
fn interior(a: vec2f, r: vec3f, id: vec2f, half_: vec2f, l: Lamp) -> vec3f {
  let deep = 0.52; let inv = 1.0 / r; let tx = (sign(r.x) * half_.x - a.x) * inv.x; let ty = (sign(r.y) * half_.y - a.y) * inv.y; let tz = deep * inv.z; let t = min(min(tx, ty), tz); let h = vec3f(a, 0.0) + r * t; let g = hash2(id + 9.5); let k = hash2(id + 17.5);
  var wall = mix(mix(vec3f(0.80, 0.74, 0.64), hue(g.x), 0.30), vec3f(0.55, 0.60, 0.66), g.y * 0.5); var glow = vec3f(0.0); let soft_ = 0.004;
  if (t == tz) {
    wall *= 0.90 + 0.10 * step(0.5, fract(h.x * 22.0)) * step(0.5, k.x); let q = h.xy;
    // Tableau, canapé, étagère.
    let frame_ = box(q - vec2f((k.y - 0.5) * 0.12, 0.05), vec2f(0.060, 0.042), 0.002); if (l.style != 1 && l.style != 4 && l.style != 3) { wall = mix(wall, vec3f(0.12, 0.09, 0.07), smoothstep(soft_, 0.0, frame_)); wall = mix(wall, tint(k.x), smoothstep(0.0, -soft_, frame_ + 0.007)); }
    let sofa = min(box(q - vec2f((g.x - 0.5) * 0.10, -half_.y + 0.045), vec2f(0.12, 0.045), 0.014), box(q - vec2f((g.x - 0.5) * 0.10, -half_.y + 0.085), vec2f(0.095, 0.035), 0.012)); wall = mix(wall, hue(k.y) * 0.35 + 0.08, smoothstep(soft_, -soft_, sofa));
    switch l.style {
      case 1: { let what = i32(k.x * 3.0); let o = (q - vec2f(0.0, 0.045)) / 0.095; var d = abs(length(o) - 0.75) * 0.095; if (what == 1) { d = quaver(o) * 0.095; } if (what == 2) { d = abs(o.y - 0.45 * sin(o.x * 5.0 + u.time * 2.0)) * 0.05 + max(abs(o.x) - 1.1, 0.0); } d = max(d, 0.0); glow += (l.c * exp(-d * 60.0) * 0.9 + vec3f(1.0) * smoothstep(0.0055, 0.002, d) * 0.8) * (0.35 + 0.9 * l.b); }
      case 3: { let d = box(q - vec2f(0.0, 0.005), vec2f(0.085, 0.052), 0.004); glow += smoothstep(0.003, -0.003, d) * mix(vec3f(0.55, 0.75, 1.0), hue(noise(vec2f(u.time * 0.9, id.x))), 0.45) * (0.7 + 0.5 * noise(q * 30.0 + u.time * 3.0)); }
      case 4: { let x = floor((q.x + 0.12) / 0.030); if (x >= 0.0 && x < 8.0 && fract((q.x + 0.12) / 0.030) < 0.72) { let v = band(x / 9.0); let y = (q.y + half_.y - 0.10) / 0.24; if (y > 0.0 && y < v && fract(y * 11.0) < 0.75) { glow += mix(vec3f(0.2, 1.0, 0.4), vec3f(1.0, 0.25, 0.15), y) * 1.1; } } }
      default: {}
    }
  } else if (t == ty) { if (r.y < 0.0) { wall = vec3f(0.42, 0.28, 0.17) * (0.8 + 0.3 * step(0.5, fract(h.x * 16.0 + floor(h.z * 9.0) * 0.5))); } else { wall = vec3f(0.85) ; } } else { wall *= 0.80; }
  let away = h - vec3f(0.0, half_.y * 0.62, deep * 0.45); var c = wall * (l.c * l.k * (0.24 + 0.42 / (1.0 + 26.0 * dot(away, away))) * 1.75 + ambient() * 0.16 + day() * 0.05) + glow * min(l.k * 1.5, 1.2);
  // Boule à facettes : des taches qui tournent sur les murs.
  if (l.style == 2) { let s = h * 13.0 + vec3f(u.time * 1.4, 0.0, u.time * 0.9); let f = fract(s.xy + s.zz * vec2f(0.6, 0.3)) - 0.5; c += hue(fract(floor(s.x) * 0.13 + floor(s.y) * 0.31 + floor(u.subject.w) * 0.2)) * smoothstep(0.24, 0.12, length(f)) * l.k * 0.85; }
  // Quelqu'un au milieu de la pièce ; il danse, ou il traverse.
  if (k.x > 0.45) { let m = 0.24 * inv.z; if (m < t) { let q = a + r.xy * m; let x = (k.y - 0.5) * 0.16 + 0.05 * sin(u.time * 0.5 + g.x * 30.0); let d = dancer(vec2f(q.x - x, q.y + half_.y), g.y); c = mix(c, mix(vec3f(0.03, 0.03, 0.05), hue(g.y) * (ambient() + l.c * l.k * 0.5), 0.30), smoothstep(0.004, -0.003, d)); } }
  // Guirlande au plafond.
  if (l.style == 6) { let y = half_.y * 0.60 - 0.05 * sin((a.x / half_.x * 0.5 + 0.5) * 9.42) * sin((a.x / half_.x * 0.5 + 0.5) * 9.42); let n = floor(a.x * 46.0); let d = length(vec2f((fract(a.x * 46.0) - 0.5) / 46.0, a.y - y)); let on = step(0.5, fract(n * 0.25 + floor(u.subject.w) * 0.25 + 0.01)); c += hue(fract(n * 0.21)) * (smoothstep(0.0062, 0.003, d) + 0.35 * exp(-d * 120.0)) * (0.25 + 1.0 * on) * step(0.02, l.k); }
  return c;
}

// --- Les façades ----------------------------------------------------------------------------------
fn plaster(i: i32, h: f32) -> vec3f { if (i == 0) { return vec3f(0.60, 0.30, 0.22); } var c = vec3f(0.80, 0.62, 0.40); if (i == 1) { c = vec3f(0.78, 0.50, 0.46); } if (i == 2) { c = vec3f(0.46, 0.62, 0.66); } if (i == 3) { c = vec3f(0.62, 0.34, 0.26); } if (i == 4) { c = vec3f(0.82, 0.72, 0.52); } if (i == 5) { c = vec3f(0.56, 0.64, 0.50); } if (i == 6) { c = vec3f(0.66, 0.52, 0.42); } return mix(c, mix(u.accent.rgb, u.second.rgb, h), 0.10); }
// `q` : place sur la façade (depuis son bord gauche, depuis le sol) ; `sun` : part de soleil direct.
fn facade(i: i32, b: Block, front: bool, q0: vec2f, r: vec3f, wide: f32, fine0: f32, sun: f32) -> vec3f {
  let f = max(fine0, 0.0012); let who = f32(i) * 31.0 + select(400.0, 0.0, front); let hb = hash(vec2f(f32(i), 77.0)); let light = ambient() + sunlight() * sun; var c = plaster(i, hb); let q = q0;
  // Matière : briques, ou crépi et ses joints.
  if (i % 3 == 0) { let v = q * vec2f(17.0, 42.0); let row = floor(v.y); let x = v.x + 0.5 * (row - 2.0 * floor(row * 0.5)); let e = abs(fract(vec2f(x, v.y)) - 0.5); let joint = smoothstep(0.40, 0.46, max(e.x, e.y * 0.94)); let far_ = smoothstep(0.012, 0.004, f); c *= 0.86 + 0.28 * hash(vec2f(floor(x), row)) * far_ + 0.10 * (1.0 - far_); c = mix(c, vec3f(0.62, 0.57, 0.50), joint * 0.55 * far_); } else { c *= 0.95 + 0.07 * noise(q * 61.0) * smoothstep(0.012, 0.003, f) + 0.04 * noise(q * vec2f(3.0, 1.3)); }
  let cols = select(max(round(wide / 0.44), 1.0), b.cols, front); let cw = wide / cols; let floors = floor((b.tall - b.base - 0.06) / FLOOR); let y = (q.y - b.base) / FLOOR; let cell = vec2f(floor(q.x / cw), floor(y)); let a = vec2f((fract(q.x / cw) - 0.5) * cw, (fract(y) - 0.5) * FLOOR); let id = cell + vec2f(who, who * 0.5); var lit = vec3f(0.0);
  // Corniches et bandeaux.
  let band_ = abs(q.y - b.base + 0.012); c = mix(c, vec3f(0.80, 0.77, 0.70), smoothstep(0.022 + f, 0.022 - f, band_)); c = mix(c, vec3f(0.80, 0.77, 0.70), smoothstep(b.tall - 0.075 - f, b.tall - 0.075 + f, q.y)); c *= 1.0 - 0.35 * smoothstep(0.05, 0.0, b.base - 0.034 - q.y) * step(q.y, b.base - 0.034) - 0.30 * smoothstep(0.09, 0.0, b.tall - 0.075 - q.y) * step(q.y, b.tall - 0.075);
  c *= light;
  if (cell.y >= 0.0 && cell.y < floors && cell.x >= 0.0 && cell.x < cols) {
    let half_ = vec2f(min(cw * 0.30, 0.118), 0.158); let o = a - vec2f(0.0, 0.008); let d = box(o, half_, 0.004); let l = lamp_of(id, cell, vec2f(cols, floors)); let h = hash2(id + 60.5);
    // Encadrement, appui, volets.
    let sill = box(o + vec2f(0.0, half_.y + 0.016), vec2f(half_.x + 0.026, 0.010), 0.001); c = mix(c, vec3f(0.80, 0.77, 0.70) * light, smoothstep(0.018 + f, 0.018 - f, d)); let paint = mix(tint(hb), vec3f(0.30, 0.42, 0.40), 0.55); let leaf = box(vec2f(abs(o.x) - half_.x - 0.047, o.y), vec2f(0.030, half_.y), 0.002);
    if (i != 0 && front) { let slat = 0.72 + 0.28 * step(0.4, fract(o.y * 46.0)); c = mix(c, paint * slat * light, smoothstep(f, -f, leaf)); }
    if (d < f) {
      // La vitre est en retrait : le bord du mur la cache de biais.
      let g = o + r.xy / r.z * 0.034; let dg = box(g, half_, 0.002); var w = vec3f(0.42, 0.40, 0.37) * light * 0.75;
      if (dg < f) {
        w = interior(g + vec2f(0.0, 0.008), r, id, vec2f(cw * 0.5, FLOOR * 0.5), l);
        // Rideaux de chaque côté, plissés.
        let edge = half_.x - abs(g.x); let hang = 0.030 + 0.020 * h.x; let cloth_ = smoothstep(hang + f, hang - f, edge) * step(0.25, h.y); w = mix(w, mix(vec3f(0.85, 0.80, 0.74), tint(h.x), 0.45) * (0.72 + 0.28 * sin(g.x * 190.0)) * (l.c * l.k * 0.62 + light * 0.42), cloth_ * 0.88);
        // Le jour, les stores montent et descendent avec leur bande.
        let busy = day() * step(h.x, 0.62); if (busy > 0.02) { let low = half_.y - 2.0 * half_.y * clamp(0.92 - 1.0 * l.b * u.look.y + 0.10 * h.y, 0.04, 0.95) * busy; let s = smoothstep(low - f, low + f, g.y); let dye = mix(tint(fract(h.x * 5.0)), hue(h.y), 0.30); w = mix(w, dye * (0.80 + 0.20 * step(0.5, fract(g.y * 26.0))) * (light * 1.05 + l.c * l.k * 0.4), s); w = mix(w, vec3f(0.92) * light, smoothstep(0.006 + f, 0.006 - f, abs(g.y - low))); }
        // Reflet du ciel, puis montants.
        let up = 0.30 + 0.60 * (g.y / half_.y * 0.5 + 0.5); let sky_ = air(up, 0.5) * (0.85 + 0.35 * noise(vec2f(q.x * 2.2 + r.x * 3.0, q.y * 3.0 + u.time * 0.05))); let fres = 0.10 + 0.32 * day() * smoothstep(0.75, 0.0, r.z * r.z); w = mix(w, sky_, fres) + sunlight() * smoothstep(0.10, 0.0, abs(g.x + g.y * 0.6 - 0.03 + r.x * 0.3)) * 0.12; let bar_ = min(abs(g.x), abs(g.y - half_.y * 0.34)); w = mix(w, vec3f(0.80, 0.78, 0.74) * light, smoothstep(0.0055 + f, 0.0055 - f, bar_));
      }
      c = mix(c, w, smoothstep(f, -f, d));
    } else { let spill = exp(-max(d, 0.0) * 24.0); lit += l.c * l.k * spill * 0.34; }
    c = mix(c, vec3f(0.74, 0.71, 0.65) * light, smoothstep(f, -f, sill));
    // Jardinières : elles se balancent avec les médiums.
    if (h.y > 0.35 && front) { let p = o + vec2f(0.0, half_.y - 0.012); let sway = 0.008 * sin(u.time * 2.0 + p.x * 40.0) * u.level1.y; let leaf_ = box(p - vec2f(sway * 2.0, 0.0), vec2f(half_.x * 0.95, 0.018 + 0.016 * noise(vec2f(p.x * 70.0, id.x))), 0.008); c = mix(c, vec3f(0.14, 0.34, 0.13) * light, smoothstep(f, -f, leaf_)); let n = floor(p.x * 34.0); let hh = hash2(vec2f(n, id.x + id.y * 7.0)); let bud = length(vec2f((fract(p.x * 34.0) - 0.5) / 34.0 + sway, p.y - 0.022 - 0.014 * hh.x)) - 0.0075 * (0.8 + 0.5 * band(hh.y)); if (abs(p.x) < half_.x * 0.95) { c = mix(c, mix(hue(hh.y), vec3f(1.0), 0.25) * light, smoothstep(f, -f, bud)); } }
  } else if (q.y < b.base && front) {
    // Rez-de-chaussée : une boutique, son store rayé, sa porte.
    let u_ = q.x / wide; let shop = box(vec2f(q.x - wide * 0.38, q.y - 0.235), vec2f(wide * 0.27, 0.150), 0.006); let door = box(vec2f(q.x - wide * 0.82, q.y - 0.20), vec2f(0.085, 0.20), 0.006); let open_ = 0.55 + 0.45 * u.level1.y; let dye = mix(tint(hb), hue(hb), 0.3); let need = 1.0 - 0.75 * day();
    if (shop < f) { let g = q + r.xy / r.z * 0.20; let v_ = vec2f(g.x * 15.0, (g.y - 0.09) * 7.2); let good = hash2(floor(v_) + who); let o = vec2f(fract(v_.x) - 0.5, fract(v_.y)); let tall_ = 0.30 + 0.42 * good.y + 0.10 * band(good.x); let item = box(o - vec2f(0.0, tall_ * 0.5 + 0.08), vec2f(0.14 + 0.20 * good.x, tall_ * 0.5), 0.12); let back_ = mix(vec3f(0.34, 0.25, 0.17), dye, 0.25) * (0.75 + 0.35 * o.y); var w = mix(back_, mix(hue(good.x), vec3f(0.75, 0.62, 0.46), 0.50) * (0.80 + 0.25 * band(good.y)), smoothstep(0.04 + f * 9.0, -0.02, item)); w = mix(w, vec3f(0.55, 0.40, 0.27), smoothstep(0.09, 0.06, o.y)) * (vec3f(1.0, 0.82, 0.58) * open_ * need * 1.25 + light * 0.85); w = mix(w, air(0.4, 0.5), 0.10 + 0.12 * day()); c = mix(c, w, smoothstep(f, -f, shop)); } else { lit += dye * exp(-max(shop, 0.0) * 12.0) * 0.30 * open_ * need; }
    c = mix(c, vec3f(0.30, 0.17, 0.10) * light + dye * 0.06, smoothstep(f, -f, door)); c = mix(c, vec3f(0.12) * light, smoothstep(0.010 + f, 0.010 - f, abs(shop))); let awn = box(vec2f(q.x - wide * 0.38, q.y - 0.425), vec2f(wide * 0.29, 0.042 + 0.010 * sin(q.x * 80.0)), 0.002); c = mix(c, select(vec3f(0.92, 0.90, 0.86), dye, fract(q.x * 9.0) < 0.5) * light * (0.75 + 2.5 * (q.y - 0.39)), smoothstep(f, -f, awn));
  }
  return c + lit * plaster(i, hb) * 1.4 * (1.0 - 0.7 * day());
}
// Balcons de l'immeuble, en avant de la façade : dalle, barreaux et leur main courante.
fn balcony(q: vec2f, b: Block, f: f32, light: vec3f) -> vec4f {
  let y = (q.y - b.base) / FLOOR; let j = floor(y); let k = fract(y) * FLOOR; if (j < 1.0 || j > 3.0 || q.x < 0.04 || q.x > b.x1 - b.x0 - 0.04) { return vec4f(0.0); } let slab = smoothstep(0.030 + f, 0.030 - f, k); let rail = smoothstep(0.007 + f, 0.007 - f, abs(k - 0.158)); let rod = smoothstep(0.0042 + f, 0.0042 - f, abs(fract(q.x / 0.036) - 0.5) * 0.036) * step(k, 0.158) * min(1.0, 0.0084 / f); let c = mix(vec3f(0.055, 0.060, 0.070), vec3f(0.74, 0.71, 0.65), slab); return vec4f(c * light, max(slab, max(rail, rod * 0.95)));
}

// --- Rayons ---------------------------------------------------------------------------------------
struct Hit { t: f32, end: f32, n: vec3f };
// Part du point couverte par une boîte, d'après l'épaisseur traversée. Là où celle-ci saute, tout ou rien.
fn covers(thick: f32) -> f32 { let w = fwidth(thick); return select(clamp(0.5 + thick / max(w, 1e-5), 0.0, 1.0), step(0.0, thick), w > 0.8); }
fn cube(ro: vec3f, inv: vec3f, lo: vec3f, hi: vec3f) -> Hit {
  let a = (lo - ro) * inv; let b = (hi - ro) * inv; let n = min(a, b); let x = max(a, b); let t = max(max(n.x, n.y), n.z); let e = min(min(x.x, x.y), x.z); return Hit(t, e, vec3f(step(n.y, n.x) * step(n.z, n.x), step(n.x, n.y) * step(n.z, n.y), step(n.x, n.z) * step(n.y, n.z)) * -sign(inv));
}
// Toit à quatre pentes, tronqué : `s` recule par unité de hauteur.
fn roof(ro: vec3f, rd: vec3f, lo: vec3f, hi: vec3f, s: f32) -> Hit {
  let y = ro.y - lo.y; let k = s * rd.y; let f0 = vec4f(lo.x + s * y - ro.x, ro.x - hi.x + s * y, lo.z + s * y - ro.z, ro.z - hi.z + s * y); let f1 = vec4f(k - rd.x, k + rd.x, k - rd.z, k + rd.z); let t = -f0 / f1; let into = f1 < vec4f(0.0); let a = select(vec4f(-1e5), t, into); let b = select(t, vec4f(1e5), into); let ty = (vec2f(lo.y, hi.y) - ro.y) / rd.y;
  let near = max(max(a.x, a.y), max(a.z, a.w)); let low = min(ty.x, ty.y); let t0 = max(near, low); var n = vec3f(0.0, -1.0, 0.0); if (near >= low) { if (near == a.x) { n = vec3f(-1.0, s, 0.0); } else if (near == a.y) { n = vec3f(1.0, s, 0.0); } else if (near == a.z) { n = vec3f(0.0, s, -1.0); } else { n = vec3f(0.0, s, 1.0); } } return Hit(t0, min(min(min(b.x, b.y), min(b.z, b.w)), max(ty.x, ty.y)), normalize(n));
}
// Au loin, une ligne de toits et ses fenêtres.
fn skyline(d: vec2f, base: vec3f) -> vec3f {
  var c = base; for (var l = 0; l < 2; l++) { let k = f32(l); let x = d.x * (9.0 - 3.0 * k) + 31.0 * k; let id = floor(x); let h = hash2(vec2f(id, 5.0 + k)); let tall = 0.055 + 0.10 * h.x * h.x + 0.02 * k + 0.03 * band(h.y * 0.8) * u.look.y * (1.0 - k); if (d.y > tall || d.y < -0.2) { continue; } let g = vec2f(fract(x) * 9.0, d.y * 105.0); let w = hash2(floor(g) + id * 11.0 + k); let on = step(0.66, w.x) * smoothstep(0.22, 0.34, fract(g.x)) * smoothstep(0.92, 0.80, fract(g.x)) * smoothstep(0.25, 0.40, fract(g.y)) * smoothstep(0.95, 0.80, fract(g.y)) * (1.0 - day()) * (0.2 + 0.9 * band(w.y)); c = mix(c, mix(air(0.05, 0.4) * 0.62, vec3f(0.05, 0.06, 0.09), (0.30 + 0.25 * k) * (1.0 - 0.75 * day())) * (0.90 + 0.16 * step(0.45, fract(g.x)) * step(0.45, fract(g.y)) * day()) + mix(vec3f(1.0, 0.78, 0.45), tint(w.y), 0.4) * on * 0.34, smoothstep(0.0, 0.004, tall - d.y)); } return c;
}
// Lueur d'un point lumineux vu de l'œil, si rien ne le cache.
fn glare(ro: vec3f, rd: vec3f, at: vec3f, t: f32, size: f32) -> f32 { let e = at - ro; let z = dot(e, rd); if (z < 0.0 || z > t + 0.05) { return 0.0; } let d = length(e - rd * z); return size / (d * d * 260.0 + 0.06) * 0.06 + 0.30 * exp(-d * 9.0 / max(size, 0.2)) * size; }

@fragment fn fs(in: Out) -> @location(0) vec4f {
  var p = centre(in.uv); p.y = -p.y; let time = u.time; let turn = 0.36 * sin(time * 0.083) + 0.07 * sin(time * 0.21); let dist = 5.75 + 0.45 * sin(time * 0.061) - 0.05 * u.up.x * u.look.y; let look_ = vec3f(0.12 * sin(time * 0.05), 1.80 + 0.08 * sin(time * 0.07), 0.3);
  let ro0 = vec3f(sin(turn) * dist, 1.15 + 0.35 * sin(time * 0.053), 0.3 - cos(turn) * dist); let fw = normalize(look_ - ro0); let sd = normalize(cross(vec3f(0.0, 1.0, 0.0), fw)); var rd = normalize(fw * 1.28 + sd * p.x + cross(fw, sd) * p.y) + vec3f(1e-5, 1e-5, 1e-5); var ro = ro0;
  let hs = sun_at(1.0); let sun = normalize(vec3f(hs.x * 0.9, max(hs.y, 0.05) + 0.10, -0.62)); let wet = u.land.w; let night = 1.0 - day(); var c = vec3f(0.0); var k = 1.0; var first = 1e4; var seen = 1e4; let beat_ = u.beat;
  for (var pass_ = 0; pass_ < 2; pass_++) {
    let inv = 1.0 / rd; var best = 1e4; var what = -1; var n = vec3f(0.0); var cover = 1.0; var part = 0; var rim = 1e4; var rim_i = 0; var rim_n = vec3f(0.0); var rim_a = 0.0; var rim_part = 0;
    for (var i = 0; i < HOUSES; i++) { let b = block(i); let h = cube(ro, inv, vec3f(b.x0, 0.0, b.z0), vec3f(b.x1, b.tall, b.z1)); let edge = covers(h.end - h.t); if (h.t < 0.0 || edge <= 0.0) { continue; } if (edge < 1.0 && what < 0) { if (h.t < rim) { rim = h.t; rim_i = i; rim_n = h.n; rim_a = edge; rim_part = 0; } } if (edge > 0.5 && h.t < best) { best = h.t; what = i; n = h.n; part = 0; } }
    // Toits, cheminées, puis voitures.
    if (ro.y + rd.y * (1.4 - ro.z) / max(rd.z, 0.1) > 2.30) {
    for (var i = 0; i < 3; i++) { let j = select(select(3, 2, i == 1), 0, i == 0); let b = block(j); let top = select(0.40, 0.52, i == 0); let h = roof(ro, rd, vec3f(b.x0 - 0.05, b.tall, b.z0 - 0.05), vec3f(b.x1 + 0.05, b.tall + top, b.z1 + 0.05), select(0.75, 0.55, i == 0)); let edge = covers(h.end - h.t); if (h.t < 0.0 || edge <= 0.0) { continue; } if (edge < 1.0 && h.t < rim) { rim = h.t; rim_i = j; rim_n = h.n; rim_a = edge; rim_part = 1; } if (edge > 0.5 && h.t < best) { best = h.t; what = j; n = h.n; part = 1; } }
    for (var i = 0; i < 3; i++) { let x = select(select(-3.55, 1.72, i == 1), -0.52, i == 0); let y = select(select(2.54, 2.46, i == 1), 2.60, i == 0); let h = cube(ro, inv, vec3f(x - 0.10, y, 0.52), vec3f(x + 0.10, y + 0.78, 0.72)); if (h.end > h.t && h.t > 0.0 && h.t < best) { best = h.t; what = i; n = h.n; part = 2; } }
    } else if (pass_ == 1 || ro.y + rd.y * (-0.75 - ro.z) / max(rd.z, 0.1) < 0.46) {
    for (var i = 0; i < 2; i++) { let dir = select(-1.0, 1.0, i == 0); let x = (fract(time * (0.050 + 0.012 * f32(i)) + 0.4 * f32(i)) - 0.5) * 22.0 * dir; let z = select(-1.55, -0.95, i == 0); let bump = 0.012 * u.up.x; for (var j = 0; j < 2; j++) { let s = select(vec3f(0.20, 0.10, 0.13), vec3f(0.40, 0.085, 0.16), j == 0); let m = vec3f(x - dir * 0.05 * f32(j), select(0.30, 0.145, j == 0) + bump, z); let h = cube(ro, inv, m - s, m + s); if (h.end > h.t && h.t > 0.0 && h.t < best) { best = h.t; what = i * 2 + j; n = h.n; part = 3; } } }
    }
    // Bord d'un toit ou d'un mur sur le ciel : fondu. Contre un autre mur, le plus proche suffit.
    if (rim < 1e4 && (what < 0 || (what == rim_i && part == rim_part && best == rim))) { best = rim; what = rim_i; n = rim_n; cover = rim_a; part = rim_part; }
    let ground = -ro.y * inv.y; let d = vec2f(rd.x, rd.y) / max(rd.z, 0.2);
    if (rd.y < 0.0 && ground < best) {
      // Le sol : trottoir, chaussée, flaques ; il renvoie la scène quand il est mouillé.
      let g = ro + rd * ground; let f = ground * px() * 1.2 / max(-rd.y, 0.05); if (pass_ == 0) { first = ground; } let light = ambient() + sunlight() * 0.9 * sun.y; let road = smoothstep(-0.52 + f, -0.52 - f, g.z) * smoothstep(-2.05 - f, -2.05 + f, g.z); let tile_ = abs(fract(g.xz * 4.0) - 0.5); var s = vec3f(0.44, 0.43, 0.41) * (0.92 + 0.10 * noise(g.xz * 40.0)) * (1.0 - 0.25 * smoothstep(0.46, 0.5, max(tile_.x, tile_.y)) * smoothstep(0.05, 0.01, f));
      s = mix(s, vec3f(0.115, 0.118, 0.130) * (0.85 + 0.30 * noise(g.xz * 55.0)), road); s = mix(s, vec3f(0.78, 0.76, 0.70), road * smoothstep(0.022 + f, 0.022 - f, abs(g.z + 1.26)) * step(0.45, fract(g.x * 0.9))); s = mix(s, vec3f(0.62, 0.60, 0.56), smoothstep(0.030 + f, 0.030 - f, min(abs(g.z + 0.52), abs(g.z + 2.05)))); s *= light * (1.0 - 0.45 * wet);
      // Les réverbères et les vitrines éclairent le pavé.
      for (var i = 0; i < 4; i++) { let x = -3.45 + 2.3 * f32(i); let e = g.xz - vec2f(x, -0.62); s += vec3f(1.0, 0.74, 0.42) * exp(-dot(e, e) * 1.5) * 0.46 * night * (0.7 + 0.5 * beat_); } s += tint(0.5 + 0.12 * g.x) * exp(-max(-g.z, 0.0) * 3.2) * night * (0.05 + 0.16 * u.energy);
      let shade = smoothstep(0.35, 0.0, -g.z) * 0.35; s *= 1.0 - shade * step(g.z, 0.0); let pool = smoothstep(0.46, 0.60, noise(g.xz * vec2f(1.3, 2.6)) + 0.30 * wet - 0.10) * wet; let fres = pow(1.0 - clamp(-rd.y, 0.0, 1.0), 3.0); let mirror_ = clamp((0.04 + 0.30 * wet * (0.35 + 0.65 * road) + 0.50 * pool) * (0.25 + 0.95 * fres), 0.0, 0.85);
      // Ronds des gouttes dans les flaques.
      var tilt = (noise(g.xz * vec2f(9.0, 5.0) + vec2f(0.0, time * 0.6)) - 0.5) * 0.030 * (1.0 - 0.6 * pool); if (u.sky.z > 0.05 && ground < 12.0) { let r = g.xz * 7.0; let id = floor(r); let h = hash2(id); let t = fract(time * 1.5 + h.x * 7.0); let l = length(fract(r) - 0.5 - (h - 0.5) * 0.3); let ring = exp(-pow((l - t * 0.38) * 28.0, 2.0)) * (1.0 - t) * step(h.y, u.sky.z); tilt += ring * 0.06; s += vec3f(0.5, 0.55, 0.62) * ring * 0.16 * light; }
      c += k * s * (1.0 - mirror_); k *= mirror_; if (pass_ == 1 || k < 0.05) { k = 0.0; break; } ro = g + vec3f(0.0, 0.002, 0.0); rd = normalize(vec3f(rd.x + tilt, -rd.y + abs(tilt) * 0.5, rd.z)) + vec3f(1e-5, 1e-5, 1e-5); continue;
    }
    // Derrière tout : le ciel, un ballon, des oiseaux, un feu d'artifice.
    var back = vec3f(0.0); if (what < 0 || cover < 1.0) {
      back = heaven(vec2f(d.x * 0.92, d.y), 1.1, 0.0) + rainbow(d) * step(0.0, d.y); let show = select(0.0, 1.0, pass_ == 0);
      if (day() > 0.3 && u.sky.z < 0.3 && show > 0.0) {
        let at = vec2f((fract(time * 0.009) - 0.5) * 3.6, 0.40 + 0.03 * sin(time * 0.4) + 0.012 * u.bass); let e = d - at; let l = length(e * vec2f(1.0, 0.90)); let r = 0.082 * (1.0 + 0.05 * beat_); if (abs(e.x) < 0.12 && e.y > -0.19) { let lobe = e.x / sqrt(max(r * r - e.y * e.y * 0.81, 1e-5)); let col = mix(select(u.accent.rgb, u.second.rgb, fract(asin(clamp(lobe, -1.0, 1.0)) * 1.59 + 0.25) < 0.5), vec3f(1.0), 0.12) * (ambient() * 1.1 + sunlight() * 0.75); let throat = max(abs(e.x) - 0.030 - (e.y + 0.10) * 0.75, max(e.y + 0.055, -e.y - 0.105)); back = mix(back, col, smoothstep(0.002, -0.002, min(l - r, throat))); back = mix(back, vec3f(0.33, 0.20, 0.11), smoothstep(0.002, -0.001, box(e + vec2f(0.0, 0.142), vec2f(0.016, 0.012), 0.002))); back = mix(back, vec3f(0.12), smoothstep(0.0022, 0.0, abs(abs(e.x) - 0.014 - (e.y + 0.13) * 0.45)) * step(e.y, -0.10) * step(-0.132, e.y)); }
        for (var i = 0; i < 6; i++) { let j = f32(i); let q = d - vec2f(1.7 - fract(time * 0.021 + 0.3) * 3.6 + 0.075 * j - 0.02 * f32(i % 2) * j, 0.37 + 0.035 * abs(j - 2.5) + 0.02 * sin(time * 0.7 + j)); if (abs(q.x) > 0.03 || abs(q.y) > 0.03) { continue; } let flap = 0.5 + 0.9 * sin(time * 9.0 + j * 1.3) * (0.4 + u.beat); back = mix(back, vec3f(0.10, 0.11, 0.15), smoothstep(0.0032, 0.0012, abs(q.y - abs(q.x) * flap + 0.004)) * step(abs(q.x), 0.020)); }
      }
      if (night > 0.6 && u.sky.y < 0.6 && u.energy > 0.35 && since() < 2.2 && show > 0.0) { for (var i = 0; i < 3; i++) { let h = hash2(vec2f(u.eye.x * 3.0 + f32(i), 91.0)); let t = since() - 0.22 * f32(i); if (t < 0.0) { continue; } let at = vec2f((h.x - 0.5) * 1.7, 0.36 + 0.14 * h.y); let e = d - at + vec2f(0.0, 0.05 * t * t); let l = length(e); let r = 0.26 * (1.0 - exp(-t * 2.6)); if (l > r + 0.05) { continue; } let a = atan2(e.y, e.x) / TAU * 26.0; let id = floor(a); let hh = hash2(vec2f(id, f32(i) + u.eye.x)); let dot_ = length(vec2f((fract(a) - 0.5) / 26.0 * TAU * l, l - r * (0.55 + 0.45 * hh.x))); let tail = smoothstep(0.004, 0.0, abs(fract(a) - 0.5) / 26.0 * TAU * l) * smoothstep(r * 0.2, r, l) * step(l, r * (0.55 + 0.45 * hh.x)); back += mix(hue(h.x), tint(hh.y), 0.4) * (exp(-dot_ * 170.0) * 1.6 + tail * 0.35) * exp(-t * 1.5); } }
      back = skyline(d, back);
    }
    if (pass_ == 1) { seen = best; } else if (what >= 0) { first = best; }
    if (what < 0) { c += k * back; k = 0.0; break; }
    let hit = ro + rd * best; let f = best * px() * 1.1 / max(abs(dot(rd, n)), 0.22); let lam = max(dot(n, sun), 0.0); let light = ambient() * (0.75 + 0.25 * n.y) + sunlight() * lam * 1.05; var s = vec3f(0.0);
    if (part == 0) {
      let b = block(what); if (abs(n.y) > 0.5) { s = vec3f(0.30, 0.30, 0.32) * light; } else {
        let front = abs(n.z) > 0.5; var q: vec2f; var r: vec3f; var wide: f32; if (front) { q = vec2f(hit.x - b.x0, hit.y); r = vec3f(rd.x, rd.y, rd.z); wide = b.x1 - b.x0; } else { wide = b.z1 - b.z0; if (n.x > 0.0) { q = vec2f(hit.z - b.z0, hit.y); r = vec3f(rd.z, rd.y, -rd.x); } else { q = vec2f(b.z1 - hit.z, hit.y); r = vec3f(-rd.z, rd.y, rd.x); } }
        s = facade(what, b, front, q, r, wide, f, lam); if (what == 0 && front) { let v = balcony(q - r.xy / r.z * 0.10, b, f, ambient() + sunlight() * lam); s *= 1.0 - 0.28 * smoothstep(0.0, 0.08, 0.10 - fract((q.y - b.base) / FLOOR + 0.20)) * step(b.base + 0.3, q.y); s = mix(s, v.rgb, v.a); }
        s += vec3f(1.0, 0.72, 0.40) * 0.42 * exp(-hit.y * 1.3) * night * plaster(what, 0.5) * (0.6 + 0.5 * beat_);
      }
    } else if (part == 1) {
      // Ardoises et lucarnes.
      let b = block(what); let e = select(vec2f(hit.z, hit.y), vec2f(hit.x - b.x0, hit.y), abs(n.z) > 0.3); let v = vec2f(e.x * 13.0 + 0.5 * floor(e.y * 26.0), e.y * 26.0); s = vec3f(0.23, 0.26, 0.31) * (0.80 + 0.35 * hash(floor(v)) * smoothstep(0.02, 0.006, f)) * (1.0 - 0.25 * smoothstep(0.85, 1.0, fract(v.y))) * light + sunlight() * 0.03; s = mix(s, air(0.8, 0.4) * 0.8, 0.25 * wet);
      if (what == 0 && n.z < -0.3) { let x = e.x / 1.90 * 3.0; let id = vec2f(floor(x) + 700.0, 3.0); let o = vec2f((fract(x) - 0.5) * 0.633, hit.y - b.tall - 0.20); let d_ = box(o, vec2f(0.105, 0.115), 0.004); let l = lamp_of(id, vec2f(floor(x), 5.0), vec2f(3.0, 6.0)); let hat = max(abs(o.x) * 0.55 + o.y - 0.195, -o.y + 0.105); s = mix(s, vec3f(0.80, 0.77, 0.70) * light, smoothstep(0.022 + f, 0.022 - f, d_)); s = mix(s, vec3f(0.17, 0.19, 0.23) * light, smoothstep(f, -f, hat)); let bar_ = min(abs(o.x), abs(o.y - 0.02)); s = mix(s, mix(l.c * l.k * (0.75 + 0.25 * o.y / 0.115) + ambient() * 0.12, air(0.5, 0.5), 0.12 + 0.22 * day()), smoothstep(f, -f, d_)); s = mix(s, vec3f(0.80, 0.77, 0.70) * light, smoothstep(0.006 + f, 0.006 - f, bar_) * step(d_, 0.0)); }
    } else if (part == 2) { s = vec3f(0.52, 0.27, 0.20) * (0.85 + 0.25 * step(0.5, fract(hit.y * 20.0))) * light; } else {
      let paint = mix(tint(f32(what / 2)), vec3f(0.9), 0.12); s = paint * light * 0.9 + air(0.7, 0.5) * 0.16; if (what % 2 == 1) { s = mix(vec3f(0.05, 0.06, 0.08), air(0.6, 0.5), 0.45); } if (hit.y < 0.09) { s = vec3f(0.03); }
    }
    if (cover < 1.0) { s = mix(back, s, cover); } let mist = 1.0 - exp(-best * best * (0.0012 + 0.010 * u.sky.z)); c += k * mix(s, air(0.10, 0.5), mist * 0.55); k = 0.0; break;
  }
  // Devant la façade : arbres, passants, réverbères, néon du toit, fumée.
  let rd0 = normalize(fw * 1.28 + sd * p.x + cross(fw, sd) * p.y); let light0 = ambient() + sunlight() * 0.75;
  let row = ro0.y + rd0.y * (-0.40 - ro0.z) / rd0.z;
  if (row < 1.75) { for (var i = 0; i < 4; i++) {
    let x = -3.45 + 2.3 * f32(i); let post = vec3f(x, 0.0, -0.44); let t = (post.z - ro0.z) / rd0.z; let h = ro0 + rd0 * t; let f = t * px(); if (abs(h.x - x) < 0.20 && h.y > 0.0 && h.y < 1.30) { let stem = max(abs(h.x - x) - 0.011 - 0.008 * step(h.y, 0.16), h.y - 1.12); let head = box(vec2f(h.x - x, h.y - 1.17), vec2f(0.036, 0.055), 0.006); c = mix(c, vec3f(0.045, 0.05, 0.06) * (0.6 + light0), smoothstep(f, -f, min(stem, head))); c = mix(c, vec3f(1.0, 0.80, 0.50) * (0.30 * day() + night * (0.9 + 0.3 * beat_)), smoothstep(f, -f, box(vec2f(h.x - x, h.y - 1.165), vec2f(0.026, 0.038), 0.004))); }
    if (night > 0.02 && abs(h.x - x) < 0.9) { c += vec3f(1.0, 0.70, 0.38) * glare(ro0, rd0, vec3f(x, 1.165, -0.44), 99.0, 0.55 + 0.25 * beat_) * night * 0.75; }
  } }
  // Arbres : une boule de feuilles mouvante, son tronc.
  if (row < 1.70) { for (var i = 0; i < 4; i++) {
    let x = select(select(select(4.55, -4.45, i == 2), 2.34, i == 1), -2.20, i == 0); let t = (-0.36 - ro0.z) / rd0.z; let h = ro0 + rd0 * t; let f = t * px(); let o = vec2f(h.x - x, h.y - 0.98); if (abs(o.x) > 0.48 || h.y < 0.0 || o.y > 0.62) { continue; } let trunk = max(abs(o.x) - 0.022 - 0.02 * smoothstep(0.3, 0.0, h.y), max(h.y - 0.85, -h.y)); c = mix(c, vec3f(0.20, 0.13, 0.08) * light0, smoothstep(f, -f, trunk)); let sway = vec2f(0.022 * sin(time * 1.3 + x * 3.0) * (0.4 + u.bass) + 0.02 * u.sky.z, 0.0) * (o.y + 0.5); let q = o - sway; let n1 = noise(q * 9.0 + x * 5.0); let n2 = 0.62 * noise(q * 27.0 + x * 9.0) + 0.38 * noise(q * 66.0 + x); let r = length(q * vec2f(1.0, 0.86)) - 0.33 - 0.15 * (n1 - 0.5) - 0.07 * (n2 - 0.5) - 0.012 * beat_; if (r > f) { continue; }
    let a = clamp(0.5 - r / f * 0.5, 0.0, 1.0) * step(0.16, n2 + 0.55 * smoothstep(0.0, -0.10, r)); let leaf = mix(vec3f(0.10, 0.24, 0.09), vec3f(0.36, 0.50, 0.16), clamp(0.45 + 0.9 * q.y + 0.7 * (n2 - 0.5) + 0.35 * dot(normalize(q + 1e-4), vec2f(sun.x, 0.7)), 0.0, 1.0)); c = mix(c, leaf * (light0 + vec3f(1.0, 0.7, 0.4) * night * 0.14 * smoothstep(0.35, -0.3, q.y)) , a);
  } }
  // Passants : ils marchent au tempo, et ouvrent leur parapluie quand il pleut.
  if (row < 0.56) { for (var i = 0; i < 5; i++) {
    let j = f32(i); let g = hash2(vec2f(j, 55.0)); let dir = select(-1.0, 1.0, g.x > 0.5); let x = dir * (fract(time * (0.017 + 0.007 * g.y) + g.y + j * 0.2) - 0.5) * 12.0; let z = -0.30 - 0.05 * j * 0.5; let t = (z - ro0.z) / rd0.z; let h = ro0 + rd0 * t; let f = t * px(); let q = vec2f((h.x - x) * dir, h.y) / 1.30; if (abs(q.x) > 0.14 || q.y < 0.0 || q.y > 0.36) { continue; }
    let step_ = sin(u.go.x * 1.1 + j * 2.0) * 0.045; let hop = 0.010 * abs(cos(u.go.x * 1.1 + j * 2.0)) + 0.012 * u.up.x; let b = q - vec2f(0.0, hop); let coat_ = mix(hue(g.x), vec3f(0.35), 0.5) * light0 + vec3f(1.0, 0.7, 0.4) * night * 0.05; let legs = min(seg(b, vec2f(0.0, 0.10), vec2f(step_, 0.0)), seg(b, vec2f(0.0, 0.10), vec2f(-step_, 0.0))) - 0.010; let body = seg(b, vec2f(0.0, 0.115), vec2f(0.004, 0.185)) - 0.027; let head = length(b - vec2f(0.006, 0.243)) - 0.0235; let s = f / 1.3; c = mix(c, vec3f(0.10, 0.11, 0.16) * light0, smoothstep(s, -s, legs)); c = mix(c, coat_, smoothstep(s, -s, body)); c = mix(c, vec3f(0.70, 0.50, 0.38) * light0, smoothstep(s, -s, head));
    let open_ = smoothstep(0.08, 0.35, u.sky.z); if (open_ > 0.0) { let e = b - vec2f(0.012, 0.262); let dome = max(length(e * vec2f(1.0, 1.35)) - 0.092 * open_, -e.y); c = mix(c, hue(g.y) * 0.8 * light0, smoothstep(s, -s, dome)); c = mix(c, vec3f(0.08), smoothstep(0.0022 + s, 0.0022 - s, abs(e.x)) * step(e.y, 0.06) * step(-0.09, e.y)); }
  } }
  // Enseigne de néon sur le toit : une croche dans son cercle, qui bat.
  { let t = (0.42 - ro0.z) / rd0.z; let h = ro0 + rd0 * t; let q = (h.xy - vec2f(0.30, 3.48)) / 0.27; if (dot(q, q) < 9.0) { let f = t * px() / 0.27; let on = (0.30 + 0.85 * u.beat) * (0.25 + 0.75 * night) * u.look.y; let note_ = abs(quaver(q * 1.35)) / 1.35; let ring = abs(length(q) - 1.0); let post = max(abs(abs(q.x) - 0.5) - 0.02, max(q.y + 0.86, -q.y - 1.5)); c = mix(c, vec3f(0.06) * (0.5 + light0), smoothstep(f, -f, post)); let a = smoothstep(0.045 + f, 0.045 - f, ring); let b = smoothstep(0.030 + f, 0.030 - f, note_); c = mix(c, vec3f(0.24) * light0, max(a, b) * (1.0 - 0.8 * night)); c += (u.accent.rgb * (a + 0.40 * exp(-ring * 5.0)) + u.second.rgb * (b + 0.35 * exp(-note_ * 6.0)) + vec3f(0.6) * max(smoothstep(0.020 + f, 0.020 - f, ring), smoothstep(0.012 + f, 0.012 - f, note_))) * on; } }
  // Un chat sur le faîte d'à côté : sa queue bat la mesure, il tourne la tête sur les coups forts.
  { let t = (0.62 - ro0.z) / rd0.z; let h = ro0 + rd0 * t; let q = (h.xy - vec2f(1.36, 2.855)) / 0.42; if (abs(q.x) < 0.5 && q.y > -0.02 && q.y < 0.62) { let f = t * px() / 0.42; let look = 0.018 * sin(u.time * 0.6); let head = q - vec2f(0.075 + look, 0.255 + 0.012 * u.up.x); let e = vec2f(abs(head.x), head.y); var d = min(length((q - vec2f(0.0, 0.085)) * vec2f(1.0, 0.82)) - 0.085, seg(q, vec2f(0.035, 0.10), vec2f(0.065, 0.20)) - 0.050); d = min(d, length(head * vec2f(1.0, 1.12)) - 0.062); d = min(d, max(dot(e - vec2f(0.040, 0.085), vec2f(0.80, 0.60)), max(-e.y + 0.03, 0.022 - e.x))); let w = q.x + 0.08; let tail = vec2f(w, q.y - 0.03 - 0.16 * smoothstep(0.0, -0.26, w) * (0.35 + 0.65 * sin(u.go.x * 0.7854))); d = min(d, max(abs(tail.y) - 0.017, max(w, -w - 0.26))); c = mix(c, vec3f(0.05, 0.045, 0.055) + light0 * 0.10, smoothstep(f, -f, d)); let eye = length(vec2f(abs(head.x - 0.006) - 0.026, head.y - 0.004)) - 0.0105; c = mix(c, vec3f(0.75, 0.95, 0.30) * (0.55 + 0.6 * night), smoothstep(f, -f, eye) * step(0.03, fract(time * 0.23))); } }
  // Phares des voitures.
  if (row < 0.9) { for (var i = 0; i < 2; i++) { let dir = select(-1.0, 1.0, i == 0); let x = (fract(time * (0.050 + 0.012 * f32(i)) + 0.4 * f32(i)) - 0.5) * 22.0 * dir; let z = select(-1.55, -0.95, i == 0); c += vec3f(1.0, 0.92, 0.74) * glare(ro0, rd0, vec3f(x + dir * 0.41, 0.15, z - 0.10), first, 0.42) * (night + 0.25 * u.sky.z) * 0.9 + vec3f(1.0, 0.10, 0.06) * glare(ro0, rd0, vec3f(x - dir * 0.41, 0.16, z - 0.10), first, 0.24) * (night + 0.2) * 0.8; } }
  // Fumée des cheminées : une bouffée par coup de grosse caisse.
  for (var i = 0; i < 2; i++) { let at = select(vec3f(1.72, 3.26, 0.62), vec3f(-0.52, 3.40, 0.62), i == 0); let t = (at.z - ro0.z) / rd0.z; let h = ro0.xy + rd0.xy * t - at.xy; if (h.y < 0.0 || h.y > 1.3 || abs(h.x - 0.2 * h.y) > 0.5) { continue; } let w = 0.05 + 0.20 * h.y; let mid = 0.16 * h.y + 0.09 * sin(h.y * 5.0 - time * 0.9) * h.y; let puff = noise(vec2f((h.x - mid) / w * 1.3, h.y * 5.0 - time * 1.1) + f32(i) * 7.0); let a = smoothstep(1.0, 0.2, abs(h.x - mid) / w) * smoothstep(0.30, 0.75, puff) * smoothstep(1.3, 0.2, h.y) * (0.20 + 0.45 * u.up.x); c = mix(c, vec3f(0.72, 0.74, 0.78) * (ambient() + sunlight() * 0.6) + vec3f(0.02), a); }
  c = rained(c, vec2f(p.x, -p.y)); c *= 1.0 + 0.03 * beat_; return dither(film(c * mix(1.75, 1.60, day())) * vignette(in.uv, 0.32), in.uv);
}
