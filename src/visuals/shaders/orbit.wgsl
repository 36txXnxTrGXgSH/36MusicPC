// « Hublot 3D » : la Terre vue d'une station, par un hublot, une coupole ou une grande baie. Le jour et la
// nuit se succèdent ; à bord, tout flotte et les voyants suivent la musique.
fn seg(p: vec2f, a: vec2f, b: vec2f) -> f32 { let e = b - a; return length(p - a - e * clamp(dot(p - a, e) / dot(e, e), 0.0, 1.0)); }
fn ink(d: f32, w: f32) -> f32 { return smoothstep(w, -w, d); }
fn orbit_() -> f32 { return u.time * 0.050 + 0.6; }
fn drift_() -> f32 { return u.time * 0.0125 + u.go.x * 0.0010; }
fn sun_() -> vec3f { let a = orbit_(); return normalize(vec3f(0.42, sin(a), cos(a))); }
// Le soleil entre-t-il par la fenêtre ? De 0 à 1.
fn sunny() -> f32 { let a = orbit_(); return smoothstep(-0.10, 0.35, sin(a)) ; }
// Lumière à bord : clair de Terre bleuté le jour, veilleuses la nuit.
fn cabin() -> vec3f { return mix(vec3f(0.055, 0.060, 0.085) + mix(u.accent.rgb, u.second.rgb, 0.5) * (0.05 + 0.06 * u.beat), vec3f(0.44, 0.52, 0.64), sunny()); }
fn bolt_(p: vec2f, r: f32, a: f32, light: vec3f) -> vec4f { let l = length(p); if (l > r * 1.5) { return vec4f(0.0); } let e = rot(a) * p; let hex_ = max(abs(e.x) * 0.866 + abs(e.y) * 0.5, abs(e.y)) - r * 0.52; var c = vec3f(0.62, 0.64, 0.68) * (0.75 + 0.45 * dot(p / r, vec2f(-0.4, 0.8))); c = mix(c, vec3f(0.22, 0.23, 0.26) * (1.0 - 0.6 * dot(p / r, vec2f(-0.4, 0.8))), covered(hex_)); return vec4f(mix(vec3f(0.0), c * light * 1.6, covered(l - r)), max(covered(l - r), 0.5 * smoothstep(r * 1.45, r * 0.9, l))); }
// Paroi de la station : panneaux, sangles, étiquettes, une console et ses courbes.
fn wall(p: vec2f, light: vec3f) -> vec3f {
  let g = vec2f(p.x * 2.35 + 0.5, p.y * 2.9 + 0.5); let id = floor(g); let f = fract(g) - 0.5; let h = hash2(id + 33.5); let e = box(f, vec2f(0.485, 0.482), 0.05); var c = mix(vec3f(0.62, 0.63, 0.64), vec3f(0.50, 0.53, 0.58), h.x) * (0.90 + 0.10 * noise(p * vec2f(160.0, 160.0))) * (1.0 - 0.10 * noise(p * 9.0)); c *= 1.0 - 0.55 * smoothstep(-0.020, 0.0, e) + 0.16 * smoothstep(-0.05, -0.025, e) * step(0.0, f.y); let stitch = abs(e + 0.035) - 0.003; c *= 1.0 - 0.20 * smoothstep(0.006, 0.0, stitch) * step(0.4, fract((f.x + f.y) * 40.0));
  // Rampe de voyants : un par bande.
  if (h.y > 0.70) { let q = f * vec2f(1.0, 1.0); let x = floor((q.x + 0.30) * 20.0); if (x >= 0.0 && x < 12.0) { let o = vec2f(fract((q.x + 0.30) * 20.0) - 0.5, (q.y + 0.30) * 16.0); let on_ = band((x + 0.5) / 13.0 + 0.05 * h.x); let d = length(o) - 0.26; c = mix(c, vec3f(0.07), ink(d - 0.10, 0.06)); c = mix(c, mix(u.accent.rgb, u.second.rgb, x / 12.0) * (0.15 + 1.5 * on_ * on_) / max(light, vec3f(0.08)), ink(d, 0.06)); } }
  else if (h.y < 0.22) { let q = f - vec2f(-0.05, 0.30); let lab = box(q, vec2f(0.24, 0.055), 0.01); c = mix(c, vec3f(0.80, 0.30, 0.16), ink(lab, 0.006)); c = mix(c, vec3f(0.95), ink(centred(vec4u(0xf244052u, 0x21780u, 0x0u, 0x0u), 8, vec2f(q.x, -q.y), 0.050) - 0.0048, 0.004)); let strap = box(f - vec2f(0.0, -0.10), vec2f(0.05, 0.36), 0.01); c = mix(c, vec3f(0.18, 0.24, 0.40) * (0.8 + 0.3 * step(0.5, fract(f.y * 50.0))), ink(strap, 0.008)); }
  else if (h.x > 0.55) { let v = box(f - vec2f(0.0, -0.06), vec2f(0.30, 0.20), 0.03); let slot = step(0.45, fract(f.y * 24.0)); c = mix(c, vec3f(0.12, 0.13, 0.15) + 0.30 * slot * c, ink(v, 0.01)); }
  return c * light;
}
// Une goutte d'eau en apesanteur : elle renvoie le dehors, à l'envers.
fn drop_(p: vec2f, at: vec2f, r: f32) -> vec4f { let e = p - at; let wob = 1.0 + 0.07 * sin(atan2(e.y, e.x) * 2.0 + u.time * 2.2) * (0.5 + u.bass) + 0.03 * sin(atan2(e.y, e.x) * 3.0 - u.time * 3.0); let l = length(e) / (r * wob); return vec4f(e / r, l, covered((l - 1.0) * r)); }
fn view_round(p: vec2f) -> vec3f { let q = rot(0.16 + 0.05 * sin(u.time * 0.07)) * (p + vec2f(0.006 * sin(u.time * 0.4), 0.008 * sin(u.time * 0.31))); return normalize(vec3f(q, 1.02)); }
fn porthole(p: vec2f) -> vec3f {
  let light = cabin(); let mid = vec2f(-0.04, 0.0); let e = p - mid; let l = length(e); let r = 0.405; let at = vec3f(0.0, -0.880, 0.690); let sun = sun_(); var c: vec3f; let an = atan2(e.y, e.x);
  if (l < r + 0.002) {
    c = outside(view_round(e), at, 1.0, sun, drift_(), 7); // Aile solaire, dans un coin de la vue.
    let w = rot(-0.52) * (e - vec2f(0.33, 0.24)); let wing = box(w, vec2f(0.055, 0.24), 0.002); if (wing < 0.002) { let g = abs(fract(w * vec2f(36.0, 26.0)) - 0.5); let cell = mix(vec3f(0.030, 0.045, 0.12), vec3f(0.34, 0.20, 0.06), 0.5 + 0.5 * sin(w.y * 13.0 + orbit_() * 3.0)); let s = cell * (0.25 + 1.4 * sunny()) + vec3f(0.50) * smoothstep(0.42, 0.48, max(g.x, g.y)) * (0.05 + 0.45 * sunny()); c = mix(c, s, covered(wing) * step(0.006, abs(w.x))); }
    // Double vitrage : reflet de la cabine, griffures au soleil.
    let glare = exp(-pow((rot(0.7) * e).x * 7.0 + 1.35, 2.0)) * 0.055; c += light * glare + vec3f(0.6, 0.8, 1.0) * 0.05 * smoothstep(0.34, 0.405, l); let s = sun.xy / max(sun.z, 0.2) * 1.02; if (sun.z > 0.0) { let d = length(e - s); c += vec3f(1.0, 0.85, 0.65) * (0.10 * exp(-d * 3.0) + 0.30 * smoothstep(0.02, 0.0, abs(d - 0.21)) * 0.12) * sunny(); }
    c *= 1.0 - 0.75 * smoothstep(r - 0.030, r, l + 0.012 * e.y / r);
  } else {
    // Cadre : joint, couronne vissée, rebord ; plus loin, la paroi.
    let shine = 0.5 + 0.5 * cos(an - 1.9); let earth_glow = vec3f(0.30, 0.45, 0.70) * sunny() * 0.5 * smoothstep(0.2, -1.0, e.y / l); if (l < r + 0.020) { let k = (l - r) / 0.020; c = vec3f(0.045) * (0.5 + light * 2.0) * (0.6 + 0.8 * sin(k * 3.14)); } else if (l < r + 0.086) { let k = (l - r - 0.020) / 0.066; let brushed = 0.93 + 0.10 * noise(vec2f(an * 60.0, l * 900.0)); c = vec3f(0.60, 0.62, 0.66) * brushed * light * (0.62 + 0.55 * shine) * (0.72 + 0.5 * sin(k * 3.14)) + earth_glow * 0.3; for (var i = 0; i < 1; i++) { let n = 16.0; let a = floor(an / TAU * n + 0.5) / n * TAU; let b = bolt_(e - vec2f(cos(a), sin(a)) * (r + 0.053), 0.0135, a * 3.0, light); c = mix(c, b.rgb, b.a); }
      // Liseré lumineux : il pulse avec la grosse caisse.
      c += mix(u.accent.rgb, u.second.rgb, loopband(an / TAU)) * smoothstep(0.0045, 0.0, abs(l - r - 0.0265)) * (0.25 + 1.1 * loopband(an / TAU)) ; } else { c = wall(p, light); let d = l - r - 0.086; c *= 1.0 - 0.50 * exp(-d * 34.0); let beam = smoothstep(0.16, 0.0, length((p - vec2f(-0.62 - 0.10 * sin(orbit_()), -0.18 + 0.30 * cos(orbit_()))) * vec2f(1.0, 0.7)) - 0.15); c += vec3f(1.0, 0.86, 0.66) * beam * 0.22 * sunny(); c += mix(u.accent.rgb, u.second.rgb, loopband(an / TAU)) * exp(-d * 16.0) * 0.10 * u.beat; }
  }
  // Main courante, console, objets qui flottent.
  let bar_ = seg(p, vec2f(-ratio() * 0.5 + 0.10, -0.33), vec2f(-ratio() * 0.5 + 0.10, 0.33)); if (ratio() > 1.4) { c *= 1.0 - 0.35 * smoothstep(0.045, 0.0, length(p - vec2f(-ratio() * 0.5 + 0.118, clamp(p.y, -0.34, 0.32))) - 0.010); c = mix(c, vec3f(0.20, 0.34, 0.62) * light * (1.5 - 60.0 * abs(p.x + ratio() * 0.5 - 0.096)), covered(bar_ - 0.013)); }
  let sc = p - vec2f(ratio() * 0.5 - 0.215, 0.06 + 0.004 * sin(u.time * 0.6)); let half_ = vec2f(0.165, 0.125); let sd = box(sc, half_ + 0.012, 0.016); if (sd < 0.03 && ratio() > 1.5) { c *= 1.0 - 0.4 * smoothstep(0.03, 0.0, sd); c = mix(c, vec3f(0.10, 0.11, 0.13) * (0.5 + light), covered(sd)); let ds = box(sc, half_, 0.008); var s = vec3f(0.010, 0.030, 0.045); let y = sc.y - 0.028 - wave(sc.x / half_.x * 0.5 + 0.5) * 0.050; s += u.accent.rgb * (ink(abs(y) - 0.0014, 0.0014) + 0.25 * exp(-abs(y) * 90.0)); let bx = floor((sc.x / half_.x * 0.5 + 0.5) * 22.0); let bv = band(bx / 22.0) * 0.060; s += u.second.rgb * 0.8 * step(sc.y, -half_.y + 0.012 + bv) * step(-half_.y + 0.012, sc.y) * step(0.22, fract((sc.x / half_.x * 0.5 + 0.5) * 22.0)); s = mix(s, vec3f(0.85, 0.95, 1.0), ink(fitted(0, vec2f(sc.x, 0.098 - sc.y), vec2f(0.145, 0.015)) - 0.0018, 0.0012)); let map = abs(sc.y + 0.024) - 0.0006; s += vec3f(0.2, 0.5, 0.6) * ink(map, 0.0008); c = mix(c, s * 1.2, covered(ds)); c += u.accent.rgb * 0.05 * exp(-max(sd, 0.0) * 14.0); }
  let t = u.time; let a1 = vec2f(-0.52 + 0.09 * sin(t * 0.13), -0.26 + 0.06 * sin(t * 0.17 + 1.0)); let d1 = drop_(p, a1, 0.034); if (d1.z < 1.02) { let n = d1.xy; let z = 1.0 - d1.z * d1.z * 0.8; let q = -n * 0.33; var s = outside(view_round(q * 1.2), at, 1.0, sun, drift_(), 3) * 0.9 + light * 0.14 * (1.0 - z); s += vec3f(1.0) * smoothstep(0.24, 0.10, length(n - vec2f(-0.35, 0.42))) * (0.3 + 0.6 * sunny()); c = mix(c, mix(s, light * 0.7, smoothstep(0.72, 1.0, d1.z) * 0.6), d1.w); }
  let pen = rot(t * 0.23) * (p - vec2f(0.50 + 0.03 * sin(t * 0.21), -0.34 + 0.03 * sin(t * 0.27))); let pd = seg(pen, vec2f(-0.045, 0.0), vec2f(0.045, 0.0)) - 0.0062; c *= 1.0 - 0.25 * smoothstep(0.02, 0.0, pd); c = mix(c, select(select(vec3f(0.75, 0.78, 0.82), vec3f(0.80, 0.20, 0.12), pen.x < 0.018), vec3f(0.12), pen.x < -0.038) * (light * 1.2 + 0.03) * (1.1 + 60.0 * pen.y), covered(pd)); return c;
}
// Sept fenêtres : une ronde au milieu, six autour, tournées vers la Terre.
fn cupola(p: vec2f) -> vec3f {
  let light = cabin() * 0.55; let e = p; let l = length(e); let an = atan2(e.y, e.x) + 0.5236; let k = floor(an / 1.0472 + 0.5); let a = an - k * 1.0472; let q = l * vec2f(cos(a), sin(a)); let sun = sun_(); let at = vec3f(0.10, -0.42, 1.13);
  let inner = l - 0.176; let hexd = max(0.236 - q.x, q.x - 0.452); let side = (abs(q.y) - q.x * 0.5774 + 0.024) * 0.866; let outer = max(hexd, side); let pane = min(inner, length(max(vec2f(hexd, side) + 0.022, vec2f(0.0))) + min(max(hexd, side) + 0.022, 0.0) - 0.022);
  let wide = 1.55 + 0.35 * smoothstep(0.17, 0.24, l); var c: vec3f;
  if (pane < 0.002) { let rd = normalize(vec3f(rot(0.3 + 0.04 * sin(u.time * 0.05)) * e * wide, 1.0)); c = outside(rd, at, 1.0, rx(sun, -1.15), drift_(), 7); c *= 1.0 - 0.65 * smoothstep(-0.016, 0.0, pane); c += light * 0.05 * (0.5 + 0.5 * sin(k * 2.0 + 1.0)); }
  else {
    let shine = 0.55 + 0.45 * cos(atan2(e.y, e.x) - 1.7); let bevel = exp(-pane * 90.0); c = vec3f(0.42, 0.43, 0.46) * light * (0.70 + 0.65 * shine) * (0.90 + 0.12 * noise(e * vec2f(240.0, 240.0))); c *= 1.0 - 0.6 * smoothstep(0.012, 0.0, pane); c += vec3f(0.30, 0.46, 0.72) * bevel * (0.06 + 0.42 * sunny()); let ring = abs(l - 0.206) - 0.0016; c *= 1.0 - 0.4 * ink(ring, 0.001);
    let n = 24.0; let b0 = floor(an / TAU * n + 0.5) / n * TAU - 0.5236; let b = bolt_(e - vec2f(cos(b0), sin(b0)) * 0.206, 0.0068, b0, light * 1.3); c = mix(c, b.rgb, b.a); if (l > 0.44) { let hx = q.x - 0.478; c *= 0.75 + 0.35 * step(0.0, hx); c *= 1.0 - 0.6 * ink(abs(hx) - 0.002, 0.0015); let n2 = floor(q.y * 20.0 + 0.5) / 20.0; let b2 = bolt_(vec2f(hx - 0.022, q.y - n2), 0.0085, n2 * 9.0, light * 1.3); c = mix(c, b2.rgb, b2.a); if (hx > 0.05) { c = wall(e * 0.92, light * 1.1) * smoothstep(0.03, 0.12, hx + 0.02); let strip = abs(hx - 0.062) - 0.004; let v = band(clamp(q.y * 0.95 + 0.5, 0.0, 1.0)); c = mix(c, tint(v) * (0.12 + 1.5 * v), ink(strip, 0.001)); c += tint(v) * exp(-abs(hx - 0.062) * 40.0) * 0.12 * v; } }
    // Boutons des volets, entre les fenêtres.
    let m = l * vec2f(cos(abs(a) - 0.5236), sin(abs(a) - 0.5236)); let kn = length(m - vec2f(0.345, 0.0)) - 0.0115; c = mix(c, vec3f(0.16) * light * 2.0 * (1.2 - 30.0 * m.y), covered(kn)); let led = length(m - vec2f(0.300, 0.0)) - 0.0040; c = mix(c, tint(fract(k * 0.17)) * (0.2 + 1.4 * band(fract(k * 0.166 + 0.05))), covered(led));
  }
  return c;
}
// Membre qui s'affine d'un bout à l'autre, et raccord en douceur.
fn limb(p: vec2f, a: vec2f, b: vec2f, r0: f32, r1: f32) -> f32 { let e = b - a; let t = clamp(dot(p - a, e) / dot(e, e), 0.0, 1.0); return length(p - a - e * t) - mix(r0, r1, t); }
fn joined(a: f32, b: f32, k: f32) -> f32 { let h = max(k - abs(a - b), 0.0) / k; return min(a, b) - h * h * k * 0.25; }
// Quelqu'un qui flotte devant la baie, de dos, les cheveux libres.
fn floater(p: vec2f, s: f32) -> f32 {
  let t = u.time; let k = 0.5 + 0.5 * sin(t * 0.5); let q = p / s; let w = 0.03 * sin(t * 0.9) + 0.03 * u.bass; let hip = vec2f(0.01, -0.08); let k1 = vec2f(0.17, -0.27 + 0.03 * k); let f1 = vec2f(0.03, -0.49 + 0.04 * k); let k2 = vec2f(-0.07, -0.34); let f2 = vec2f(-0.21, -0.53 - 0.02 * k); let e1 = vec2f(0.23, 0.13 + w); let h1 = vec2f(0.37, 0.27 + w * 2.0); let e2 = vec2f(-0.21, 0.10 - w); let h2 = vec2f(-0.30, 0.26 - w * 2.0);
  var d = joined(limb(q, vec2f(0.0, 0.245), vec2f(0.005, 0.06), 0.085, 0.072), limb(q, vec2f(0.004, 0.05), hip, 0.072, 0.088), 0.05); d = joined(d, limb(q, vec2f(-0.085, 0.250), vec2f(0.085, 0.250), 0.046, 0.046), 0.05); d = joined(d, limb(q, vec2f(0.0, 0.28), vec2f(0.012, 0.36), 0.036, 0.034), 0.05); let head = (q - vec2f(0.018, 0.425)); d = joined(d, length(head * vec2f(1.12, 0.94)) - 0.076, 0.02);
  // Une queue de cheval qui ondule avec les basses.
  let knot = vec2f(-0.045, 0.475); let sw = 0.05 * sin(t * 0.8) + 0.05 * u.bass; let m1 = knot + vec2f(-0.075, 0.055 + sw * 0.5); let m2 = m1 + vec2f(-0.085, 0.005 + sw); d = joined(d, limb(q, knot, m1, 0.024, 0.036), 0.02); d = joined(d, limb(q, m1, m2, 0.036, 0.010), 0.02);
  d = joined(d, limb(q, vec2f(0.105, 0.245), e1, 0.041, 0.031), 0.03); d = joined(d, limb(q, e1, h1, 0.031, 0.021), 0.012); d = joined(d, limb(q, h1, h1 + vec2f(0.030, 0.045), 0.022, 0.012), 0.012); d = joined(d, limb(q, vec2f(-0.105, 0.240), e2, 0.041, 0.031), 0.03); d = joined(d, limb(q, e2, h2, 0.031, 0.021), 0.012); d = joined(d, limb(q, h2, h2 + vec2f(-0.012, 0.050), 0.022, 0.012), 0.012);
  d = joined(d, limb(q, hip + vec2f(0.040, -0.02), k1, 0.070, 0.045), 0.04); d = joined(d, limb(q, k1, f1, 0.046, 0.027), 0.015); d = joined(d, limb(q, f1, f1 + vec2f(-0.020, -0.075), 0.027, 0.015), 0.012); d = joined(d, limb(q, hip + vec2f(-0.040, -0.02), k2, 0.070, 0.045), 0.04); d = joined(d, limb(q, k2, f2, 0.046, 0.027), 0.015); d = joined(d, limb(q, f2, f2 + vec2f(-0.060, -0.045), 0.027, 0.015), 0.012); return d * s;
}
fn bay(p: vec2f) -> vec3f {
  let light = cabin() * 0.40; let sun = sun_(); let wide = ratio() * 0.5; let e = p - vec2f(0.0, 0.055); let half_ = vec2f(wide - 0.050, 0.375); let whole_ = box(e, half_, 0.06); let n = 3.0; let w = 2.0 * half_.x / n; let i = floor(e.x / w + n * 0.5); let x = e.x - (i - n * 0.5 + 0.5) * w; let pane = max(whole_, abs(x) - w * 0.5 + 0.011); var c: vec3f;
  if (pane < 0.002) { let rd = normalize(vec3f(rot(-0.10 + 0.03 * sin(u.time * 0.06)) * e * vec2f(1.0, 1.0), 0.86)); c = outside(rd, vec3f(0.0, -0.930, 0.655), 1.0, sun, drift_(), 7); c *= 1.0 - 0.6 * smoothstep(-0.014, 0.0, pane); c += light * 0.10 * exp(-pow((x + e.y * 0.5) * 9.0 - 1.0, 2.0)); } else { let up = 0.55 + 0.45 * smoothstep(-0.3, 0.3, e.y); c = vec3f(0.36, 0.38, 0.42) * light * up * (1.0 - 0.5 * smoothstep(0.01, 0.0, pane)) + vec3f(0.30, 0.46, 0.72) * exp(-pane * 60.0) * (0.03 + 0.24 * sunny()); if (whole_ > 0.016) { c = wall(p, light * 1.3) * smoothstep(0.0, 0.03, whole_ - 0.012); } let strip = abs(whole_ - 0.0125) - 0.0028; let v = band(clamp(abs(e.x) / wide, 0.0, 1.0)); c = mix(c, tint(v) * (0.10 + 1.5 * v), ink(strip, 0.001)); }
  // Reflet du vaisseau, passager, puis le pupitre et ses commandes.
  let f = floater((rot(0.35 + 0.12 * sin(u.time * 0.11)) * (p - vec2f(-0.36 + 0.05 * sin(u.time * 0.09), 0.02 + 0.03 * sin(u.time * 0.14)))), 0.40); let edge = smoothstep(-0.016, 0.0, f); c = mix(c, vec3f(0.022, 0.026, 0.040) + (vec3f(0.30, 0.45, 0.70) * (0.22 + 0.75 * sunny()) + tint(0.5) * 0.12 * u.beat) * edge * edge * 0.55, covered(f));
  let y = -0.368 + 0.030 * cos(p.x * 1.6); let desk = p.y - y; if (desk < 0.0) { let g = vec2f(p.x * 13.0, desk * 26.0); let id = floor(g); let h = hash2(id + 71.0); let b = box(fract(g) - 0.5, vec2f(0.34, 0.30), 0.10); c = vec3f(0.075, 0.080, 0.095) * (light * 2.2 + 0.10) * (1.0 + 0.8 * exp(desk * 40.0)); if (desk < -0.022) { let v = band(h.y); let on_ = step(0.35, h.x); c = mix(c, mix(vec3f(0.045, 0.050, 0.060), mix(tint(h.y), vec3f(1.0, 0.75, 0.4), 0.25 * step(0.8, h.x)) * (0.10 + 1.4 * v * v), on_), ink(b, 0.05)); } c += vec3f(0.30, 0.46, 0.72) * exp(desk * 120.0) * (0.05 + 0.35 * sunny()); } return c;
}
@fragment fn fs(in: Out) -> @location(0) vec4f {
  var p = centre(in.uv); p.y = -p.y; var c = vec3f(0.0); let sway = vec2f(0.004 * sin(u.time * 0.23), 0.004 * sin(u.time * 0.19)); p = (p + sway) * (1.0 - 0.005 * u.beat * u.look.y);
  switch variant() { case 1: { c = cupola(p); } case 2: { c = bay(p); } default: { c = porthole(p); } }
  return dither(film(c * 1.35) * vignette(in.uv, 0.28), in.uv);
}
