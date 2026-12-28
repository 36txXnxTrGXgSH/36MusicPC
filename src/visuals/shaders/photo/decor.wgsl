// Les pays que traversent les jeux : campagne, paradis, ville, forêt sombre, gothique. On passe de l'un
// à l'autre en avançant : son relief se lève au loin, puis ses arbres et ses murs, puis son sol.
fn bright() -> vec3f { return ambient() * (1.15 + 1.15 * is_night()) + sunlight() * 0.75; }
fn is_night() -> f32 { return 1.0 - day(); }
// Brume à l'horizon, où tout se fond.
fn fog_() -> vec3f { return air(0.03, 0.5) * (1.0 + 1.1 * is_night()); }
// Le pays qu'on trouvera dans `s` secondes de route.
fn country(s: f32) -> i32 { return i32(select(u.land.x, u.land.y, s > u.land.z) + 0.5); }
// Relief au loin, en hauteur au-dessus de l'horizon.
fn relief(k: i32, x: f32) -> f32 {
  switch k {
    case 0: { let i = floor(x * 11.0); let h = hash(vec2f(i, 3.0)); let e = fract(x * 11.0) - 0.5; return 0.030 + 0.070 * noise(vec2f(x * 1.3, 1.0)) + 0.016 * step(0.45, h) * sqrt(max(1.0 - 4.0 * e * e, 0.0)) * h; }
    case 1: { let c = x * 0.42 + 0.3; let i = floor(c); let h = hash(vec2f(i, 5.0)); let e = (fract(c) - 0.3 - 0.4 * h) / 0.42; return max(0.004, (0.10 + 0.11 * h) * exp(-abs(e) * 5.5) + 0.012 * noise(vec2f(x * 14.0, 2.0)) - 0.024); }
    case 2: { let i = floor(x * 7.0); let h = hash2(vec2f(i, 7.0)); let e = abs(fract(x * 7.0) - 0.5); return 0.045 + 0.17 * h.x * h.x + 0.030 * step(0.75, h.y) * step(e, 0.03) + 0.018 * step(0.6, h.y) * step(e, 0.22); }
    case 3: { let i = floor(x * 13.0); let h = hash(vec2f(i, 9.0)); let e = 1.0 - 2.0 * abs(fract(x * 13.0) - 0.5); return 0.040 + 0.055 * noise(vec2f(x * 1.9, 4.0)) + (0.022 + 0.040 * h) * e * (0.80 + 0.20 * step(0.5, fract(e * 4.0))); }
    default: { let i = floor(x * 4.2); let h = hash2(vec2f(i, 13.0)); let e = abs(fract(x * 4.2) - 0.5); let wall = 0.050 + 0.030 * h.y + 0.008 * step(0.5, fract(x * 46.0)); if (h.x < 0.45 || e > 0.17) { return wall; } let t = 0.075 + 0.085 * h.y; return max(wall, t + (0.17 - e) * 0.52 + 0.010 * step(e, 0.012)); }
  }
}
fn foliage(k: i32) -> vec3f { switch k { case 0: { return vec3f(0.18, 0.34, 0.13); } case 1: { return vec3f(0.12, 0.36, 0.25); } case 2: { return vec3f(0.24, 0.27, 0.34); } case 3: { return vec3f(0.060, 0.095, 0.085); } default: { return vec3f(0.16, 0.13, 0.20); } } }
// Ciel et relief : `d` depuis l'horizon, `run` le chemin parcouru de côté.
fn faraway(d: vec2f, wide: f32, run: f32) -> vec3f {
  var c = heaven(d, wide, run * 0.12) * (1.0 + 1.1 * is_night()) + rainbow(d); if (d.y > 0.33) { return c; }
  let m = slip(13.0, 5.0, u.land.z); let x = d.x + run * 0.22; let a = i32(u.land.x + 0.5); let b = i32(u.land.y + 0.5); let breath = 1.0 + 0.22 * band(abs(fract(x * 0.31) * 2.0 - 1.0) * 0.8) * u.look.y; let ha = relief(a, x) * (1.0 - m) * breath; let hb = relief(b, x + 40.0) * m * breath; let k = select(a, b, hb >= ha); let h = max(ha, hb); let s = smoothstep(0.0012, -0.0012, d.y - h);
  if (s > 0.0) {
    var g = foliage(k) * bright() * (0.75 + 0.45 * d.y / h); g = mix(g, fog_(), 0.36 + 0.30 * smoothstep(h, 0.0, d.y));
    // Fenêtres lointaines de la ville et des châteaux.
    if (k == 2 || k == 4) { let w = vec2f(x * select(54.0, 84.0, k == 2), d.y * 92.0); let i = floor(w); let q = hash2(i + 3.0); let e = abs(fract(w) - 0.5); let on = step(select(0.90, 0.62, k == 2), q.x) * smoothstep(0.36, 0.26, max(e.x, e.y)) * step(d.y, h - 0.012); g += mix(vec3f(1.0, 0.72, 0.38), tint(q.y), 0.45) * on * (0.15 + 0.85 * is_night()) * (0.15 + 0.9 * band(q.y)) * 0.7; }
    if (k >= 3) { g = mix(g, fog_() + vec3f(0.02, 0.03, 0.03), 0.55 * exp(-d.y * 34.0)); }
    c = mix(c, g, s);
  }
  return c;
}
fn cutout(d: f32, f: f32) -> f32 { return clamp(0.5 - d / f * 0.5, 0.0, 1.0); }
fn limb(p: vec2f, a: vec2f, b: vec2f, r0: f32, r1: f32) -> f32 { let e = b - a; let t = clamp(dot(p - a, e) / dot(e, e), 0.0, 1.0); return length(p - a - e * t) - mix(r0, r1, t); }
// Ce qui borde la route : `q` de −0,5 à 0,5 en largeur, de 0 à 1 en hauteur. Couleur et opacité.
fn landmark(k: i32, q: vec2f, h: vec2f, f: f32) -> vec4f {
  if (abs(q.x) > 0.5 || q.y < -f || q.y > 1.02) { return vec4f(0.0); } let lit = bright(); let night = is_night(); var c = vec3f(0.0); var a = 0.0;
  switch k {
    case 0: {
      if (h.x < 0.66) {
        let sway = 0.012 * sin(u.time * 1.4 + h.y * 30.0) * (0.4 + u.bass); let e = q - vec2f(sway, 0.60); let n = noise(e * 8.0 + h * 40.0); let n2 = noise(e * 30.0 + h * 9.0); let crown = length(e * vec2f(1.0, 0.86)) - 0.27 - 0.14 * (n - 0.5) - 0.06 * (n2 - 0.5); a = cutout(limb(q, vec2f(0.0), vec2f(0.0, 0.45), 0.034, 0.020), f); c = vec3f(0.24, 0.16, 0.10) * lit;
        let b = cutout(crown, f); let season = mix(vec3f(0.34, 0.50, 0.14), vec3f(0.70, 0.46, 0.12), step(0.82, h.y)); c = mix(c, mix(season * 0.28, season, clamp(0.50 + 1.1 * e.y + 0.8 * (n2 - 0.5), 0.0, 1.0)) * lit, b); a = max(a, b);
      } else if (h.x < 0.83) {
        // Moulin : ses ailes tournent, plus vite dans les passages forts.
        a = cutout(max(abs(q.x) - 0.105 + 0.10 * q.y, q.y - 0.56), f); c = vec3f(0.78, 0.74, 0.66) * (0.8 + 0.9 * q.x) * lit; let door = cutout(box(q - vec2f(0.0, 0.07), vec2f(0.026, 0.07), 0.01), f); c = mix(c, vec3f(0.30, 0.18, 0.10) * lit, door); let e = rot(u.go.x * 0.12 + h.y * 6.0) * (q - vec2f(0.0, 0.56)); let g = abs(e); let blade = max(min(g.x, g.y) - 0.016 - 0.030 * step(0.10, max(g.x, g.y)) * step(0.0, e.x * e.y * (g.x - g.y)), max(g.x, g.y) - 0.40); let b = cutout(blade, f); c = mix(c, vec3f(0.88, 0.83, 0.74) * lit, b); a = max(a, b);
      } else {
        let wall = box(q - vec2f(0.0, 0.13), vec2f(0.25, 0.14), 0.002); let roof = max(abs(q.x) * 0.62 + q.y - 0.465, 0.255 - q.y); a = max(cutout(wall, f), cutout(roof, f)); c = mix(vec3f(0.60, 0.17, 0.12) * (0.86 + 0.18 * step(0.5, fract(q.x * 26.0))), vec3f(0.30, 0.26, 0.26), step(0.255, q.y)) * lit; let gate = box(q - vec2f(0.0, 0.09), vec2f(0.08, 0.09), 0.0); c = mix(c, vec3f(0.92, 0.88, 0.80) * lit, cutout(min(abs(gate) - 0.007, max(abs(abs(q.x) - abs(q.y - 0.09) * 0.89) - 0.006, gate)), f)); let hole = length(q - vec2f(0.0, 0.32)) - 0.030; c = mix(c, vec3f(0.12) * lit + vec3f(1.0, 0.75, 0.4) * night * (0.4 + 0.6 * u.beat), cutout(hole, f));
      }
    }
    case 1: {
      if (h.x < 0.78) {
        let bow = (h.y - 0.5) * 0.36; let x = bow * q.y * q.y / 0.47; a = cutout(max(abs(q.x - x) - 0.024 + 0.010 * q.y, q.y - 0.69), f); c = vec3f(0.52, 0.38, 0.24) * (0.80 + 0.25 * step(0.4, fract(q.y * 26.0))) * (1.0 + 6.0 * (q.x - x)) * lit; var e = q - vec2f(bow, 0.69); e = rot(0.10 * sin(u.time * 1.1 + h.y * 20.0) * (0.5 + u.bass)) * e; e.y += 1.15 * e.x * e.x; let l = length(e); let t = atan2(e.y, e.x); let leaf = l - 0.37 * pow(abs(cos(t * 3.5 + h.y)), 0.55) - 0.03 * (fract(l * 34.0) - 0.5); let b = cutout(leaf, f) * step(-0.24, e.y); c = mix(c, mix(vec3f(0.08, 0.27, 0.12), vec3f(0.38, 0.62, 0.20), clamp(0.55 + 1.5 * e.y + 0.5 * (l - 0.2), 0.0, 1.0)) * lit, b); a = max(a, b); let nut = cutout(length(vec2f(abs(q.x - bow) - 0.022, q.y - 0.665)) - 0.021, f); c = mix(c, vec3f(0.36, 0.22, 0.12) * lit, nut); a = max(a, nut);
      } else {
        let e = q - vec2f(0.0, 0.36); a = cutout(max(abs(q.x) - 0.010, q.y - 0.52), f); c = vec3f(0.85) * lit; let dome = max(length(e * vec2f(1.0, 1.35)) - 0.26, -e.y); let b = cutout(dome, f); c = mix(c, select(vec3f(0.95, 0.93, 0.88), mix(hue(h.y), vec3f(1.0), 0.15), fract(atan2(e.x, e.y + 0.16) * 2.6 + 0.25) < 0.5) * lit, b); a = max(a, b); let towel = cutout(box(q - vec2f(0.16, 0.022), vec2f(0.15, 0.020), 0.008), f); c = mix(c, tint(h.y) * lit, towel); a = max(a, towel);
      }
    }
    case 2: {
      let wide = 0.33 + 0.15 * h.x; let tall = 0.42 + 0.54 * h.y; let d = max(abs(q.x) - wide, q.y - tall); a = max(cutout(d, f), cutout(max(abs(q.x - 0.1) - 0.006, q.y - tall - 0.05), f)); let g = vec2f((q.x + wide) / wide * 3.5, q.y * 19.0); let i = floor(g); let e = abs(fract(g) - 0.5); let w = hash2(i + floor(h * 90.0)); let glass = smoothstep(0.37 + f * 9.0, 0.31, e.x) * smoothstep(0.36 + f * 12.0, 0.28, e.y) * step(0.055, q.y) * step(q.y, tall - 0.03); let wall = mix(vec3f(0.44, 0.40, 0.40), hue(h.x * 3.0), 0.18) * lit; let on = step(0.42, w.x) * (0.18 + 0.95 * band(w.y)) * (0.10 + 0.95 * night); c = mix(wall, air(0.35 + 0.4 * q.y, 0.5) * 0.65 + mix(vec3f(1.0, 0.76, 0.44), tint(w.y), 0.35 * step(0.6, w.y)) * on, glass);
      // Enseigne verticale, et vitrines au pied.
      let sign_ = box(q - vec2f((h.y - 0.5) * wide, tall * 0.62), vec2f(0.030, 0.13), 0.01); if (h.x > 0.35) { let glyph = step(0.35, fract(q.y * 26.0)) * step(0.30, hash(floor(vec2f(q.x * 60.0, q.y * 78.0)))); c = mix(c, mix(vec3f(0.05), hue(h.x), 0.20 + 0.80 * glyph * (0.3 + 0.7 * u.beat)), cutout(sign_, f) * step(q.y, tall)); c += hue(h.x) * exp(-max(sign_, 0.0) * 26.0) * 0.30 * night; } c = mix(c, mix(vec3f(0.06), tint(h.x) * (0.4 + 0.6 * u.level1.y), 0.25 + 0.6 * night), step(q.y, 0.045) * step(0.1, fract(q.x * 9.0)));
    }
    case 3: {
      let s = select(-1.0, 1.0, h.x > 0.5); let p = vec2f(q.x * s, q.y); let w = 0.02 * sin(q.y * 14.0 + h.y * 20.0); let e = p - vec2f(w, 0.0); var d = limb(e, vec2f(0.0), vec2f(0.03, 0.52), 0.052, 0.026); d = min(d, limb(e, vec2f(0.03, 0.50), vec2f(-0.10, 0.93), 0.026, 0.004)); d = min(d, limb(e, vec2f(0.03, 0.50), vec2f(0.27, 0.82), 0.024, 0.004)); d = min(d, limb(e, vec2f(0.02, 0.36), vec2f(-0.30, 0.62), 0.022, 0.004)); d = min(d, limb(e, vec2f(-0.17, 0.52), vec2f(-0.20, 0.76), 0.012, 0.003)); d = min(d, limb(e, vec2f(0.16, 0.67), vec2f(0.36, 0.66), 0.012, 0.003)); d = min(d, limb(e, vec2f(-0.03, 0.71), vec2f(0.10, 0.90), 0.012, 0.003)); d = min(d, limb(e, vec2f(0.0, 0.03), vec2f(0.15, -0.01), 0.030, 0.008)); d = min(d, limb(e, vec2f(0.0, 0.03), vec2f(-0.15, -0.01), 0.030, 0.008)); a = cutout(d, f); c = vec3f(0.19, 0.16, 0.15) * (0.6 + 0.8 * noise(q * vec2f(60.0, 9.0))) * (0.35 + lit) + vec3f(0.04, 0.05, 0.08) * smoothstep(-0.012, 0.0, d);
      // Des yeux dans le tronc : ils s'ouvrent sur les temps.
      let o = vec2f(abs(e.x - 0.012) - 0.017, e.y - 0.27); let eye = length(o * vec2f(1.0, 1.0 / max(0.25 + 0.9 * u.beat, 0.1))) - 0.0095; c = mix(c, mix(vec3f(0.55, 1.0, 0.35), hue(h.y), 0.4) * (0.6 + 0.6 * u.beat), cutout(eye, f) * step(0.25, h.y)); let cap = length((q - vec2f(0.24 * s, 0.045)) * vec2f(1.0, 1.5)); let m = cutout(max(cap - 0.040, 0.030 - q.y), f); c = mix(c, vec3f(0.25, 0.95, 0.85) * (0.35 + 0.65 * u.level1.y), m); a = max(a, m); let foot = cutout(box(q - vec2f(0.24 * s, 0.015), vec2f(0.009, 0.018), 0.0), f); c = mix(c, vec3f(0.55, 0.60, 0.55) * (0.3 + lit), foot * (1.0 - m)); a = max(a, foot);
    }
    default: {
      if (h.x < 0.62) {
        let tall = 0.50 + 0.12 * h.y; let body = max(abs(q.x) - 0.135, q.y - tall); let roof = max((abs(q.x) - (0.98 - q.y) * 0.165 / (0.98 - tall)) * 0.93, tall - q.y); let side = vec2f(abs(q.x) - 0.155, q.y); let pin = min(max(abs(side.x) - 0.022, side.y - tall - 0.02), max((abs(side.x) - (tall + 0.17 - side.y) * 0.17) * 0.95, tall + 0.02 - side.y)); let d = min(min(body, roof), pin); a = max(cutout(d, f), cutout(max(min(abs(q.x) - 0.005, max(abs(q.x) - 0.018, abs(q.y - 1.0) - 0.004)), q.y - 1.015), f)); let row = floor(q.y * 34.0); let brick = abs(fract(vec2f(q.x * 17.0 + 0.5 * (row % 2.0), q.y * 34.0)) - 0.5); c = mix(vec3f(0.34, 0.31, 0.38), vec3f(0.17, 0.16, 0.24), step(tall, q.y)) * (0.86 + 0.14 * step(max(brick.x, brick.y), 0.44)) * (1.0 + 0.8 * q.x) * lit;
        // Vitrail en ogive : ses morceaux suivent le spectre.
        let g = vec2f(abs(q.x), q.y - 0.27); let ogive = select(max(g.x - 0.052, -g.y - 0.12), length(g - vec2f(-0.052, 0.0)) - 0.104, g.y > 0.0); let t = floor(vec2f(q.x * 44.0, q.y * 30.0)); let v = hash2(t + floor(h * 50.0)); let lead = max(abs(fract(q.x * 44.0) - 0.5), abs(fract(q.y * 30.0) - 0.5)); let glass = mix(hue(v.x), tint(v.y), 0.4) * (0.22 + 0.95 * band(v.y)) * (0.45 + 0.55 * night); c = mix(c, vec3f(0.05), cutout(ogive - 0.010, f)); c = mix(c, glass * step(lead, 0.42), cutout(ogive, f)); c += glass * exp(-max(ogive, 0.0) * 30.0) * 0.22 * night;
      } else {
        // Une grille, une croix, une stèle.
        let stone = select(max(abs(q.x) - 0.085, -q.y), length(q - vec2f(0.0, 0.17)) - 0.085, q.y > 0.17); let bars_ = max(min(max(abs(fract(q.x * 13.0) - 0.5) / 13.0 - 0.007, q.y - 0.25 - 0.012 * step(abs(fract(q.x * 13.0) - 0.5), 0.2)), min(abs(q.y - 0.20), abs(q.y - 0.06)) - 0.007), 0.10 - abs(q.x)); let cross_ = min(max(abs(q.x - 0.30) - 0.016, q.y - 0.44), max(abs(q.x - 0.30) - 0.075, abs(q.y - 0.34) - 0.016)); a = max(cutout(stone, f), max(cutout(bars_, f), cutout(cross_, f))); c = mix(vec3f(0.08, 0.08, 0.10), vec3f(0.44, 0.44, 0.48) * (0.8 + 0.3 * noise(q * 60.0)), max(cutout(stone, f), cutout(cross_, f))) * lit; let flame = length((q - vec2f(0.0, 0.045 + 0.006 * sin(u.time * 9.0))) * vec2f(1.0, 0.55)) - 0.012; c += vec3f(1.0, 0.62, 0.22) * (cutout(flame, f) * 1.1 + 0.35 * exp(-max(flame, 0.0) * 26.0)) * (0.4 + 0.6 * night);
      }
    }
  }
  return vec4f(c, a);
}
// Sol d'un pays, à `x` de la route et `s` le long du chemin : couleur, et part de reflet.
fn land_(k: i32, x: f32, s: f32, fine: f32) -> vec4f {
  let far_ = smoothstep(0.5, 0.08, fine); let g = vec2f(x, s);
  switch k {
    case 0: { let patch_ = noise(g * vec2f(0.16, 0.09) + 3.0); var c = mix(vec3f(0.20, 0.36, 0.10), vec3f(0.62, 0.52, 0.18), smoothstep(0.52, 0.60, patch_)); c *= 0.86 + 0.20 * step(0.5, fract(x * 0.9)) * far_ + 0.22 * (noise(g * 7.0) - 0.5) * far_; let f = hash2(floor(g * 2.6)); let bud = length(fract(g * 2.6) - 0.5 - (f - 0.5) * 0.6); return vec4f(mix(c, mix(hue(f.y), vec3f(1.0), 0.35), smoothstep(0.16, 0.08, bud) * step(0.72, f.x) * far_), 0.0); }
    case 1: { let shore = abs(x) - 3.5 - 0.7 * sin(s * 0.21) - 0.25 * sin(u.time * 0.9 + s * 0.5); let sand = vec3f(0.86, 0.74, 0.50) * (0.94 + 0.12 * (noise(g * 9.0) - 0.5) * far_); let sea = mix(vec3f(0.16, 0.66, 0.66), vec3f(0.03, 0.30, 0.50), smoothstep(0.0, 9.0, shore)) * (0.9 + 0.35 * smoothstep(0.62, 0.86, noise(g * vec2f(1.1, 2.3) + u.time * vec2f(0.4, 0.2))) * far_); let w = smoothstep(-0.05, 0.12, shore); return vec4f(mix(mix(sand, sea, w), vec3f(0.92, 0.96, 0.95), smoothstep(0.22, 0.0, abs(shore - 0.10)) * 0.75), 0.55 * w); }
    case 2: { let e = abs(fract(g * vec2f(0.9, 0.9)) - 0.5); let slab = smoothstep(0.47, 0.49, max(e.x, e.y)) * far_; return vec4f(vec3f(0.27, 0.27, 0.29) * (1.0 - 0.35 * slab) * (0.94 + 0.10 * noise(g * 5.0)), 0.16); }
    case 3: { let n = noise(g * vec2f(0.7, 0.5)); let f = hash2(floor(g * 1.7 + 7.0)); let spot = length(fract(g * 1.7 + 7.0) - 0.5 - (f - 0.5) * 0.6); return vec4f(mix(vec3f(0.105, 0.145, 0.095), vec3f(0.19, 0.16, 0.12), n) * (0.75 + 0.5 * noise(g * 6.0) * far_) + vec3f(0.10, 0.85, 0.70) * smoothstep(0.13, 0.03, spot) * step(0.80, f.x) * band(f.y) * 1.6 * far_, 0.06); }
    default: { let v = g * vec2f(1.5, 1.2); let row = floor(v.y); let q = vec2f(v.x + 0.5 * (row % 2.0), v.y); let e = abs(fract(q) - 0.5); let joint = smoothstep(0.38, 0.47, max(e.x, e.y)) * far_; return vec4f(vec3f(0.22, 0.20, 0.25) * (0.80 + 0.35 * hash(floor(q)) * far_) * (1.0 - 0.45 * joint), 0.12); }
  }
}
// Paysage entier vu de côté, qui défile : ciel, relief, bas-côté et sol.
fn vista(d: vec2f, wide: f32, run: f32, grown: f32) -> vec3f {
  if (d.y < 0.0) {
    // Les secondes de route se lisent en profondeur : le sol change d'abord au loin.
    let z = 0.16 / (0.02 - d.y); let k = country(z * 0.8 + 1.6 * noise(vec2f(d.x * 3.0 + run, z)) - 0.8); let g = land_(k, d.x * z * 1.4 + run * 1.4 + 6.0, z * 3.0, z * 0.02); return mix(g.rgb * bright(), air(0.1, 0.5), clamp(g.a * 0.5 + 0.5 * u.land.w * g.a + 0.16 * u.land.w, 0.0, 0.6)) * (0.80 + 0.20 * exp(d.y * 9.0));
  }
  var c = faraway(d, wide, run); let cell = 0.30 * grown; if (d.y < cell * 1.02) { let x = (d.x + run) / cell; let id = floor(x); let h = hash2(vec2f(id, 71.0)); let k = country(3.0 + 2.6 * (d.x / wide)); let size = select(0.72 + 0.26 * h.y, 1.0, k == 2); let o = landmark(k, vec2f((fract(x) - 0.5) / size, d.y / cell / size), h, px() / cell / size); c = mix(c, mix(o.rgb, fog_(), 0.12), o.a); }
  return c;
}
