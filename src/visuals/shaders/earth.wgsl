// L'espace : bruit en volume, étoiles, et la Terre avec ses mers, ses nuages, ses villes et ses aurores.
fn hash3(p: vec3f) -> f32 { let q = bitcast<vec3u>(vec3i(p)); var h = q.x * 1597334677u ^ q.y * 3812015801u ^ q.z * 2798796415u; h = (h ^ (h >> 16u)) * 2246822519u; h = (h ^ (h >> 13u)) * 3266489917u; return f32(h ^ (h >> 16u)) / 4294967295.0; }
fn noise3(p: vec3f) -> f32 {
  let i = floor(p); let f = p - i; let s = f * f * (3.0 - 2.0 * f); let e = vec2f(0.0, 1.0);
  let a = mix(vec4f(hash3(i), hash3(i + e.xyx), hash3(i + e.xxy), hash3(i + e.xyy)), vec4f(hash3(i + e.yxx), hash3(i + e.yyx), hash3(i + e.yxy), hash3(i + e.yyy)), s.x); let b = mix(a.xz, a.yw, s.y); return mix(b.x, b.y, s.z);
}
fn cloud3(q: vec3f, n: i32) -> f32 { var p = q; var v = 0.0; var a = 0.5; for (var i = 0; i < n; i++) { v += a * noise3(p); p = p.yzx * 2.03 + vec3f(7.1, 3.7, 5.3); a *= 0.5; } return v; }
fn rx(v: vec3f, a: f32) -> vec3f { let c = cos(a); let s = sin(a); return vec3f(v.x, c * v.y - s * v.z, s * v.y + c * v.z); }
fn ry(v: vec3f, a: f32) -> vec3f { let c = cos(a); let s = sin(a); return vec3f(c * v.x + s * v.z, v.y, c * v.z - s * v.x); }
fn rz(v: vec3f, a: f32) -> vec3f { let c = cos(a); let s = sin(a); return vec3f(c * v.x - s * v.y, s * v.x + c * v.y, v.z); }
// Distance à une sphère ; négative si le rayon passe à côté.
fn ball(ro: vec3f, rd: vec3f, at: vec3f, r: f32) -> f32 { let e = ro - at; let b = dot(e, rd); let k = b * b - dot(e, e) + r * r; if (k < 0.0) { return -1.0; } return -b - sqrt(k); }
// Étoiles : elles scintillent avec leur bande du spectre. La Voie lactée traverse le ciel.
fn stars(d: vec3f) -> vec3f {
  var c = vec3f(0.0);
  for (var i = 0; i < 2; i++) { let n = 46.0 + 50.0 * f32(i); let a = abs(d); var q: vec2f; var side: f32; if (a.x > a.y && a.x > a.z) { q = d.yz / d.x; side = 1.0 * sign(d.x); } else if (a.y > a.z) { q = d.xz / d.y; side = 3.0 * sign(d.y); } else { q = d.xy / d.z; side = 5.0 * sign(d.z); } let g = q * n; let id = floor(g); let h = hash2(id + side * 100.0); if (h.x < 0.90 - 0.10 * f32(i)) { continue; } let k = hash2(id + side * 57.0 + 9.0); let l = length(fract(g) - 0.5 - (k - 0.5) * 0.6) / n; let size = px() * (0.7 + 1.1 * pow(h.y, 4.0)); c += mix(vec3f(0.70, 0.82, 1.0), vec3f(1.0, 0.84, 0.66), k.x) * (smoothstep(size * 1.5, size * 0.3, l) + 0.10 * exp(-l / size * 0.7) * step(0.9, h.y)) * (0.35 + 0.9 * band(k.y)) * (0.75 + 0.25 * sin(u.time * (1.0 + 3.0 * k.y) + h.y * 60.0)); }
  let w = dot(d, normalize(vec3f(0.35, 0.72, -0.60))); let milky = exp(-w * w * 16.0); if (milky > 0.02) { let v = cloud3(d * 4.2 + 3.0, 4); c += mix(vec3f(0.10, 0.12, 0.22), vec3f(0.26, 0.19, 0.20), v) * milky * smoothstep(0.30, 0.75, v) * 0.55; } return c;
}
// La surface, vue d'en haut. `n` : la direction depuis le centre, dans le repère de la planète ; `sun` et
// `eye` : vers le soleil et vers l'œil ; `fine` : nombre de détails.
fn globe(n: vec3f, sun: vec3f, eye: vec3f, fine: i32) -> vec3f {
  let near = fine > 4; let warp = vec3f(noise3(n * 2.1 + 4.0), noise3(n * 2.1 + 9.0), noise3(n * 2.1 + 14.0)) - 0.5; let e = cloud3(n * 1.9 + warp * 0.85 + 20.0, fine + 1); let land_ = smoothstep(0.497, 0.501, e); let lat = abs(n.y); let light = dot(n, sun); let lit = smoothstep(-0.06, 0.30, light); let face = max(dot(n, eye), 0.0);
  let wild = cloud3(n * 13.0 + warp * 3.0 + 31.0, max(fine - 2, 2)); let ridge = 1.0 - abs(2.0 * noise3(n * 38.0 + wild * 2.2) - 1.0); let grain_ = select(0.5, noise3(n * 210.0) * 0.6 + noise3(n * 520.0) * 0.4, near);
  // Terres : forêts, savanes, déserts, montagnes et neiges ; mers claires près des côtes.
  var c = vec3f(0.0); let ice = smoothstep(0.80, 0.86, lat + 0.14 * (wild - 0.5));
  if (land_ > 0.0) { let dry = noise3(n * 3.4 + 11.0) + 0.35 * (wild - 0.5); var soil = mix(vec3f(0.028, 0.085, 0.026), vec3f(0.140, 0.165, 0.070), smoothstep(0.36, 0.62, wild)); soil = mix(soil, mix(vec3f(0.52, 0.34, 0.18), vec3f(0.62, 0.47, 0.30), wild), smoothstep(0.50, 0.68, dry)); let high = smoothstep(0.54, 0.66, e + 0.10 * (ridge - 0.5)); soil = mix(soil, vec3f(0.26, 0.21, 0.17) * (0.55 + 0.9 * ridge), high * 0.8); soil *= (0.62 + 0.55 * ridge * (0.4 + wild)) * (0.72 + 0.56 * grain_); c = mix(soil, vec3f(0.80, 0.86, 0.92) * (0.75 + 0.3 * ridge), max(ice, smoothstep(0.60, 0.70, e) * smoothstep(0.66, 0.92, ridge) * 0.85)); }
  if (land_ < 1.0) { var sea = mix(vec3f(0.005, 0.026, 0.085), vec3f(0.012, 0.075, 0.150), smoothstep(0.36, 0.480, e)); sea = mix(sea, vec3f(0.030, 0.260, 0.300), smoothstep(0.482, 0.499, e) * (0.5 + 0.7 * grain_)); sea = mix(sea, vec3f(0.70, 0.80, 0.88), smoothstep(0.90, 0.94, lat + 0.08 * (wild - 0.5))); c = mix(sea, c, land_); }
  c *= lit * 1.40; let half_ = normalize(sun + eye); let gleam = max(dot(n, half_), 0.0); c += (vec3f(1.0, 0.86, 0.66) * pow(gleam, 260.0) * (0.7 + 0.8 * grain_) * 1.2 + vec3f(0.42, 0.46, 0.48) * pow(gleam, 26.0) * 0.20) * (1.0 - land_) * lit;
  // Les villes s'allument du côté de la nuit, au rythme des bandes : foyers, routes et ports.
  let night = smoothstep(0.08, -0.12, light); if (night > 0.0) { let people_ = noise3(n * 9.0 + 3.0); let hub = smoothstep(0.55, 0.86, noise3(n * 46.0) + 0.28 * (people_ - 0.4)); let far = smoothstep(0.05, 0.35, face); var dots = hub * 0.9; if (near) { let road = smoothstep(0.90, 0.995, 1.0 - abs(2.0 * noise3(n * 64.0 + 5.0) - 1.0)) * smoothstep(0.38, 0.60, people_); let s = noise3(n * 330.0); let s2 = noise3(n * 760.0); let core = smoothstep(0.55, 1.0, hub); dots = mix(hub * 0.40, hub * (0.10 + 2.0 * smoothstep(0.60 - 0.16 * core, 0.92 - 0.10 * core, s * 0.55 + s2 * 0.55)) + core * 0.35 + road * (0.08 + 0.9 * smoothstep(0.55, 0.85, s2)) * 0.6 + smoothstep(0.80, 0.93, s) * smoothstep(0.40, 0.65, people_) * 0.7, far); } let coast_ = 1.0 + 1.2 * smoothstep(0.53, 0.50, e); c += mix(vec3f(1.0, 0.58, 0.22), vec3f(1.0, 0.84, 0.60), hub) * dots * coast_ * land_ * (1.0 - ice) * night * (0.45 + 1.4 * band(fract(noise3(n * 14.0) * 2.0))) + vec3f(0.005, 0.009, 0.020) * night * (1.0 + land_ * wild); }
  // Nuages : grandes masses, tourbillons et moutons, avec leur ombre portée.
  let m = ry(n, u.time * 0.006); let v = cloud3(m * vec3f(2.4, 4.4, 2.4) + warp * 1.6 + 40.0, 4); var puff = 0.5; var shade_ = 0.5; if (near && v > 0.36) { let q = m * vec3f(26.0, 34.0, 26.0) + warp * 9.0; puff = cloud3(q, 5); shade_ = noise3(q + sun * 0.55) * 0.6 + 0.2; } let mass = v * 0.62 + puff * 0.42; let k = smoothstep(0.525, 0.640, mass); let dusk_ = exp(-pow((light - 0.02) * 7.0, 2.0)); c *= 1.0 - 0.50 * smoothstep(0.50, 0.60, v * 0.62 + shade_ * 0.42) * lit;
  c = mix(c, mix(vec3f(0.88, 0.92, 0.97), vec3f(1.0, 0.55, 0.32), dusk_ * 0.75) * (lit * (0.52 + 0.75 * smoothstep(0.54, 0.74, mass)) + 0.008), k * 0.95);
  // Des orages : la foudre éclaire les nuages de l'intérieur sur les coups forts.
  if (night > 0.2) { let g = n * 9.0; let id = floor(g); let f = fract(g) - 0.5; let h = hash3(id + floor(u.subject.w) * 3.0); c += vec3f(0.62, 0.72, 1.0) * k * step(0.90, h) * exp(-u.shape.w * 9.0) * night * exp(-dot(f, f) * 11.0) * 2.4 * u.look.y; }
  return c;
}
// Tout ce qu'on voit dehors. `at` et `r` : la Terre ; `sun` : vers le soleil ; `spin_` : chemin de l'orbite ;
// `fine` : détails.
fn outside(rd: vec3f, at: vec3f, r: f32, sun: vec3f, spin_: f32, fine: i32) -> vec3f {
  let t = ball(vec3f(0.0), rd, at, r); let to = dot(at, rd); let near = rd * to - at; let miss = length(near) - r; let rim = normalize(near); let lit = smoothstep(-0.30, 0.25, dot(rim, sun)); let warm = exp(-pow((dot(rim, sun) + 0.02) * 5.0, 2.0));
  if (t > 0.0) {
    let hit = rd * t - at; let n = hit / r; let m = rz(rx(n, spin_), 0.85); let s = rz(rx(sun, spin_), 0.85); var c = globe(m, s, rz(rx(-rd, spin_), 0.85), fine); let f = pow(1.0 - max(dot(n, -rd), 0.0), 3.0); let day_ = smoothstep(-0.12, 0.25, dot(n, sun)); return mix(c, mix(vec3f(0.20, 0.46, 0.92), vec3f(0.95, 0.50, 0.30), exp(-pow((dot(n, sun) - 0.02) * 8.0, 2.0)) * 0.6) * day_, clamp(f * 0.85 + 0.05, 0.0, 0.92) * (0.15 + 0.85 * day_)) + vec3f(0.10, 0.32, 0.16) * pow(f, 3.0) * (1.0 - day_) * 0.25;
  }
  var c = stars(rx(rd, spin_ * 1.0 + 1.0));
  // Soleil, Lune, puis l'atmosphère, son liseré de nuit et les aurores.
  let sd = max(dot(rd, sun), 0.0); let a = acos(min(sd, 1.0)); let air_ = smoothstep(0.0, 0.03, miss / r); c += vec3f(1.0, 0.95, 0.86) * (smoothstep(0.034, 0.028, a) * 6.0 + 0.55 * exp(-a * 26.0) + 0.16 * exp(-a * 6.0)) * mix(0.5, 1.0, air_);
  let moon = normalize(vec3f(-0.42, 0.30, 0.86)); let md = rd - moon * dot(rd, moon); let ml = length(md); if (ml < 0.030 && dot(rd, moon) > 0.0) { let z = sqrt(max(1.0 - ml * ml / 0.0009, 0.0)); let mn = normalize(md / 0.030 - moon * z); c = vec3f(0.62, 0.61, 0.58) * (0.70 + 0.5 * noise3(mn * 5.0 + 2.0)) * max(dot(mn, sun), 0.0) * 1.1 + 0.012; }
  if (to > 0.0 && miss < r * 0.30) {
    let h = miss / r; c += mix(vec3f(0.16, 0.44, 1.0), vec3f(1.0, 0.46, 0.20), warm * exp(-h * 160.0)) * (exp(-h * 62.0) * 0.95 + exp(-h * 200.0) * 0.6) * lit; let dark = 1.0 - lit; c += vec3f(0.26, 0.80, 0.36) * (0.30 * exp(-pow((h - 0.0165) * 420.0, 2.0)) + 0.10 * exp(-h * 90.0)) * dark;
    let x = atan2(rim.x, rim.z * 0.6 + rim.y * 0.8) * 6.0; let bend = 1.6 * noise(vec2f(x * 0.8, u.time * 0.10)); let ray = noise(vec2f((x + bend) * 9.0, u.time * 0.35)) * 0.6 + 0.4 * noise(vec2f((x + bend) * 27.0, u.time * 0.8)); let where_ = smoothstep(0.42, 0.72, noise(vec2f(x * 0.55 + spin_ * 3.0, 3.0))); let tall = 0.020 + 0.060 * ray * (0.35 + 0.9 * band(fract(x * 0.12))) * (0.7 + 0.6 * u.level1.z); let v = h - 0.006; if (v > 0.0) { c += mix(vec3f(0.12, 0.95, 0.42), mix(vec3f(0.75, 0.20, 0.90), u.accent.rgb, 0.4), smoothstep(0.2, 1.1, v / tall)) * exp(-v / tall * 1.7) * smoothstep(0.0, 0.004, v) * (0.35 + 0.9 * ray) * where_ * dark * 0.80 * u.look.y; }
  }
  return c;
}
