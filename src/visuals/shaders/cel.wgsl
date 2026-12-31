// « Dessin animé » : tout est peint en aplats, posé sur deux images, avec les trucages du dessin à la main.
// Le décor, lui, avance à toutes les images. Personnages et lieux sont inventés.
// --- Silhouettes : hauteur 1, les pieds à y = 0, tournées vers la droite.
struct Pose { hip: vec2f, neck: vec2f, head: vec2f, hand: vec2f, off: vec2f, front: vec2f, back: vec2f, blade: f32 };
fn blend(a: Pose, b: Pose, k: f32) -> Pose { return Pose(mix(a.hip, b.hip, k), mix(a.neck, b.neck, k), mix(a.head, b.head, k), mix(a.hand, b.hand, k), mix(a.off, b.off, k), mix(a.front, b.front, k), mix(a.back, b.back, k), mix(a.blade, b.blade, k)); }
fn limb(p: vec2f, a: vec2f, b: vec2f, ra: f32, rb: f32) -> f32 { let e = b - a; let h = clamp(dot(p - a, e) / max(dot(e, e), 1e-6), 0.0, 1.0); return length(p - a - e * h) - mix(ra, rb, h); }
// L'articulation entre deux points, pliée du côté `side`.
fn joint(a: vec2f, b: vec2f, len: f32, side: f32) -> vec2f { let e = b - a; let d = min(length(e), len * 1.99); let h = sqrt(max(len * len - d * d * 0.25, 0.0)); return (a + b) * 0.5 + vec2f(-e.y, e.x) / max(length(e), 1e-4) * h * side; }
fn guard_(k: f32) -> Pose { let b = 0.010 * sin(u.time * 2.4 + k) + 0.012 * u.bass; return Pose(vec2f(0.0, 0.455 - b), vec2f(0.045, 0.775 - b * 1.4), vec2f(0.085, 0.885 - b * 1.5), vec2f(0.235, 0.600 + b), vec2f(0.180, 0.565 + b), vec2f(0.215, 0.02), vec2f(-0.215, 0.02), 1.02 + 2.0 * b); }
fn windup() -> Pose { return Pose(vec2f(-0.075, 0.405), vec2f(-0.105, 0.725), vec2f(-0.060, 0.835), vec2f(-0.160, 0.880), vec2f(-0.110, 0.850), vec2f(0.225, 0.02), vec2f(-0.300, 0.02), 2.55); }
fn slash() -> Pose { return Pose(vec2f(0.080, 0.345), vec2f(0.285, 0.600), vec2f(0.375, 0.680), vec2f(0.520, 0.420), vec2f(0.455, 0.400), vec2f(0.420, 0.02), vec2f(-0.420, 0.03), -0.55); }
fn stagger() -> Pose { return Pose(vec2f(-0.080, 0.420), vec2f(-0.205, 0.730), vec2f(-0.235, 0.850), vec2f(0.090, 0.760), vec2f(0.040, 0.720), vec2f(0.215, 0.05), vec2f(-0.290, 0.02), 1.95); }
// Course : huit poses par foulée, tenues sur deux.
fn runner(t: f32) -> Pose {
  let a = t * TAU; let s = sin(a); let c = cos(a); let up_ = 0.030 * abs(s); return Pose(vec2f(0.0, 0.455 + up_), vec2f(0.130, 0.755 + up_), vec2f(0.200, 0.850 + up_), vec2f(0.110 - 0.210 * c, 0.545 + 0.090 * abs(c) + up_), vec2f(0.110 + 0.230 * c, 0.555 + 0.100 * abs(c) + up_), vec2f(0.330 * c, 0.03 + 0.230 * max(-s, 0.0) + 0.06 * max(-c, 0.0)), vec2f(-0.330 * c, 0.03 + 0.230 * max(s, 0.0) + 0.06 * max(c, 0.0)), 0.0);
}
// Distance au corps. `wind` : vers où le vent couche le manteau.
fn body(p: vec2f, k: Pose, wind: f32) -> f32 {
  let shoulder = k.neck - vec2f(0.0, 0.045); var d = length((p - k.head) * vec2f(1.05, 0.95)) - 0.060; d = min(d, limb(p, k.head + vec2f(-0.030, 0.020), k.head + vec2f(-0.085 + 0.03 * wind, 0.005), 0.046, 0.010)); d = min(d, limb(p, k.neck, k.head, 0.030, 0.030)); d = min(d, limb(p, k.hip, shoulder, 0.068, 0.082));
  let e1 = joint(shoulder, k.hand, 0.165, -1.0); let e2 = joint(shoulder, k.off, 0.165, -1.0); d = min(d, min(limb(p, shoulder, e1, 0.042, 0.032), limb(p, e1, k.hand, 0.036, 0.022))); d = min(d, min(limb(p, shoulder, e2, 0.042, 0.030), limb(p, e2, k.off, 0.034, 0.022)));
  let k1 = joint(k.hip, k.front, 0.245, 1.0); let k2 = joint(k.hip, k.back, 0.245, 1.0); d = min(d, min(limb(p, k.hip, k1, 0.066, 0.046), limb(p, k1, k.front, 0.044, 0.026))); d = min(d, min(limb(p, k.hip, k2, 0.066, 0.046), limb(p, k2, k.back, 0.044, 0.026))); d = min(d, min(limb(p, k.front, k.front + vec2f(0.055, -0.008), 0.026, 0.016), limb(p, k.back, k.back + vec2f(0.055, -0.008), 0.026, 0.016)));
  // Le manteau : trois pans pointus qui traînent et claquent.
  let w = min(abs(wind), 1.8) * sign(wind); let flap = 0.018 * sin(posed(2.0, u.time) * 9.0) * w; for (var i = 0; i < 3; i++) { let j = f32(i); let a = k.hip + vec2f(0.030 * (1.0 - j) - 0.01, 0.03 - 0.01 * j); d = min(d, limb(p, a, k.hip + vec2f((0.05 + 0.095 * j) * w - 0.02, -0.225 + (0.035 + 0.050 * j) * abs(w) + flap * j), 0.070 - 0.010 * j, 0.012)); } return d;
}
// L'écharpe suit avec un temps de retard, en ondulant.
fn scarf(p: vec2f, k: Pose, wind: f32, seed: f32) -> f32 { let t = posed(2.0, u.time); var a = k.neck + vec2f(-0.02, 0.0); var d = limb(p, a, k.neck + vec2f(0.05, 0.005), 0.036, 0.034); for (var i = 1; i < 6; i++) { let j = f32(i); let b = a + vec2f(0.082 * wind, 0.030 * sin(t * 6.0 - j * 1.2 + seed) + 0.012 - 0.030 * (1.0 - min(abs(wind), 1.0))); d = min(d, limb(p, a, b, 0.030 - 0.003 * j, 0.028 - 0.0035 * j)); a = b; } return d; }
struct Look_ { coat: vec3f, rim: vec3f, cloth: vec3f, blade: vec3f };
// `flat_` : 0 dessin normal, 1 silhouette d'une seule couleur.
fn fighter(c0: vec3f, p0: vec2f, at: vec2f, s: f32, side: f32, k: Pose, wind: f32, o: Look_, armed: bool, light: vec2f, flat_: f32, plain: vec3f) -> vec3f {
  let p = (p0 - at) / s * vec2f(side, 1.0); if (abs(p.x) > 1.25 || p.y < -0.12 || p.y > 1.55) { return c0; } let f = px() / s; var c = c0;
  if (armed) { let d = vec2f(cos(k.blade), sin(k.blade)); let tip = k.hand + d * 0.62; let e = limb(p, k.hand + d * 0.07, tip, 0.0105, 0.0035); c = mix(c, mix(o.blade, plain, flat_), ink(e, f)); c = mix(c, mix(o.cloth, plain, flat_), ink(limb(p, k.hand - d * 0.07, k.hand + d * 0.05, 0.012, 0.012), f)); let g = rot(-k.blade) * (p - k.hand - d * 0.062); c = mix(c, mix(o.rim, plain, flat_), ink(box(g, vec2f(0.007, 0.034), 0.004), f)); }
  if (abs(p.x) < 0.80 && p.y < 1.06) { let b = body(p, k, wind); if (b < f) { let m = ink(b, f); var coat = plain; if (flat_ < 1.0) { let l = light * vec2f(side, 1.0); let edge = ink(-(body(p + l * 0.022, k, wind)), f); coat = mix(mix(o.coat, o.rim, edge), plain, flat_); } c = mix(c, coat, m); } }
  let y = p.y - k.neck.y; let x = (p.x - k.neck.x) * sign(wind); if (abs(y) < 0.30 && x > -0.12 && x < 0.44 * abs(wind) + 0.12) { let w = scarf(p, k, wind, side); c = mix(c, mix(mix(o.cloth, o.cloth * 0.55, ink(-(y + 0.012), f * 3.0)), plain, flat_), ink(w, f)); } return c;
}
// Crêtes de papier découpé.
fn ridge(x: f32, n: f32, h: f32, seed: f32) -> f32 { return h * (0.55 * noise(vec2f(x * n, seed)) + 0.30 * abs(zigzag(x * n * 1.7, seed + 3.0)) + 0.15 * noise(vec2f(x * n * 5.0, seed + 9.0))); }
fn flat_cloud(c: vec3f, p: vec2f, at: vec2f, s: f32, seed: f32, col: vec3f) -> vec3f { let q = (p - at) / s; if (abs(q.x) > 1.25 || abs(q.y - 0.18) > 0.22) { return c; } var d = max(abs(q.y - 0.045) - 0.045, abs(q.x) - 1.0); for (var i = 0; i < 6; i++) { let j = f32(i); let h = hash2(vec2f(j, seed)); d = min(d, max(length(q - vec2f(-0.75 + 0.30 * j, 0.0)) - 0.17 - 0.20 * h.x * (1.0 - abs(j - 2.5) * 0.22), -q.y)); } return mix(c, col, ink(d * s, px())); }
struct Hues { sky: vec3f, low: vec3f, disc: vec3f, far_: vec3f, near: vec3f, hot: vec3f };
// Couleurs du thème, gardées vives : un thème gris prend celles d'un soir d'été.
fn vivid(c: vec3f, other: vec3f) -> vec3f { let m = max(max(c.r, c.g), c.b); let s = (m - min(min(c.r, c.g), c.b)) / max(m, 0.05); return mix(other, c / max(m, 0.05), smoothstep(0.12, 0.40, s)); }
fn hues() -> Hues { let a = vivid(u.accent.rgb, vec3f(0.30, 0.42, 1.0)); let b = vivid(u.second.rgb, vec3f(1.0, 0.45, 0.25)); return Hues(a * 0.20 + vec3f(0.030, 0.015, 0.060), b * 0.66 + vec3f(0.06, 0.02, 0.05), mix(b, vec3f(1.0, 0.93, 0.70), 0.62), mix(b * 0.26, a * 0.24, 0.45) + vec3f(0.02, 0.0, 0.03), a * 0.045 + vec3f(0.020, 0.012, 0.030), mix(b, vec3f(1.0, 0.55, 0.12), 0.50)); }
// Ciel en quatre aplats, et son grand disque.
fn sky_(p: vec2f, h: Hues, at: vec2f, r: f32) -> vec3f { let y = floor((p.y + 0.50 + 0.05 * sin(p.x * 3.0 + u.time * 0.05)) * 5.0) / 5.0; var c = mix(h.low, h.sky, clamp(y * 1.15, 0.0, 1.0)); c *= 1.0 - 0.35 * sin(clamp(y * 1.15, 0.0, 1.0) * 3.14159); let d = length(p - at); c = mix(c, mix(c, h.disc, 0.22), ink(d - r * 1.36, px() * 2.0)); c = mix(c, mix(c, h.disc, 0.30), ink(d - r * 1.16, px() * 2.0)); return mix(c, h.disc * (0.92 + 0.10 * u.beat * u.look.y), ink(d - r, px() * 1.5)); }
fn duel(p0: vec2f) -> vec3f {
  let t = since(); let n = u.eye.x; let first = u.eye.w < 0.5; let f = u.look.y; let hard = 0.65 + 0.35 * max(u.ahead.y, u.ahead.z); let run = hitstop(max(t - 1.0 / CEL, 0.0), 4.0 + 5.0 * hard); let pose_t = posed(2.0, run); let h = hues(); let wide = ratio() * 0.5; let left_first = i32(n) % 2 == 0; let who = select(1.0, -1.0, left_first); let on_ = select(1.0, 0.0, first);
  let shake = jolt(t, 6.0) * 0.050 * hard * f * on_; let push = 1.0 + (0.16 * exp(-run * 3.5) * on_ - 0.05 * slip(0.21, 0.0, until())) * f; var p = p0 / push + shake + vec2f(0.0, 0.015); let ground = -0.300; let contact = vec2f(who * 0.02, ground + 0.235); let pan = u.time * 0.012;
  let frame_ = floor(t * CEL); let struck = on_ > 0.5 && t < 4.0 / CEL && f > 0.25;
  // Le décor : disque, nuages plats, crêtes, herbes au vent, à toutes les images.
  var c = sky_(p, h, vec2f(0.0, 0.020), 0.335 + 0.010 * u.bass * f); for (var i = 0; i < 5; i++) { let j = f32(i); let x = (fract(0.21 * j + pan * (0.5 + 0.2 * j)) - 0.5) * (ratio() + 1.0); c = flat_cloud(c, p, vec2f(x, 0.10 + 0.075 * j), 0.15 + 0.05 * hash(vec2f(j, 2.0)), j, mix(h.low, h.disc, 0.18 + 0.08 * j) * 0.85); }
  c = mix(c, mix(h.far_, h.low, 0.45), ink(p.y + 0.215 - ridge(p.x + pan, 3.1, 0.22, 1.0), px())); c = mix(c, h.far_, ink(p.y + 0.265 - ridge(p.x + pan * 2.0, 4.7, 0.16, 5.0), px())); let mound = ground - 0.012 + 0.020 * cos(p.x * 2.4); c = mix(c, h.near, ink(p.y - mound, px()));
  for (var i = 0; i < 2; i++) { let j = f32(i); let g = 95.0 - 30.0 * j; let gust = 0.35 + 0.30 * sin(u.time * 1.6 + p.x * 3.0) + 0.5 * exp(-run * 2.5) * on_; let y = p.y - mound; let x = p.x - y * gust * 1.1 - y * y * 4.0; let id = floor(x * g); let a = hash2(vec2f(id, j)); let tall = (0.022 + 0.060 * a.x) * (1.0 + 0.8 * j) + 0.020 * band(a.y) * f; if (y > -0.01 && y < tall) { c = mix(c, h.near * (1.0 + 0.9 * j), smoothstep(0.5, 0.36, abs(fract(x * g) - 0.5) + 0.42 * y / tall)); } }
  // Les deux adversaires : garde, élan, coup, puis retour en glissant.
  let back_ = slip(0.10, 0.95, pose_t); let load_ = slip(5.0 / CEL, 1.5 / CEL, until()); let home = 0.365 + 0.018 * sin(u.time * 0.7); let next_ = -who; let s = 0.420;
  var xa = who * mix(0.120, home, back_ * on_ + 1.0 - on_); var xb = -who * mix(0.150 + 0.16 * slip(0.0, 0.25, run), home, back_ * on_ + 1.0 - on_); var ka = blend(slash(), guard_(1.0), slip(0.30, 0.85, pose_t) * on_ + 1.0 - on_); var kb = blend(stagger(), guard_(4.0), slip(0.35, 0.95, pose_t) * on_ + 1.0 - on_);
  // Celui qui va frapper au prochain coup prend son élan.
  if (load_ > 0.0) { kb = blend(kb, windup(), load_); xb += who * 0.0 - who * 0.030 * load_; }
  let gale = 0.9 + 0.2 * sin(u.time * 1.3) + 1.2 * exp(-run * 2.0) * on_; let light = vec2f(0.0, 0.0); let blue = Look_(mix(h.near, vec3f(0.05, 0.09, 0.19), 0.7), mix(h.disc, vec3f(0.55, 0.85, 1.0), 0.45), mix(vec3f(0.16, 0.62, 0.90), tint(1.0), 0.4), vec3f(0.92, 0.97, 1.0)); let red = Look_(mix(h.near, vec3f(0.17, 0.03, 0.05), 0.7), mix(h.disc, vec3f(1.0, 0.70, 0.45), 0.45), mix(vec3f(0.92, 0.18, 0.16), tint(0.0), 0.4), vec3f(1.0, 0.95, 0.88)); var la = red; var lb = blue; if (left_first) { la = blue; lb = red; }
  let flash = select(0.0, 1.0, struck && frame_ == 1.0); let dark = vec3f(0.030, 0.020, 0.050); let paper = mix(h.disc, vec3f(1.0), 0.55) * 0.92; var fa = 0.0; var pa = paper; var pb = paper; var fb = flash;
  if (struck && frame_ >= 2.0) { let q = p - contact; if (frame_ < 3.0) { c = mix(dark, h.hot, needles(q, 120.0, 0.10, n)); pa = paper; pb = paper; } else { c = mix(paper, dark, needles(q, 84.0, 0.17, n + 2.0)); pa = dark; pb = mix(dark, h.hot, 0.55); } fa = 1.0; fb = 1.0; }
  else if (on_ > 0.5) {
    // Traits au pinceau sec dans le sillage de celui qui attaque.
    let z = streaks(vec2f((p.x - xa) * who * 0.9 - 0.02 - run * 0.6, p.y * 1.15 + 0.52), 26.0, n + floor(run * 12.0), 0.35); c = mix(c, mix(la.cloth, vec3f(1.0), 0.45), z * smoothstep(0.55, 0.1, run) * smoothstep(ground - 0.02, ground + 0.06, p.y) * smoothstep(0.30, 0.10, p.y) * 0.9);
  }
  c = fighter(c, p, vec2f(xb, ground), s, who, kb, -gale * 0.8, lb, true, vec2f(who * 0.55, 0.85), fb, pb); let ghost = exp(-pose_t * 5.0) * on_ * select(1.0, 0.0, struck && frame_ >= 2.0);
  // Copies de l'attaquant, de plus en plus pâles.
  for (var i = 5; i > 0; i--) { let j = f32(i); let g = ghost * pow(0.72, j); if (g > 0.03) { let c2 = fighter(c, p, vec2f(xa + who * 0.085 * j * (0.6 + 0.4 * ghost), ground), s, -who, ka, -1.6, la, false, vec2f(-who * 0.55, 0.85), 1.0, mix(la.cloth, h.hot, j / 5.0)); c = mix(c, c2, g * 0.85); } }
  c = fighter(c, p, vec2f(xa, ground), s, -who, ka, -gale, la, true, vec2f(-who * 0.55, 0.85), fa, pa);
  if (on_ > 0.5) {
    // Le coup étiré : un croissant plein, une seule pose.
    let q = (p - vec2f(xa, ground) - vec2f(-who * 0.10, 0.27)) * vec2f(-who, 1.0); if (t < 5.0 / CEL) { let l = length(q); let a = atan2(q.y, q.x); let k = (a + 0.75) / 2.95; let w = 0.090 * sin(3.14159 * clamp(k, 0.0, 1.0)) * (1.0 - 0.18 * frame_); let d = max(abs(l - 0.300) - w, max(-k, k - 1.0) * 0.3); let arc = select(mix(la.cloth, vec3f(1.0), 0.55), select(paper, h.hot, frame_ >= 3.0), struck && frame_ >= 2.0); c = mix(c, arc, ink(d, px())); c = mix(c, vec3f(1.0) * 0.96, ink(d + w * 0.9, px()) * step(frame_, 1.5)); }
    let k = (t - 3.0 / CEL) / (6.0 / CEL); c = mix(c, h.near, splat(p - contact, 0.26 * hard, k, n)); c = mix(c, paper, splat(p - contact, 0.215 * hard, k * 1.04, n));
    let e = tones(mix(h.low, vec3f(0.75), 0.35), h.disc * 0.5); var m = puff(vec4f(0.0), p, vec2f(xa + who * 0.13, ground + 0.010), 0.090 * hard, run - 0.02, n, vec2f(-who * 0.5, 0.85), e); m = puff(m, p, vec2f(xb - who * 0.02, ground + 0.008), 0.075, run - 0.10, n + 4.0, vec2f(who * 0.5, 0.85), e); m = puff(m, p, vec2f(xb + who * 0.10, ground + 0.006), 0.060, run - 0.22, n + 7.0, vec2f(who * 0.5, 0.85), e); c = mix(c, m.rgb, m.a);
  }
  // Pétales dans le vent, posés sur trois.
  let tp = posed(3.0, u.time); for (var i = 0; i < 14 && fa < 1.0; i++) { let j = f32(i); let a = fract(vec2f(0.7549, 0.5698) * (j + 1.0)); let x = (fract(a.x + tp * (0.05 + 0.05 * a.y)) - 0.5) * (ratio() + 0.2); let y = 0.42 - fract(a.y + tp * 0.045) * 0.85 + 0.03 * sin(tp * 2.0 + j); let o = p - vec2f(x, y); if (dot(o, o) > 0.00012) { continue; } let q = rot(tp * 2.0 + j) * o; c = mix(c, h.hot, ink(length(q * vec2f(1.0, 2.4)) - 0.0085, px()) * (1.0 - fa)); }
  return c;
}
// Panaches : des volutes naissent au pied, montent, grossissent et se font manger ; elles tournent en boucle.
fn plume(c0: vec4f, p: vec2f, foot: vec2f, tall: f32, r0: f32, lean: f32, speed: f32, count: i32, seed: f32, light: vec2f, k: Tones) -> vec4f {
  let d = p - foot; if (abs(d.x - lean * tall * 0.5) > r0 * 6.4 + abs(lean) * tall * 0.5) { return c0; } var c = vec4f(0.0); let t = posed(2.0, u.time) * speed + seed * 0.37; let n = f32(count); let turn_ = floor(t * n); let part = fract(t * n);
  for (var i = count - 1; i >= 0 && c.a < 0.995; i--) { let j = f32(i); let age = (j + part) / n; let y = age * tall; if (abs(d.y - y) > r0 * (0.86 + 2.20 * age)) { continue; } let id = turn_ - j; let g = hash2(vec2f(id, seed)); let sway = (g.x - 0.5) * (0.45 + 2.1 * age) * r0 * 3.0 + lean * age * age * tall + 0.03 * sin(u.time * 0.6 + age * 5.0 + seed); let r = r0 * (0.40 + 1.50 * pow(age, 0.72)) * (0.60 + 0.75 * g.y); c = lobe(c, p, foot + vec2f(sway, y), r, id * 0.71 + seed, light, slip(0.72, 1.0, age), k); } return over(c0, c);
}
fn smokes(p0: vec2f) -> vec3f {
  let t = since(); let n = u.eye.x; let h = hues(); let f = u.look.y; let wide = ratio() * 0.5; let first = u.eye.w < 0.5; let p = p0 + jolt(t, 7.0) * 0.022 * f * select(1.0, 0.0, first); let g = hash2(vec2f(n, 5.0)); let fire = exp(-t * 1.3) * select(1.0, 0.0, first); let glow = h.hot * (0.35 + 0.35 * u.level1.x + 1.0 * fire); let spot_ = vec2f((g.x - 0.5) * wide * 1.2, -0.455);
  // De l'avant vers l'arrière : ce qu'une fumée pleine cache n'est pas calculé.
  let front = tones(mix(vec3f(0.55, 0.50, 0.55), h.low, 0.30), glow); let m = plume(vec4f(0.0), p, vec2f(-0.04, -0.53), 0.98, 0.118 * (1.0 + 0.10 * u.bass * f), 0.13, 0.062, 24, 1.0, normalize(vec2f(0.75, -0.55)), front); var c = m.rgb;
  if (m.a < 0.995) {
    var d = h.near * 1.6; let roof = -0.350 + 0.055 * notch_roof(p.x * 3.1 + 7.0); let house = ink(p.y - roof, px());
    if (house < 1.0) {
      let back = tones(mix(vec3f(0.40, 0.34, 0.40), h.low, 0.55) * 0.80, glow * 0.45); let side = select(-1.0, 1.0, p.x > 0.0); var b = vec4f(0.0); if (side < 0.0) { b = plume(b, p, vec2f(-wide * 0.62, -0.56), 1.02, 0.090, 0.16, 0.050, 16, 3.0, normalize(vec2f(0.8, -0.35)), back); } else { b = plume(b, p, vec2f(wide * 0.70, -0.56), 0.92, 0.085, 0.10, 0.056, 15, 8.0, normalize(vec2f(-0.8, -0.35)), back); }
      var far_ = b.rgb; if (b.a < 0.995) { far_ = sky_(p, h, vec2f(wide * 0.42, 0.17), 0.150) * 0.80; far_ = mix(far_, mix(h.far_, h.low, 0.30), ink(p.y + 0.30 - ridge(p.x + 0.01 * u.time, 3.3, 0.24, 3.0), px())); far_ = mix(far_, b.rgb, b.a); } d = mix(far_, d, house);
    }
    // Une ligne de toits et ses fenêtres.
    let win = fract(vec2f(p.x * 42.0, p.y * 46.0)); let w = hash(floor(vec2f(p.x * 42.0, p.y * 46.0)) + 5.0); if (p.y < roof - 0.014 && w > 0.80) { d = mix(d, h.disc * (0.45 + 0.8 * band(fract(w * 9.0))), step(0.3, win.x) * step(win.x, 0.75) * step(0.25, win.y) * step(win.y, 0.8)); } c = mix(d, m.rgb, m.a);
  }
  // Chaque coup fait partir une bouffée, et des braises.
  if (!first) { c = blast(c, p, spot_, 0.34, t, n, mix(vec3f(0.42, 0.38, 0.42), h.low, 0.35), mix(h.hot, vec3f(1.0, 0.95, 0.7), 0.6), h.hot, 12); }
  for (var i = 0; i < 22; i++) { let j = f32(i); let a = fract(vec2f(0.6180, 0.7549) * (j + 1.0)); let age = fract(a.x + u.time * (0.10 + 0.10 * a.y)); if (abs(p.y + 0.50 - age) > 0.009) { continue; } let at = vec2f((a.y - 0.5) * 0.7 + 0.12 * sin(age * 7.0 + j) + 0.10 * age, -0.50 + age * 1.0); c = mix(c, mix(h.hot, vec3f(1.0, 0.9, 0.6), 0.4), ink(length(p - at) - 0.0036 * (1.0 - age) * (0.6 + 1.4 * u.level1.z), px())); } return c;
}
fn notch_roof(x: f32) -> f32 { let i = floor(x); let g = hash2(vec2f(i, 77.0)); let e = fract(x); return g.x + select(0.0, 0.5 * (1.0 - 2.0 * abs(e - 0.5)), g.y > 0.6) + step(0.72, e) * step(e, 0.82) * step(0.5, g.y) * 0.45; }
fn blasts(p0: vec2f) -> vec3f {
  let t = since(); let n = u.eye.x; let h = hues(); let f = u.look.y; let wide = ratio() * 0.5; let first = u.eye.w < 0.5; let hard = 0.70 + 0.30 * max(u.ahead.y, u.ahead.z); let on_ = select(1.0, 0.0, first); let p = p0 + jolt(t, 4.0) * 0.045 * hard * f * on_; let g = hash2(vec2f(n, 5.0)); let at = vec2f((g.x - 0.5) * wide * 1.15, -0.070 + 0.10 * g.y); let lit_ = exp(-t * 2.6) * on_ * hard; let sea_ = -0.165;
  // La mer renvoie le ciel, en lames plates.
  let mirror = p.y < sea_; let z = max(sea_ - p.y, 0.0); var q = p; if (mirror) { q = vec2f(p.x + 0.030 * zigzag(z * 60.0 / (0.25 + z * 3.0), floor(u.time * 6.0)) * (0.3 + 3.0 * z), 2.0 * sea_ - p.y); }
  var c = sky_(q, h, vec2f(-wide * 0.48, 0.23), 0.115) * 0.92; for (var i = 0; i < 4; i++) { let j = f32(i); c = flat_cloud(c, q, vec2f((fract(0.27 * j + u.time * 0.004 * (1.0 + j)) - 0.5) * (ratio() + 0.8), 0.06 + 0.10 * j), 0.20, j + 5.0, mix(h.sky, h.low, 0.45 + 0.1 * j) * (0.80 + 0.7 * lit_)); }
  c = mix(c, mix(h.far_, h.low, 0.25) * (1.0 + 0.9 * lit_), ink(q.y - sea_ - ridge(q.x, 2.3, 0.13, 8.0) + 0.02, px())); let core = mix(h.hot, vec3f(1.0, 0.94, 0.62), 0.65); let smoke_ = mix(vec3f(0.36, 0.31, 0.36), h.low, 0.30); let count = select(22, 12, mirror);
  // La dernière reste en fumée derrière la nouvelle.
  if (u.eye.w > 1.5) { let e = hash2(vec2f(n - 1.0, 5.0)); let old = vec2f((e.x - 0.5) * wide * 1.15, -0.070 + 0.10 * e.y); c = blast(c, q, old, 0.52, t + 1.6, n - 1.0, smoke_ * 0.85, core, h.hot, 12); } if (!first) { c = blast(c, q, at, 0.60 * hard, t, n, smoke_, core, h.hot, count); }
  // De petits éclats sur les temps, au ras de l'eau.
  { let b = u.subject.w; let e = hash2(vec2f(b, 15.0)); let x = (e.x - 0.5) * ratio() * 0.9; let k = u.shape.w / (5.0 / CEL); c = mix(c, core, splat(q - vec2f(x, sea_ + 0.03 + 0.10 * e.y), (0.08 + 0.08 * u.bass) * f, k, b)); }
  if (mirror) { let deep = clamp(z * 2.6, 0.0, 1.0); c = mix(c * 0.62, h.near * 1.8, 0.35 + 0.35 * deep); let y = z * 60.0 / (0.25 + z * 3.0); let crest = step(0.80 - 0.10 * u.level1.x, noise(vec2f(p.x * 9.0 / (0.2 + z * 3.0) + u.time * 0.4, floor(y) * 3.0 + floor(u.time * 4.0) * 0.1))) * step(0.55, fract(y)); c = mix(c, mix(h.disc, core, 0.6), crest * (0.22 + 0.7 * lit_ * exp(-abs(p.x - at.x) * 2.5))); }
  // Premier plan : une jetée, et quelqu'un qui regarde, son manteau dans le souffle.
  let pier = -0.392 + 0.004 * zigzag(p.x * 40.0, 1.0); c = mix(c, h.near, ink(p.y - pier, px())); for (var i = 0; i < 9; i++) { let x = (f32(i) - 4.0) * 0.21 + 0.03; c = mix(c, h.near, ink(box(p - vec2f(x, pier + 0.028), vec2f(0.009, 0.036), 0.003), px())); } let blow = 0.8 + 0.25 * sin(u.time * 1.4) + 1.3 * exp(-max(t - 0.12, 0.0) * 1.6) * on_; let away = select(-1.0, 1.0, at.x > wide * 0.34); var k = guard_(2.0); k.hand = vec2f(0.085, 0.46); k.off = vec2f(-0.03, 0.47); k.front = vec2f(0.09, 0.02); k.back = vec2f(-0.10, 0.02); k.hip.y = 0.495; k.neck = vec2f(0.0 - 0.05 * exp(-t * 2.0) * on_, 0.800); k.head = k.neck + vec2f(0.03, 0.110);
  let edge = mix(h.disc, core, clamp(lit_ * 1.5, 0.0, 1.0)); let o = Look_(h.near * 1.4, edge, mix(vec3f(0.92, 0.18, 0.16), tint(0.0), 0.4) * (0.6 + 0.6 * lit_), vec3f(1.0)); return fighter(c, p, vec2f(wide * 0.34, pier - 0.004), 0.330, away, k, -blow, o, false, vec2f(away * 0.8, 0.35), 0.0, vec3f(0.0));
}
fn dash(p0: vec2f) -> vec3f {
  let t = since(); let n = u.eye.x; let h = hues(); let f = u.look.y; let wide = ratio() * 0.5; let first = u.eye.w < 0.5; let on_ = select(1.0, 0.0, first); let hard = 0.70 + 0.30 * max(u.ahead.y, u.ahead.z); let rush = exp(-t * 2.2) * on_ * f; let p = p0 + jolt(t, 7.0) * 0.030 * hard * f * on_; let way = u.time * 0.55 + 0.35 * u.subject.w * 0.5 + 0.35 * (1.0 - exp(-t * 2.5)) * on_ + 0.35 * u.eye.w;
  var c = sky_(p, h, vec2f(wide * 0.30, 0.10), 0.235); for (var i = 0; i < 4; i++) { let j = f32(i); c = flat_cloud(c, p, vec2f((fract(0.27 * j - way * 0.012 * (1.0 + 0.5 * j)) - 0.5) * (ratio() + 0.8), 0.12 + 0.09 * j), 0.17, j + 2.0, mix(h.low, h.disc, 0.25) * 0.9); }
  // Trois rangées de toits qui défilent, chacune à son allure.
  for (var i = 0; i < 3; i++) { let j = f32(i); let x = p.x + way * (0.10 + 0.17 * j); let k = 2.6 - 0.35 * j; let y = -0.16 - 0.085 * j + 0.13 * notch_roof(x * k + j * 31.0); let col = mix(mix(h.far_, h.low, 0.45 - 0.2 * j), h.near, 0.30 * j); c = mix(c, col, ink(p.y - y, px())); let e = vec2f(x * (30.0 - 5.0 * j), p.y * (34.0 - 6.0 * j)); let w = hash(floor(e) + j * 40.0); if (p.y < y - 0.015 && w > 0.84) { let z = fract(e); c = mix(c, h.disc * (0.40 + 0.75 * band(fract(w * 7.0)) * f), step(0.3, z.x) * step(z.x, 0.72) * step(0.25, z.y) * step(z.y, 0.78)); } }
  // Le faîte où l'on court, ses tuiles, et les vides sautés sur les coups.
  let floor_ = -0.310; let gx = p.x + way * 0.95; let edge = floor_ + 0.010 * step(0.5, fract(gx * 6.0)); c = mix(c, h.near, ink(p.y - edge, px())); c = mix(c, mix(h.near, h.low, 0.35), ink(abs(p.y - edge + 0.004) - 0.0026, px())); let tile_ = vec2f(gx * 12.0, (p.y - edge) * 26.0); let row = floor(tile_.y); let e2 = fract(vec2f(tile_.x + 0.5 * (row % 2.0), tile_.y)) - vec2f(0.5, 0.9); if (p.y < edge - 0.012) { c = mix(c, h.near * 1.9, smoothstep(0.05, 0.0, abs(length(e2 * vec2f(1.0, 0.8)) - 0.52)) * 0.5); }
  let jump = select(0.0, 1.0, on_ > 0.5) * max(0.0, 4.0 * clamp(t / 0.70, 0.0, 1.0) * (1.0 - clamp(t / 0.70, 0.0, 1.0))); let duck = slip(5.0 / CEL, 0.0, until()); let at = vec2f(-0.16 + 0.10 * rush, floor_ + 0.012 + 0.165 * jump * hard); let s = 0.440; let tempo = clamp(u.go.z / 120.0, 0.7, 1.5); let step_ = floor((u.time * 1.55 * tempo) * 8.0) / 8.0; var k = runner(step_);
  var leap = runner(0.08); leap.front = vec2f(0.36, 0.20); leap.back = vec2f(-0.40, 0.16); k = blend(k, leap, smoothstep(0.05, 0.35, jump)); k.hip.y -= 0.07 * duck; k.neck += vec2f(0.05, -0.08) * duck; k.head += vec2f(0.06, -0.10) * duck;
  let o = Look_(h.near * 1.5, mix(h.disc, vec3f(1.0), 0.25), mix(vec3f(0.92, 0.18, 0.16), tint(0.0), 0.4), vec3f(1.0)); let hot = mix(h.hot, o.cloth, 0.4);
  // Traits de vitesse, puis dix copies qui s'éteignent.
  let z = streaks(vec2f((at.x - p.x) * 0.75 + 0.05, p.y * 1.2 + 0.5 - at.y), 24.0, floor(u.time * 12.0), 0.25); c = mix(c, mix(hot, vec3f(1.0), 0.55), z * (0.10 + 0.85 * rush) * smoothstep(0.30, 0.18, abs(p.y - at.y - 0.21)));
  for (var i = 9; i > 0; i--) { let j = f32(i); let a = (0.14 * u.bass * f + 0.95 * rush) * pow(0.80, j); if (a < 0.03) { continue; } let old = max(jump - 0.0, 0.0); let back_ = vec2f(-0.060 * j * (0.5 + 0.9 * rush), -0.012 * j * old * select(-1.0, 1.0, t < 0.35)); let q = p - back_; if (abs(q.x - at.x) > s * 1.2) { continue; } let c2 = fighter(c, p, at + back_, s, 1.0, k, -1.5, o, false, vec2f(0.6, 0.6), 1.0, mix(hot, tint(1.0), j / 9.0)); c = mix(c, c2, a); }
  // Une image étirée au départ du bond.
  if (on_ > 0.5 && t < 2.0 / CEL) { let q = vec2f((p.x - at.x) * select(1.0, 0.36, p.x < at.x) + at.x, p.y); c = fighter(c, q, at, s, 1.0, k, -1.8, o, false, vec2f(0.6, 0.6), 1.0, mix(hot, vec3f(1.0), 0.35)); } else { c = fighter(c, p, at, s, 1.0, k, -1.25 - 0.4 * rush, o, false, vec2f(0.75, 0.55), 0.0, vec3f(0.0)); }
  let dust = tones(mix(h.low, vec3f(0.8), 0.4), h.disc * 0.4); if (on_ > 0.5) { var m = puff(vec4f(0.0), p, vec2f(at.x - 0.10 - 0.55 * t, floor_ + 0.015), 0.085, t, n, vec2f(0.6, 0.8), dust); m = puff(m, p, vec2f(at.x - 0.02 - 0.55 * (t - 0.70), floor_ + 0.012), 0.070, t - 0.70, n + 3.0, vec2f(0.6, 0.8), dust); c = mix(c, m.rgb, m.a); c = mix(c, mix(hot, vec3f(1.0), 0.6), splat(p - vec2f(at.x - 0.05, floor_ + 0.01), 0.17, t / (5.0 / CEL), n) * step(floor_ - 0.01, p.y)); }
  // Un oiseau de papier par mesure, et le premier plan qui passe d'un trait.
  let pole = abs(fract((p.x + way * 1.9) * 0.36) - 0.5) / 0.36; c = mix(c, h.near * 0.7, ink(pole - 0.012, 0.012 + 0.03 * rush)); let wire = 0.33 + 0.10 * pow(fract((p.x + way * 1.9) * 0.36) * 2.0 - 1.0, 2.0) - 0.10; return mix(c, h.near * 0.7, ink(abs(p.y - wire) - 0.0018, px() * 1.5));
}
@fragment fn fs(in: Out) -> @location(0) vec4f {
  var p = centre(in.uv); p.y = -p.y; var c = vec3f(0.0); switch variant() { case 1: { c = smokes(p); } case 2: { c = blasts(p); } case 3: { c = dash(p); } default: { c = duel(p); } }
  // Un grain de papier, tenu sur trois.
  c *= 0.975 + 0.05 * noise(in.uv * u.size * 0.30 + floor(u.time * 8.0) * 17.0); return dither(max(c, vec3f(0.0)) * vignette(in.uv, 0.28), in.uv);
}
