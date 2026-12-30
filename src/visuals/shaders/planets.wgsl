// « Système solaire 3D » : le Soleil et toutes ses planètes. Vue d'ensemble, voyage sans fin de l'une à
// l'autre, ou alignement avec leurs noms. Chaque planète a sa bande du spectre.
// Astres : 0 Soleil, 1 Mercure, 2 Vénus, 3 Terre, 4 Mars, 5 Jupiter, 6 Saturne, 7 Uranus, 8 Neptune,
// 9 Pluton, 10 Lune ; de 11 à 14, les grandes lunes de Jupiter.
fn ink(d: f32, w: f32) -> f32 { return smoothstep(w, -w, d); }
fn seg(p: vec2f, a: vec2f, b: vec2f) -> vec2f { let e = b - a; let t = clamp(dot(p - a, e) / max(dot(e, e), 1e-6), 0.0, 1.0); return vec2f(length(p - a - e * t), t); }
fn tilt(k: i32) -> f32 { switch k { case 3: { return 0.41; } case 4: { return 0.44; } case 5: { return 0.07; } case 6: { return 0.42; } case 7: { return 1.45; } case 8: { return 0.49; } case 9: { return 0.9; } default: { return 0.03; } } }
fn named(k: i32, q: vec2f, tall: f32) -> f32 {
  switch k { case 0: { return centred(vec4u(0x914c3d3u, 0xcu, 0x0u, 0x0u), 6, q, tall); } case 1: { return centred(vec4u(0x150d214du, 0x152u, 0x0u, 0x0u), 7, q, tall); } case 2: { return centred(vec4u(0x1354e156u, 0x0u, 0x0u, 0x0u), 5, q, tall); } case 3: { return centred(vec4u(0x5492154u, 0x0u, 0x0u, 0x0u), 5, q, tall); } case 4: { return centred(vec4u(0x4d204du, 0x0u, 0x0u, 0x0u), 4, q, tall); }
    case 5: { return centred(vec4u(0x1425054au, 0x485u, 0x0u, 0x0u), 7, q, tall); } case 6: { return centred(vec4u(0x12554053u, 0x14eu, 0x0u, 0x0u), 7, q, tall); } case 7: { return centred(vec4u(0x15381495u, 0x13u, 0x0u, 0x0u), 6, q, tall); } case 8: { return centred(vec4u(0x1551014eu, 0x14eu, 0x0u, 0x0u), 7, q, tall); } default: { return centred(vec4u(0xf515310u, 0xeu, 0x0u, 0x0u), 6, q, tall); } }
}
// Cratères : la normale penche vers le creux, puis vers l'extérieur du bourrelet.
fn pits(n: vec3f, s: f32) -> vec3f { let g = n * s; let id = floor(g); let h = hash3(id + s); if (h < 0.35) { return vec3f(0.0); } let e = fract(g) - vec3f(hash3(id + 11.0), hash3(id + 23.0), hash3(id + 37.0)) * 0.4 - 0.3; let d = length(e) / (0.10 + 0.18 * h); let v = e / max(length(e), 0.001); return v * (-0.75 * d * smoothstep(1.0, 0.86, d) + 0.55 * smoothstep(0.86, 1.02, d) * smoothstep(1.5, 1.05, d)); }
fn rough(n: vec3f, k: i32) -> vec3f { if (k == 1 || k == 10 || k > 10) { return normalize(n + (pits(n, 5.0) + pits(n + 0.31, 11.0) * 0.8 + pits(n + 0.17, 23.0) * 0.6) * 0.8); } if (k == 4 || k == 9) { return normalize(n + (pits(n, 9.0) + pits(n + 0.3, 19.0)) * 0.30 + (vec3f(noise3(n * 14.0), noise3(n * 14.0 + 7.0), noise3(n * 14.0 + 13.0)) - 0.5) * 0.35); } return n; }
// Couleur propre d'un astre. `n` : direction depuis son centre, le pôle en haut.
fn skin(k: i32, n: vec3f) -> vec3f {
  let t = u.time;
  switch k {
    case 1: { let v = cloud3(n * 5.0, 5); return mix(vec3f(0.24, 0.21, 0.19), vec3f(0.62, 0.56, 0.50), v) * (0.8 + 0.5 * noise3(n * 40.0)); }
    case 2: { let q = ry(n, t * 0.05 + n.y * n.y * 1.2); let v = cloud3(q * vec3f(3.0, 6.0, 3.0) + cloud3(q * 4.0, 3) * 1.6, 5); return mix(vec3f(0.66, 0.40, 0.17), vec3f(1.0, 0.88, 0.62), smoothstep(0.28, 0.72, v)); }
    case 4: { let v = cloud3(n * 2.6 + 5.0, 6); let w = cloud3(n * 9.0 + 2.0, 5); var c = mix(vec3f(0.62, 0.27, 0.12), vec3f(0.86, 0.50, 0.27), w); let f = noise3(n * 60.0); c = mix(c, vec3f(0.23, 0.12, 0.09), smoothstep(0.51, 0.60, v + 0.16 * (w - 0.5) + 0.05 * (f - 0.5)) * 0.72) * (0.86 + 0.28 * f); c = mix(c, vec3f(0.94, 0.95, 0.97), smoothstep(0.90, 0.93, abs(n.y) + 0.06 * (w - 0.5))); return mix(c, vec3f(0.92, 0.70, 0.50), smoothstep(0.55, 0.75, cloud3(ry(n, t * 0.04) * vec3f(3.0, 7.0, 3.0) + 9.0, 4)) * 0.35); }
    case 5: {
      let q = ry(n, 0.10 * sin(n.y * 21.0) + t * 0.02 * sin(n.y * 13.0)); let a = cloud3(q * vec3f(5.0, 19.0, 5.0), 5) - 0.5; let e = cloud3(q * vec3f(13.0, 26.0, 13.0) + a * 3.0, 4) - 0.5; let y = n.y + a * 0.060 + e * 0.026; let b = noise(vec2f(y * 8.0 + 20.0, 1.0)); let b2 = noise(vec2f(y * 31.0 + 9.0, 5.0));
      var c = mix(vec3f(0.93, 0.86, 0.74), vec3f(0.62, 0.38, 0.22), smoothstep(0.38, 0.66, b)); c = mix(c, vec3f(0.80, 0.55, 0.36), smoothstep(0.55, 0.9, b2) * 0.45); c = mix(c, vec3f(0.46, 0.27, 0.18), exp(-pow((y - 0.17) * 17.0, 2.0)) * 0.8 + exp(-pow((y + 0.20) * 15.0, 2.0)) * 0.7); c = mix(c, vec3f(0.55, 0.52, 0.52), smoothstep(0.66, 0.95, abs(y)) * 0.6); c *= 0.86 + 0.5 * e + 0.18 * a;
      let s = vec2f(atan2(n.x, n.z) * 0.86, (n.y + 0.36) * 1.9); let l = length(s); if (l < 0.42) { let sw = rot(6.0 * exp(-l * 7.0) - t * 0.25) * s; let v = noise(sw * 24.0) * 0.6 + noise(sw * 50.0) * 0.4; c = mix(c, vec3f(0.92, 0.84, 0.74), smoothstep(0.40, 0.26, l) * 0.7); c = mix(c, mix(vec3f(0.62, 0.20, 0.10), vec3f(0.88, 0.42, 0.24), v), smoothstep(0.25, 0.19, l)); } return c;
    }
    case 6: { let a = cloud3(ry(n, t * 0.03) * vec3f(4.0, 24.0, 4.0), 4) - 0.5; let y = n.y + a * 0.025; let b = noise(vec2f(y * 9.0 + 4.0, 2.0)); let b2 = noise(vec2f(y * 36.0, 7.0)); let c = mix(vec3f(0.96, 0.86, 0.64), vec3f(0.76, 0.58, 0.37), smoothstep(0.3, 0.7, b)); return mix(c, vec3f(0.62, 0.60, 0.52), smoothstep(0.75, 0.98, y) * 0.7) * (0.90 + 0.18 * b2 + 0.3 * a); }
    case 7: { let y = n.y; return mix(vec3f(0.50, 0.82, 0.86), vec3f(0.78, 0.95, 0.95), smoothstep(0.2, 0.95, abs(y)) * 0.8 + 0.12 * noise(vec2f(y * 9.0, 3.0))) * (0.95 + 0.08 * cloud3(n * vec3f(4.0, 16.0, 4.0), 3)); }
    case 8: { let q = ry(n, t * 0.05 + n.y); let a = cloud3(q * vec3f(4.0, 15.0, 4.0), 5); var c = mix(vec3f(0.07, 0.18, 0.62), vec3f(0.22, 0.46, 0.95), a + 0.25 * noise(vec2f(n.y * 9.0, 2.0))); let s = vec2f(atan2(n.x, n.z) * 0.9, (n.y + 0.30) * 2.0); c = mix(c, vec3f(0.03, 0.08, 0.32), smoothstep(0.26, 0.15, length(s)) * 0.85); return mix(c, vec3f(0.93, 0.97, 1.0), smoothstep(0.62, 0.78, cloud3(q * vec3f(3.0, 30.0, 3.0) + 4.0, 5)) * 0.8 + 0.7 * smoothstep(0.05, 0.0, abs(length(s * vec2f(1.0, 1.1) - vec2f(0.0, 0.05)) - 0.25)) * step(0.02, s.y) * noise(s * 30.0)); }
    case 9: { let w = cloud3(n * 5.0 + 3.0, 5); var c = mix(vec3f(0.42, 0.30, 0.22), vec3f(0.84, 0.74, 0.62), w); let q = vec2f(atan2(n.x, n.z), n.y + 0.02) * 1.5; let h = length(vec2f(q.x, q.y - 0.55 * abs(q.x) + 0.10)) - 0.52; c = mix(c, vec3f(0.95, 0.90, 0.82) * (0.9 + 0.15 * w), ink(h + 0.12 * (w - 0.5), 0.05)); return mix(c, vec3f(0.30, 0.15, 0.10), smoothstep(0.62, 0.5, n.y + 1.0) * 0.8); }
    case 11: { return mix(vec3f(0.95, 0.82, 0.32), vec3f(0.55, 0.28, 0.12), smoothstep(0.45, 0.7, cloud3(n * 5.0, 4))); }
    case 12: { return mix(vec3f(0.90, 0.88, 0.82), vec3f(0.62, 0.42, 0.30), smoothstep(0.80, 0.97, 1.0 - abs(2.0 * noise3(n * 6.0 + noise3(n * 9.0)) - 1.0))); }
    default: { let v = cloud3(n * 2.4 + 12.0, 5); return mix(vec3f(0.68, 0.67, 0.64), vec3f(0.30, 0.30, 0.31), smoothstep(0.48, 0.60, v)) * (0.86 + 0.3 * noise3(n * 30.0)); }
  }
}
// Surface du Soleil : granules, taches et filaments ; elle gronde avec les basses.
fn fire(n: vec3f, face: f32) -> vec3f { let t = u.time; let q = ry(n, t * 0.02); let a = cloud3(q * 4.0 + vec3f(0.0, t * 0.05, 0.0), 4); let g = cloud3(q * 17.0 + a * 4.0 + t * 0.10, 4); let vein = 1.0 - abs(2.0 * noise3(q * 8.0 + a * 3.0 - t * 0.06) - 1.0); let v = 0.45 * a + 0.55 * g + 0.22 * pow(vein, 6.0) + 0.10 * u.bass; var c = mix(vec3f(0.90, 0.20, 0.02), vec3f(1.0, 0.62, 0.14), smoothstep(0.32, 0.56, v)); c = mix(c, vec3f(1.0, 0.93, 0.66), smoothstep(0.55, 0.80, v)); c *= mix(0.35, 1.0, smoothstep(0.33, 0.40, a + 0.10 * (g - 0.5))); return c * (0.62 + 0.90 * pow(face, 0.55)) * (1.5 + 0.5 * u.bass * u.look.y) + vec3f(1.0, 0.34, 0.06) * pow(1.0 - face, 3.0) * 1.2; }
// Couronne : `x` distance au centre en rayons, `a` angle autour du disque.
fn corona(x: f32, a: f32) -> vec3f { let k = max(x - 1.0, 0.0); let t = u.time; let v = loopband(a / TAU + 0.02 * t); let ray = noise(vec2f(a * 5.0 + 9.0, t * 0.30 - k * 1.2)) * 0.6 + noise(vec2f(a * 13.0, t * 0.5 - k * 2.0)) * 0.4; let long = 0.30 + 0.55 * v * u.look.y + 0.25 * u.beat; return vec3f(1.0, 0.52, 0.18) * (exp(-k / (0.09 + 0.05 * u.bass)) * 0.9 + exp(-k / long * 1.6) * ray * ray * 0.95) + vec3f(1.0, 0.72, 0.42) * 0.20 / (1.0 + k * k * 3.5); }
// Anneaux : opacité et clarté selon la distance, en rayons de la planète. Ils brillent par bandes.
fn hoops(x: f32, k: i32) -> vec2f {
  if (k == 7) { let d = min(min(abs(x - 1.72), abs(x - 1.86)), abs(x - 2.02) * 0.6); return vec2f(smoothstep(0.014, 0.004, d) * 0.55, 0.7); } if (x < 1.22 || x > 2.32) { return vec2f(0.0); }
  let grain_ = 0.55 + 0.45 * noise(vec2f(x * 46.0, 3.0)) - 0.20 * noise(vec2f(x * 150.0, 8.0)); var a = 0.30 * smoothstep(1.22, 1.30, x); a = mix(a, 0.95, smoothstep(1.50, 1.55, x)); a *= 1.0 - 0.94 * smoothstep(1.935, 1.955, x) * smoothstep(2.035, 2.015, x); a = mix(a, a * 0.72, smoothstep(2.02, 2.04, x)); a *= smoothstep(2.30, 2.26, x) * (1.0 - 0.8 * smoothstep(0.012, 0.004, abs(x - 2.21))); return vec2f(a * (0.55 + 0.55 * grain_), 0.55 + 0.55 * grain_ + 0.55 * band((x - 1.22) / 1.1) * u.look.y);
}
fn pole(k: i32) -> vec3f { return rz(rx(vec3f(0.0, 1.0, 0.0), select(0.30, 0.25, k == 7)), tilt(k)); }
fn ringed(ro: vec3f, rd: vec3f, b: vec4f, k: i32, sun: vec3f) -> vec4f {
  let up = pole(k); let s = dot(rd, up); let t = dot(b.xyz - ro, up) / select(s, 1e-4, abs(s) < 1e-4); if (t < 0.0) { return vec4f(0.0, 0.0, 0.0, -1.0); } let q = ro + rd * t - b.xyz; let v = hoops(length(q) / b.w, k); if (v.x < 0.004) { return vec4f(0.0, 0.0, 0.0, -1.0); }
  // Ombre de la planète sur ses anneaux.
  let e = dot(q, sun); let miss = length(q - sun * e) / b.w; let dark = select(1.0, smoothstep(0.96, 1.04, miss), e < 0.0); return vec4f(v.y * (0.05 + 0.95 * dark) * (0.55 + 0.5 * abs(dot(sun, up))), v.x, length(q) / b.w, t);
}
// Garde l'astre le plus proche touché par le rayon.
struct Hit { t: f32, who: i32, at: vec4f }
fn nearer(h: Hit, ro: vec3f, rd: vec3f, k: i32, b: vec4f) -> Hit { if (b.w <= 0.0) { return h; } let t = ball(ro, rd, b.xyz, b.w); if (t > 0.0 && t < h.t) { return Hit(t, k, b); } return h; }
// Éclaire ce que le rayon a touché, puis ajoute la couronne et les anneaux. `s` : le Soleil ; `r6` et `r7` :
// Saturne et Uranus, de rayon nul si elles sont absentes. `far` : la lumière vient de `sun_`, sinon du Soleil.
fn cosmos(ro: vec3f, rd: vec3f, back: vec3f, h: Hit, s: vec4f, r6: vec4f, r7: vec4f, far: bool, sun_: vec3f, fine: i32) -> vec3f {
  var c = back; let who = h.who; let best = h.t;
  if (s.w > 0.0 && who != 0) { let e = ro - s.xyz; let b = dot(e, rd); if (b < 0.0 && best > -b - s.w) { let v = e - rd * b; let l = length(v) / s.w; if (l < 9.0) { c += corona(l, atan2(v.y, dot(v, normalize(cross(rd, vec3f(0.0, 1.0, 0.0)))))) * smoothstep(9.0, 5.0, l); } } }
  if (who >= 0) {
    let b = h.at; let n = (ro + rd * best - b.xyz) / b.w; let face = max(dot(n, -rd), 0.0);
    if (who == 0) { c = fire(n, face); } else {
      let sun = select(normalize(s.xyz - b.xyz), sun_, far); let roll = u.time * select(0.05, 0.12, who == 5 || who == 6) + f32(who); let g = rz(n, -tilt(who)); let m = ry(g, roll); var l = dot(n, sun);
      if (who == 3) { c = globe(m, ry(rz(sun, -0.41), roll), ry(rz(-rd, -0.41), roll), fine); } else { let nn = rough(m, who); let d = dot(nn, ry(rz(sun, -tilt(who)), roll)); let soft = select(0.0, 0.22, who == 2 || (who > 4 && who < 9)); let lit = smoothstep(-soft - 0.02, 1.0, d) * smoothstep(-soft - 0.06, 0.12, l); c = skin(who, m) * (lit * 1.45 + 0.022);
        if (who == 6 || who == 7) { let up = pole(who); let q = (n - up * dot(n, up)); let h = dot(n, up); let z = -h / dot(sun, up); if (z > 0.0) { c *= 1.0 - 0.80 * hoops(length(n + sun * z), who).x; } } }
      // Liseré de l'atmosphère, dans la couleur de l'astre, plus vif quand sa bande joue.
      var air_ = vec3f(0.0); switch who { case 2: { air_ = vec3f(1.0, 0.80, 0.45); } case 3: { air_ = vec3f(0.25, 0.55, 1.0) * 1.4; } case 4: { air_ = vec3f(0.95, 0.55, 0.35) * 0.5; } case 5: { air_ = vec3f(0.95, 0.75, 0.55) * 0.5; } case 6: { air_ = vec3f(1.0, 0.86, 0.60) * 0.5; } case 7: { air_ = vec3f(0.55, 0.95, 1.0); } case 8: { air_ = vec3f(0.30, 0.55, 1.0) * 1.2; } default: { } }
      let v = band(f32(who) / 10.5); c += air_ * pow(1.0 - face, 3.0) * smoothstep(-0.25, 0.5, l) * (0.45 + 0.9 * v); c *= smoothstep(0.0, 0.10, face) * 0.35 + 0.65;
    }
  }
  if (r6.w > 0.0) { c = circled(c, ro, rd, best, r6, 6, s, far, sun_); } if (r7.w > 0.0) { c = circled(c, ro, rd, best, r7, 7, s, far, sun_); } return c;
}
fn circled(c: vec3f, ro: vec3f, rd: vec3f, best: f32, b: vec4f, k: i32, s: vec4f, far: bool, sun_: vec3f) -> vec3f { let e = ro - b.xyz; if (length(e - rd * dot(e, rd)) > b.w * 2.4) { return c; } let h = ringed(ro, rd, b, k, select(normalize(s.xyz - b.xyz), sun_, far)); if (h.w < 0.0 || h.w > best) { return c; } return mix(c, select(mix(vec3f(0.66, 0.54, 0.40), vec3f(1.0, 0.90, 0.72), smoothstep(1.4, 2.0, h.z)), vec3f(0.70, 0.80, 0.85), k == 7) * h.x, h.y); }
fn size_of(k: i32) -> f32 { switch k { case 0: { return 0.62; } case 1: { return 0.085; } case 2: { return 0.140; } case 3: { return 0.150; } case 4: { return 0.110; } case 5: { return 0.440; } case 6: { return 0.350; } case 7: { return 0.240; } case 8: { return 0.230; } case 9: { return 0.075; } default: { return 0.042; } } }
fn turn_of(k: i32) -> f32 { let r = path_of(k); return f32(k) * 2.4 + 0.7 + u.time * 0.20 / pow(r, 1.1); }
fn path_of(k: i32) -> f32 { switch k { case 1: { return 1.12; } case 2: { return 1.55; } case 3: { return 2.05; } case 4: { return 2.55; } case 5: { return 3.95; } case 6: { return 5.15; } case 7: { return 6.30; } case 8: { return 7.25; } default: { return 8.05; } } }
fn planet(k: i32) -> vec4f { let v = band(f32(k) / 10.5); let a = turn_of(k); let r = path_of(k); return vec4f(cos(a) * r, select(0.0, sin(a) * 1.3, k == 9), sin(a) * r, size_of(k) * (1.0 + 0.10 * v * u.look.y)); }
fn overview(p: vec2f) -> vec3f {
  let t = u.time;
  let turn = t * 0.025 + 0.4; let high = 0.42 + 0.16 * sin(t * 0.043); let far = 9.6 + 0.9 * sin(t * 0.031) - 0.12 * u.beat * u.look.y; let ro = far * vec3f(cos(turn) * cos(high), sin(high), sin(turn) * cos(high)); let w = normalize(vec3f(0.0, -0.10, 0.0) - ro); let x = normalize(cross(w, vec3f(0.0, 1.0, 0.0))); let y = cross(x, w); let q = rot(0.05 * sin(t * 0.06)) * p; let rd = normalize(w * 1.28 + x * q.x + y * q.y); var c = stars(rd) * 0.9;
  let s = vec4f(0.0, 0.0, 0.0, size_of(0) * (1.0 + 0.035 * u.beat * u.look.y)); var h = nearer(Hit(1e6, -1, vec4f(0.0)), ro, rd, 0, s); var r6 = s; var r7 = s;
  for (var k = 1; k < 10; k++) { let b = planet(k); h = nearer(h, ro, rd, k, b); if (k == 3) { let m = t * 0.9; h = nearer(h, ro, rd, 10, vec4f(b.xyz + vec3f(cos(m), 0.25 * sin(m), sin(m)) * 0.27, 0.040)); } if (k == 6) { r6 = b; } if (k == 7) { r7 = b; } }
  let hit = -ro.y / rd.y; let near = h.t;
  var over = vec3f(0.0);
  if (hit > 0.0) {
    let g = ro + rd * hit; let r = length(g.xz); let a = atan2(g.z, g.x); let slope = abs(dot(g.xz / max(r, 0.01), normalize(rd.xz))); let f = hit * px() / 1.28 * mix(1.0, 1.0 / max(abs(rd.y), 0.08), slope);
    // Orbites : des cordes que leur bande fait vibrer, avec la traînée de la planète.
    var k = 1; for (; k < 8; k++) { if (r < (path_of(k) + path_of(k + 1)) * 0.5) { break; } } { let v = band(f32(k) / 10.5); let d = abs(r + 0.016 * v * sin(a * f32(9 + k * 3) + t * 7.0) * u.look.y - path_of(k)); let back = fract((turn_of(k) - a) / TAU); let tail = exp(-back * 5.0); let ink_ = tint(f32(k - 1) / 7.0); over += ink_ * (smoothstep(f * 1.8, f * 0.3, d) * min(1.0, 0.012 / f + 0.25) * (0.14 + 0.55 * v + 0.75 * tail) + exp(-d * 26.0) * 0.16 * (v * v + tail * 0.6)); }
    // Ceinture d'astéroïdes, et l'onde de choc de chaque coup.
    if (r > 2.80 && r < 3.45) { for (var i = 0; i < 2; i++) { let n = 150.0 + 90.0 * f32(i); let z = fract(a / TAU + t * 0.0045) * n; let ring = r * 13.0 + f32(i) * 0.5; let id = vec2f(floor(z), floor(ring) + 60.0 * f32(i)); let h = hash2(id); let o = vec2f((fract(z) - 0.5 - (h.x - 0.5) * 0.6) * TAU * r / n, (fract(ring) - 0.5 - (h.y - 0.5) * 0.6) / 13.0); let size = 0.006 + 0.012 * h.x * h.y; let l = length(o); over += vec3f(0.78, 0.70, 0.60) * smoothstep(size + f, size - f, l) * step(0.35, h.y) * (0.25 + 0.5 * h.x + 1.1 * band(h.x) * u.look.y) * smoothstep(2.80, 2.95, r) * smoothstep(3.45, 3.30, r); } }
    let wave_ = u.shape.w * 5.0; over += mix(u.accent.rgb, u.second.rgb, 0.4) * exp(-abs(r - wave_ - 0.6) * 5.0) * exp(-u.shape.w * 2.4) * 0.20 * u.look.y * smoothstep(9.0, 6.0, r) * (0.6 + 0.8 * noise(vec2f(a * 9.0, r * 2.0 - t)));
  }
  // Une comète passe de temps en temps, la queue à l'opposé du Soleil.
  let leg = fract(t / 31.0) * 2.4 - 0.6; if (leg > 0.0 && leg < 1.0) { let n = floor(t / 31.0); let b = n * 2.4; let s = (leg - 0.5) * 2.0; let at = ry(vec3f(1.5 + 0.8 * s * s, 1.1 - 0.5 * s, s * 9.0), b); let e = at - ro; let z = dot(e, w); let tip = at + normalize(at) * (0.9 + 1.6 * exp(-abs(s) * 2.0)); let e2 = tip - ro; let z2 = dot(e2, w); if (z > 0.3 && z2 > 0.3) { let h = vec2f(dot(e, x), dot(e, y)) / z * 1.28; let h2 = vec2f(dot(e2, x), dot(e2, y)) / z2 * 1.28; let d = seg(q, h, h2); let fade = smoothstep(0.0, 0.12, leg) * smoothstep(1.0, 0.88, leg); over += (vec3f(0.55, 0.80, 1.0) * exp(-d.x / (0.004 + 0.030 * d.y) * 1.4) * (1.0 - d.y) * 0.55 + vec3f(1.0) * exp(-length(q - h) * 190.0) * 1.6) * fade * (0.7 + 0.6 * u.level1.z); } }
  if (hit > 0.0 && hit < near) { c = cosmos(ro, rd, c, h, s, r6, r7, false, vec3f(0.0), 4) + over; } else { c = cosmos(ro, rd, c + over, h, s, r6, r7, false, vec3f(0.0), 4); } return c;
}
// Voyage : les astres sont posés l'un après l'autre sur la route ; on ralentit en passant devant chacun.
fn stop_at(n: f32) -> vec3f { let k = n - 10.0 * floor(n / 10.0); return vec3f(select(-1.0, 1.0, fract(n * 0.5) < 0.25) * select(2.25, 3.3, k == 6.0 || k == 0.0), 0.34 * sin(n * 1.7), 30.0 * n); }
fn voyage(p: vec2f) -> vec3f {
  let t = u.time; let s = t / 14.0 + 0.92; let n = floor(s); let f = s - n; let along = n + f - 0.90 * sin(TAU * f) / TAU; let ro = vec3f(0.30 * sin(t * 0.21), 0.20 * sin(t * 0.17), 30.0 * along - 1.0 - 0.10 * u.beat * u.look.y); let a = stop_at(n); let b = stop_at(n + 1.0); let ka = i32(n - 10.0 * floor(n / 10.0)); let kb = (ka + 1) % 10; let look = smoothstep(0.13, 0.42, f);
  let w = normalize(mix(normalize(a - ro), normalize(b - ro), look) + vec3f(select(0.24, -0.24, a.x > 0.0) * (1.0 - look), 0.0, 0.0)); let x = normalize(cross(w, vec3f(0.0, 1.0, 0.0))); let y = cross(x, w); let q = rot(0.10 * sin(t * 0.11)) * p; let rd = normalize(w * 1.05 + x * q.x + y * q.y);
  let one = vec4f(a, select(1.0, 1.5, ka == 0) * (1.0 + 0.012 * u.beat)); let two = vec4f(b, select(1.0, 1.5, kb == 0) * (1.0 + 0.012 * u.beat)); let none = vec4f(0.0); var h = nearer(nearer(Hit(1e6, -1, none), ro, rd, ka, one), ro, rd, kb, two); let m = t * 0.10;
  if (ka == 3 || kb == 3) { let e = select(b, a, ka == 3); h = nearer(h, ro, rd, 10, vec4f(e + vec3f(cos(m) * 2.1, 0.35, sin(m) * 2.1), 0.20)); } if (ka == 5 || kb == 5) { let e = select(b, a, ka == 5); for (var i = 0; i < 4; i++) { let r = 1.45 + 0.38 * f32(i); let g = t * 0.22 / r + f32(i) * 1.9 + 1.0; h = nearer(h, ro, rd, 11 + i, vec4f(e + vec3f(cos(g), 0.04 * f32(i), sin(g)) * r, 0.050 + 0.012 * f32(i % 3))); } }
  let sun = normalize(vec3f(-0.75 * sign(a.x) * (1.0 - look) - 0.75 * sign(b.x) * look, 0.38, -0.62)); var c = stars(rd); c += vec3f(1.0, 0.92, 0.80) * (exp(-acos(clamp(dot(rd, sun), -1.0, 1.0)) * 34.0) * 1.8 + 0.10 * exp(-acos(clamp(dot(rd, sun), -1.0, 1.0)) * 5.0)) * select(1.0, 0.0, ka == 0 && look < 0.5);
  c = cosmos(ro, rd, c, h, select(select(none, two, kb == 0), one, ka == 0), select(select(none, two, kb == 6), one, ka == 6), select(select(none, two, kb == 7), one, ka == 7), true, sun, 6);
  // Poussières : elles filent quand on accélère, et brillent sur les aigus.
  let speed = 1.0 - 0.90 * cos(TAU * f); let v = vec2f(dot(vec3f(0.0, 0.0, 1.0), x), dot(vec3f(0.0, 0.0, 1.0), y)) / max(w.z, 0.15) * 1.05; if (w.z > 0.2) { let e = q - v; let l = length(e); let g = atan2(e.y, e.x) / TAU * 90.0; let h = hash2(vec2f(floor(g), 3.0)); let z = fract(h.x - t * (0.10 + 0.22 * speed) * (0.5 + h.y)); let at = 0.05 / max(z, 0.03); let long = 0.02 + 0.16 * speed * speed * at; let d = max(abs(l - at) - long, 0.0); c += tint(h.y) * smoothstep(0.35, 0.0, abs(fract(g) - 0.5)) * exp(-d * 60.0) * (1.0 - z) * step(0.45, h.y) * (0.10 + 0.55 * u.level1.z + 0.30 * u.beat) * smoothstep(0.04, 0.2, l) * smoothstep(0.35, 1.2, speed); }
  // Nom de l'astre, le temps du passage.
  let who = select(ka, kb, f > 0.5); let show = smoothstep(0.86, 0.95, f) + smoothstep(0.22, 0.12, f); let tag = p - vec2f(-ratio() * 0.5 + 0.30, -0.40); if (show > 0.0 && abs(tag.x) < 0.30 && abs(tag.y) < 0.06) { let d = named(who, vec2f(tag.x, -tag.y), 0.055); c = mix(c, vec3f(0.94, 0.97, 1.0), ink(d - 0.0036, px()) * show) + tint(0.3) * exp(-max(d, 0.0) * 60.0) * 0.16 * show; let line = abs(tag.y + 0.046) - 0.0008; let v2 = band(clamp(tag.x * 1.7 + 0.5, 0.0, 1.0)); c += tint(0.6) * ink(line - 0.004 * v2, px()) * show * step(abs(tag.x), 0.20) * 0.8; } return c;
}
// Alignement : le Soleil au bord, les planètes en file, chacune sur sa corde vibrante.
fn lineup(p: vec2f) -> vec3f {
  let t = u.time; let k0 = ratio() / 1.778; let edge = -ratio() * 0.5; var c = stars(normalize(vec3f(rot(t * 0.006) * p, 1.3))) * 0.9; let sun = vec4f(edge - 0.86, 0.0, 0.0, 1.02 * (1.0 + 0.010 * u.beat * u.look.y)); let ro = vec3f(p, 5.0); let rd = vec3f(0.0, 0.0, -1.0); var h = nearer(Hit(1e6, -1, sun), ro, rd, 0, sun); var name_ = -1; var spot = vec2f(0.0); var r6 = sun; var r7 = sun; let e = p - sun.xy; let away = length(e); var cord = vec2f(9.0, 0.0);
  for (var k = 1; k < 10; k++) { var x = 0.0; var r = 0.0; switch k { case 1: { x = 0.265; r = 0.020; } case 2: { x = 0.350; r = 0.034; } case 3: { x = 0.452; r = 0.036; } case 4: { x = 0.548; r = 0.026; } case 5: { x = 0.765; r = 0.150; } case 6: { x = 1.090; r = 0.110; } case 7: { x = 1.370; r = 0.068; } case 8: { x = 1.555; r = 0.064; } default: { x = 1.690; r = 0.016; } }
    let v = band(f32(k - 1) / 9.5); let y = 0.030 * sin(t * 0.5 + f32(k) * 1.3) + 0.050 * v * u.look.y * select(1.0, -1.0, k % 2 == 0); let at = vec2f(edge + x * k0, y); let b = vec4f(at, 0.0, r * (1.0 + 0.10 * v * u.look.y)); h = nearer(h, ro, rd, k, b); if (k == 6) { r6 = b; } if (k == 7) { r7 = b; } if (k == 3) { let m = t * 0.35; h = nearer(h, ro, rd, 10, vec4f(b.xyz + vec3f(cos(m), 0.3 * sin(m), sin(m)) * 0.062, 0.010)); } let base = -0.235 - 0.050 * f32(k % 2); if (abs(p.x - at.x) < 0.085 && abs(p.y - base) < 0.022) { name_ = k; spot = vec2f(at.x, base); }
    let big = away - (at.x - sun.x); if (abs(big) < abs(cord.x)) { cord = vec2f(big, f32(k)); }
  }
  // Orbites : des arcs centrés sur le Soleil, pincés comme des cordes.
  if (abs(cord.x) < 0.10) { let v = band((cord.y - 1.0) / 9.5); let bow = cos(e.y * 3.1); let d = abs(cord.x - v * u.look.y * 0.016 * bow * sin(t * (9.0 + cord.y)) - 0.004 * wave(fract(p.y + 0.5)) * bow); c += tint((cord.y - 1.0) / 8.0) * (ink(d - 0.0006, px()) * (0.20 + 0.75 * v) + exp(-d * 120.0) * 0.18 * v); }
  c = cosmos(ro, rd, c, h, sun, r6, r7, true, normalize(vec3f(-0.80, 0.16, 0.58)), 5);
  if (name_ > 0) { let q = p - spot; let d = named(name_, vec2f(q.x, -q.y), 0.020); let v = band(f32(name_ - 1) / 9.5); c *= 1.0 - 0.65 * smoothstep(0.012, 0.0, d); c = mix(c, mix(vec3f(0.88, 0.92, 0.97), tint(f32(name_ - 1) / 8.0) * 1.4, v * 0.5), ink(d - 0.0015, px())); }
  return c;
}
@fragment fn fs(in: Out) -> @location(0) vec4f {
  var p = centre(in.uv); p.y = -p.y; var c: vec3f; switch variant() { case 1: { c = voyage(p); } case 2: { c = lineup(p); } default: { c = overview(p); } } return dither(film(c * 1.25) * vignette(in.uv, 0.25), in.uv);
}
