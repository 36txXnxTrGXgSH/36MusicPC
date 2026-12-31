// « Marée » : la plage vue du ciel, et l'image en est le sable lui-même, grain par grain. Le vent le couche en
// rides et en emporte, des promeneurs y creusent leurs pas ; la mer ne monte que pour changer d'image.
const RISE = 5.0;
struct Soil { off: vec2f, slope: vec2f, dark: f32 };
// Le sable d'une image : chaque grain garde sa couleur, prise un peu à côté.
fn grain(q: vec2f, new_: bool) -> vec3f {
  var g = rot(0.41) * q * 430.0; let row = floor(g.y); g.x += 7.0 * hash(vec2f(row, 9.0)); let id = floor(g); let h = hash2(id); let at = q + rot(-0.41) * ((id + 0.5 - g) + (h - 0.5) * 2.2) / 430.0; let uv = vec2f(at.x / ratio(), -at.y) + 0.5; var c: vec3f;
  if (new_) { let a = place(uv, u.photo.x, 1.03, vec2f(0.0)); c = textureSampleLevel(now, smp, a.q, lod(vec2f(textureDimensions(now)), a.k) + 0.5).rgb; if (u.photo.x < ratio() * 0.62) { c = mix(c, blurry(uv, 5.0) * 0.6, smoothstep(-0.02, 0.02, frame(a) + 0.02 * (noise(q * 30.0) - 0.5))); } }
  else { let a = place(uv, u.photo.y, 1.03, vec2f(0.0)); c = textureSampleLevel(before, smp, a.q, lod(vec2f(textureDimensions(before)), a.k) + 0.5).rgb; if (u.photo.y < ratio() * 0.62) { c = mix(c, blurry(uv, 5.0) * 0.6, smoothstep(-0.02, 0.02, (abs(a.q.x - 0.5) - 0.5) * u.photo.y)); } }
  // Un grain sur quarante est clair, un autre sombre ; un soupçon de sable blond lie le tout.
  let round_ = 1.0 - 0.34 * smoothstep(0.26, 0.60, length(fract(g) - 0.5 - (h.yx - 0.5) * 0.35)); c = mix(c, vec3f(0.84, 0.70, 0.50) * (0.25 + 0.85 * luma(c)), 0.12) + vec3f(0.062, 0.050, 0.036); return c * (0.86 + 0.26 * h.x) * round_ * select(select(1.0, 0.55, h.y < 0.025), 1.45, h.y > 0.975);
}
// Promeneurs. Chacun suit toujours le même chemin et revient ; le vent comble ses pas entre-temps.
struct Walk { from_: vec2f, way: vec2f, long_: f32, lap: f32, late: f32, size: f32 };
fn walk_(i: i32, wide: f32) -> Walk {
  switch i { case 0: { return Walk(vec2f(-wide - 0.35, -0.330), normalize(vec2f(1.0, 0.16)), 2.0 * wide + 0.9, 31.0, 0.10, 0.092); } case 1: { return Walk(vec2f(wide + 0.40, 0.215), normalize(vec2f(-1.0, -0.10)), 2.0 * wide + 1.0, 43.0, 0.55, 0.086); } default: { return Walk(vec2f(wide * 0.45, -0.75), normalize(vec2f(-0.42, 1.0)), 2.2, 27.0, 0.35, 0.062); } }
}
fn sway_(x: f32, i: i32) -> f32 { return 0.028 * sin(x * 4.3 + f32(i) * 2.0) + 0.012 * sin(x * 11.0 + f32(i)); }
fn trod(s0: Soil, p: vec2f, i: i32, wide: f32, washed: f32) -> Soil {
  let w = walk_(i, wide); let d = p - w.from_; let x = dot(d, w.way); if (x < 0.0 || x > w.long_) { return s0; } let y = dot(d, vec2f(-w.way.y, w.way.x)) - sway_(x, i); if (abs(y) > 0.05) { return s0; }
  var s = s0; let turn_ = fract(u.time / w.lap + w.late); let step_ = w.size * 0.82; let k0 = round(x / step_); let foot = w.size * 0.21;
  for (var j = -1; j < 2; j++) {
    let k = k0 + f32(j); let side = select(-1.0, 1.0, i32(k + 200.0) % 2 == 0); var age = (turn_ - k * step_ / w.long_) * w.lap; if (age < 0.12) { age += w.lap; } if (age > washed) { continue; }
    // Une semelle : deux ovales, creusés, avec leur bourrelet ; le temps et le vent l'émoussent.
    let m = vec2f(x - k * step_, y - side * w.size * 0.17); let a = m * vec2f(0.62, 1.0) - vec2f(foot * 0.20, 0.0); let b = (m + vec2f(foot * 1.15, 0.0)) * vec2f(0.85, 1.0); let la = length(a) - foot * 0.60; let lb = length(b) - foot * 0.50; let l = min(la, lb); let deep = smoothstep(w.lap * 0.85, 1.0, age); if (l > foot * 1.2 || deep <= 0.0) { continue; }
    let out_ = normalize(select(b, a, la < lb) + 1e-5); let world = out_.x * w.way + out_.y * vec2f(-w.way.y, w.way.x); let wall = exp(-pow(l / (foot * 0.26), 2.0)); let ridge_ = exp(-pow((l - foot * 0.45) / (foot * 0.30), 2.0)); s.slope += world * (wall * 1.5 - ridge_ * 0.55) * deep; s.off -= world * (ridge_ + wall) * foot * 0.75 * deep; s.dark = max(s.dark, smoothstep(foot * 0.1, -foot * 0.35, l) * 0.34 * deep);
  }
  return s;
}
// Quelqu'un vu du ciel : tête, épaules, bras et jambes qui balancent, et son ombre longue.
fn stroller(c0: vec3f, p: vec2f, i: i32, wide: f32, l: Lit) -> vec3f {
  let w = walk_(i, wide); let x = fract(u.time / w.lap + w.late) * w.long_; let at = w.from_ + w.way * x + vec2f(-w.way.y, w.way.x) * sway_(x, i); if (length(p - at) > w.size * 4.5) { return c0; } var c = c0; let go_ = sin(x / (w.size * 0.82) * 3.14159); let s = w.size; let top = select(select(vec3f(0.93, 0.35, 0.22), vec3f(0.20, 0.50, 0.78), i == 1), vec3f(0.96, 0.78, 0.25), i == 2); let hair = select(select(vec3f(0.12, 0.08, 0.06), vec3f(0.62, 0.36, 0.16), i == 1), vec3f(0.30, 0.16, 0.08), i == 2);
  for (var k = 0; k < 2; k++) {
    let cast_ = k == 0; let o = p - at - select(vec2f(0.0), l.cast_ * s * 1.1, cast_); var q = vec2f(dot(o, w.way), dot(o, vec2f(-w.way.y, w.way.x))) / s; let f = l.f / s;
    if (cast_) { let e = normalize(l.cast_); let z = p - at; let along = clamp(dot(z, e) / (s * 1.9), 0.0, 1.0); let off = abs(dot(z, vec2f(-e.y, e.x))) / s; let body = off - mix(0.13 + 0.05 * abs(go_), 0.17, smoothstep(0.1, 0.6, along)) * select(1.0, 0.62, along > 0.84); let len_ = dot(z, e) / s; c = shaded(c, ink(max(body, max(-len_ + 0.02, len_ - 1.95)), 0.05) * 0.95, l); continue; }
    let light = full(l); c = mix(c, vec3f(0.80, 0.58, 0.44) * light, ink(min(limb_(q, vec2f(0.0, 0.11), vec2f(0.24 * go_, 0.12), 0.060), limb_(q, vec2f(0.0, -0.11), vec2f(-0.24 * go_, -0.12), 0.060)), f)); c = mix(c, vec3f(0.80, 0.58, 0.44) * light, ink(min(limb_(q, vec2f(0.0, 0.24), vec2f(-0.22 * go_, 0.30), 0.050), limb_(q, vec2f(0.0, -0.24), vec2f(0.22 * go_, -0.30), 0.050)), f)); c = mix(c, top * light * (0.85 + 0.30 * smoothstep(0.1, -0.1, dot(q, normalize(l.cast_)))), ink(length(q * vec2f(1.0, 0.46)) - 0.125, f)); if (i == 1) { let r = length(q); let a = atan2(q.y, q.x); c = mix(c, vec3f(0.95, 0.84, 0.60) * light * (0.88 + 0.12 * step(0.5, fract(r * 14.0))) * (0.92 + 0.08 * cos(a * 16.0)), ink(r - 0.30, f)); c = mix(c, vec3f(0.85, 0.25, 0.20) * light, ink(abs(r - 0.135) - 0.022, f)); } else { c = mix(c, hair * light * (0.8 + 0.5 * smoothstep(0.1, -0.1, dot(q, normalize(l.cast_)))), ink(length(q - vec2f(0.02, 0.0)) - 0.112, f)); }
  } return c;
}
fn limb_(p: vec2f, a: vec2f, b: vec2f, r: f32) -> f32 { let e = b - a; let h = clamp(dot(p - a, e) / max(dot(e, e), 1e-6), 0.0, 1.0); return length(p - a - e * h) - r; }
fn effect(v: View) -> vec3f {
  let p = vec2f(v.uv0.x - 0.5, 0.5 - v.uv0.y) * vec2f(ratio(), 1.0); let f = px(); let l = Lit(vec3f(0.78, 0.73, 0.65), vec3f(0.46, 0.50, 0.56), vec2f(0.62, -0.42), 0.0, 0.0, f); let wide = ratio() * 0.5; let own = u.look.w < 1.0 && u.drift.w > 5.5; let t = select(RISE, u.look.w * RISE, own); let force = v.force;
  // La mer : loin, sauf quand elle vient chercher l'image. Elle monte, s'attarde, puis se retire lentement.
  let first = !own && u.look.z < 3.0 && u.eye.w < 0.5; var flood = 1.16 * slip(0.0, 2.0, t) * (1.0 - slip(2.25, RISE, t)) * select(0.0, 1.0, own); if (first) { flood = max(flood, 1.16 * (1.0 - slip(0.0, 3.0, u.look.z))); } let s = p.y - 0.560 + 0.034 * sin(p.x * 2.3 + 0.7) + 0.012 * sin(p.x * 7.0 + 2.0) + flood; let new_ = t > 2.05; let since_wave = select(u.look.z, max(u.look.z - 2.0, 0.0), own); let wet = select(0.0, 1.0 - slip(0.4, 11.0, since_wave), new_);
  // Vent : il souffle de gauche, plus fort quand le morceau s'emporte ; ses rides avancent lentement.
  let gust = (0.22 + 0.75 * u.energy + 0.45 * u.bass) * force * (1.0 - 0.85 * wet); let big = noise(p * 2.6 + 3.0); let big2 = noise(p * 5.3 + 13.0); let wind = vec2f(1.0, 0.22 * (big - 0.5)); var soil = Soil(vec2f(0.0), vec2f(0.0), 0.0);
  let phase = (p.x + 0.34 * p.y + 0.055 * big2 + 0.10 * big + 0.012 * noise(p * 15.0 + 31.0)) * 52.0 - u.time * 0.22; let crest = fract(phase); let bend_ = select((crest - 0.72) / 0.28 * -1.0 + 0.0, crest / 0.72 - 0.4, crest < 0.72); let rough = (0.12 + 0.88 * smoothstep(0.30, 0.66, big2 * 0.5 + big * 0.5)) * (1.0 - 0.80 * wet); soil.slope += vec2f(select(0.85, -0.34, crest < 0.72) * smoothstep(0.0, 0.10, abs(bend_)), 0.0) * 0.62 * rough;
  let e = 0.05; soil.slope += vec2f(noise((p + vec2f(e, 0.0)) * 2.6 + 3.0) - big, noise((p + vec2f(0.0, e)) * 2.6 + 3.0) - big) * 1.5;
  let washed = select(1e3, max(u.look.z - 2.4, 0.0), new_ && u.look.z < 60.0); for (var i = 0; i < 3; i++) { soil = trod(soil, p, i, wide, washed); }
  // Coulées : le sable file au ras du sol et emporte la couleur d'où il vient.
  let flow = noise(vec2f(p.x * 2.4 - u.time * 1.15, p.y * 21.0 + 2.0 * big)) * 0.62 + noise(vec2f(p.x * 6.0 - u.time * 2.3, p.y * 55.0)) * 0.38; let front = smoothstep(0.30, 0.75, noise(vec2f(p.x * 1.1 - u.time * 0.42, p.y * 2.2 + 5.0))); let stream = smoothstep(0.52, 0.82, flow) * front * clamp(gust, 0.0, 1.3); let slip_ = wind * 0.0045 * front * gust * (flow - 0.3) * 2.0;
  var g = grain(p + soil.off - slip_, new_); if (stream > 0.01) { g = mix(g, grain(p - wind * (0.030 + 0.045 * flow) + vec2f(0.0, 0.002), new_) * 1.10 + 0.012, stream * 0.62); }
  // Lumière rasante : versants éclairés, creux sombres, grains de quartz qui scintillent.
  let shade = 1.0 + clamp(dot(soil.slope, normalize(l.cast_)) * -0.42, -0.50, 0.55); g *= shade * (1.0 - soil.dark); let q = hash2(floor(p * 400.0) + 77.0); g += vec3f(1.0, 0.96, 0.88) * step(0.9965, q.x) * pow(0.5 + 0.5 * sin(u.time * (1.0 + 2.0 * q.y) + q.y * 40.0), 6.0) * (0.25 + 0.9 * u.level1.z) * 0.55;
  // Sable mouillé : plus sombre, plus dense, un peu de ciel dedans ; il sèche par plaques.
  let patch_ = smoothstep(0.0, 0.35, wet * 1.35 - noise(p * 4.0 + 9.0) * 0.35 - 0.15 * (0.5 - p.y)); let sheen = air(0.5, 0.3) * 0.5 + 0.04; g = mix(g, g * mix(vec3f(luma(g)), vec3f(1.0), 0.0) * 0.0 + g * vec3f(0.60, 0.62, 0.66), patch_); g += sheen * patch_ * 0.10 * smoothstep(0.35, 0.8, noise(p * vec2f(7.0, 3.0) + 2.0));
  let w = sea(g, p, s, p.x + floor(u.photo.w) * 0.37, l); var c = w.c; let dry = w.deep < 0.0;
  if (dry) {
    // Quelques coquillages, un crabe, les promeneurs, puis l'ombre des palmes.
    c = crab(c, p, vec2f(-wide + 0.25, -0.440), vec2f(wide - 0.40, -0.425), 0.026, 1.0, l); for (var i = 0; i < 3; i++) { c = stroller(c, p, i, wide, l); }
    if (own) { let foam = lace(p * 15.0 + vec2f(0.0, t)); c = mix(c, vec3f(0.94, 0.97, 0.98), smoothstep(0.66, 0.86, foam) * smoothstep(0.30, 0.0, -w.deep) * step(2.2, t) * 0.75); }
  }
  let p1 = vec2f(-wide - 0.01, -0.52); let p2 = vec2f(wide + 0.02, -0.50); if (p.y < 0.10 && abs(p.x) > wide - 0.62) { c = palm(c, p, p1, 0.225, 1.0, l, true); c = palm(c, p, p2, 0.205, 2.0, l, true); c = palm(c, p, p1, 0.225, 1.0, l, false); c = palm(c, p, p2, 0.205, 2.0, l, false); }
  let k = u.time * 0.038; let way = 0.35 + 3.14159 * step(0.5, fract(k * 0.5)); return gull(c, p, vec2f(cos(way), sin(way)) * (fract(k) * 2.6 - 1.3) * (wide + 0.2) + vec2f(0.0, 0.18), way, 0.070, 1.0, l);
}
