// Nuée : jusqu'à 160 000 grains, déplacés et dessinés par la carte graphique.
const GRAINS: u32 = 160000u;
fn sky(d: vec3f) -> vec3f {
  var c = u.back.rgb * (0.22 + 0.25 * smoothstep(-0.4, 0.8, d.y)) + u.second.rgb * 0.05 * fbm(d.xz * 2.2 + vec2f(d.y * 2.0, -d.y) + u.time * 0.02) * (0.5 + u.level1.x); if (variant() == 2) { let q = d.xz * 1.5 + vec2f(d.y * 1.9, -d.y * 1.1); let milk = fbm(q * 1.6 + seeded(9.0)); let arm = exp(-pow(d.y * 1.7 + 0.5 * d.x, 2.0) * 5.0); return c * 0.6 + vivid(milk) * pow(milk, 3.0) * arm * (0.55 + 0.7 * u.level1.x); }
  if (variant() != 0) { return c; }
  // Pluie : un sol mouillé, creusé de ronds.
  c += u.second.rgb * 0.10 * exp(-abs(d.y) * 5.0); if (d.y > -0.004) { return c; } let t = -u.eye.y / d.y; let p = u.eye.xz + d.xz * t; var n = vec2f(0.0);
  for (var k = 0; k < 2; k++) { let q = p * (0.8 + 0.5 * f32(k)) + f32(k) * 5.3; let id = floor(q); let h = hash(id * 1.3 + f32(k) * 9.0); let beat_ = u.time * (0.8 + 0.7 * h) + h * 9.0; let r = length(fract(q) - 0.5); let age = fract(beat_); let w = sin((r - age * 0.5) * 55.0) * exp(-abs(r - age * 0.5) * 22.0) * (1.0 - age) * step(hash(id + floor(beat_)), 0.25 + 0.75 * u.level1.z); n += normalize(fract(q) - 0.5 + 1e-4) * w; }
  let up = normalize(vec3f(n.x * 0.5, 1.0, n.y * 0.5)); let r = reflect(d, up); let lamp = vivid(0.5 + 0.5 * sin(p.x * 0.4)) * exp(-pow(r.x * 2.0 + 0.4 * sin(u.time * 0.2), 2.0) * 4.0) * exp(-abs(r.y - 0.22) * 7.0) * (0.30 + 1.1 * u.level1.x);
  return mix(c, u.back.rgb * 0.10 + lamp + mix(u.accent.rgb, vec3f(1.0), 0.4) * length(n) * 0.35, exp(-t * 0.03));
}

fn rnd(i: u32, k: u32) -> f32 { var h = i * 1597334677u ^ (k + 1u) * 3812015801u; h = (h ^ (h >> 16u)) * 2246822519u; h = (h ^ (h >> 13u)) * 3266489917u; return f32(h ^ (h >> 16u)) / 4294967295.0; }
fn ball(i: u32, k: u32) -> vec3f { let z = rnd(i, k) * 2.0 - 1.0; let a = rnd(i, k + 1u) * TAU; let r = sqrt(max(1.0 - z * z, 0.0)); return vec3f(r * cos(a), z, r * sin(a)); }
// Champ sans source ni puits : les grains y tournent sans jamais s'entasser.
fn curl(p: vec3f) -> vec3f {
  let q = p + luck(6.0) * 30.0; return vec3f(sin(q.y * 1.3 + u.time * 0.21) + cos(q.z * 1.1 - u.time * 0.13), sin(q.z * 1.2 + u.time * 0.17) + cos(q.x * 1.4 + u.time * 0.11), sin(q.x * 1.1 - u.time * 0.19) + cos(q.y * 1.5 + u.time * 0.15))
       + 0.5 * vec3f(sin(q.y * 3.1 + q.z), sin(q.z * 2.9 + q.x), sin(q.x * 3.3 + q.y));
}
fn home(i: u32) -> vec3f {
  // Constellations : une boule de douze figures, une par note.
  let fig = i % 12u; let a = f32(fig) / 12.0 * TAU; let centre_ = vec3f(cos(a) * 7.0, 2.6 * sin(f32(fig) * 2.4 + luck(8.0) * 6.0), sin(a) * 7.0); if (i < 12u * 24u) { let s = i / 12u; return centre_ + ball(fig * 97u + s + u32(luck(7.0) * 5000.0), 3u) * vec3f(2.6, 3.0, 2.6) * (0.35 + 0.65 * rnd(i, 9u)); }
  return ball(i, 3u) * (5.0 + 26.0 * pow(rnd(i, 5u), 0.6));
}

// Deux cases par grain : position et vie, vitesse et teinte.
fn behind(d: vec3f) -> vec3f { return sky(d); }
@compute @workgroup_size(64) fn advance(@builtin(global_invocation_id) g: vec3u) {
  let i = g.x; if (i >= GRAINS) { return; } var p = made[i * 2u]; var s = made[i * 2u + 1u]; let v = variant(); let dt = min(u.go.y, 0.05); let fresh = u.ground.w > 0.5; let turn = u32(u.ground.x) + i * 7u; let push = u.go.z / 120.0;
  if (v == 0) {
    if (fresh || p.y < 0.0) { p = vec4f((rnd(turn, 1u) - 0.5) * 34.0, select(13.0, rnd(i, 4u) * 13.0, fresh), (rnd(turn, 2u) - 0.5) * 34.0, rnd(i, 6u)); s = vec4f(0.0, -9.0 - 5.0 * rnd(i, 7u), 0.0, rnd(i, 8u)); }
    let gust = vec3f(sin(u.time * 0.31) * 2.5 + 3.5 * u.beat * sin(p.z * 0.3), 0.0, 1.5 * cos(u.time * 0.23)); s = vec4f(mix(s.xyz, vec3f(gust.x, -(7.0 + 7.0 * p.w) * (0.55 + 0.75 * push * 0.8), gust.z), min(dt * 2.5, 1.0)), s.w); p = vec4f(p.xyz + s.xyz * dt, p.w);
  } else if (v == 1) {
    // Explosion : à chaque attaque, une part des grains éteints repart d'un nouveau point.
    let due = u.shape.w < dt * 1.5 || u.onset.x > 0.92; let burst = u32(u.subject.w); if (fresh) { p = vec4f(ball(i, 1u) * 5.0, rnd(i, 2u) * 0.4); s = vec4f(0.0, 0.0, 0.0, rnd(i, 3u)); }
    if (p.w <= 0.0 && due && rnd(turn, 4u) < 0.10 + 0.34 * u.level1.x) { let c = ball(burst * 3u + (i % 2u), 11u) * vec3f(6.5, 2.6, 4.0) + vec3f(0.0, 1.2, 0.0); let shell = mix(1.0, pow(rnd(i, 5u), 0.4), 0.5); let b = u.bands[(i % 64u) / 4u][i % 4u]; p = vec4f(c, 0.8 + 1.5 * rnd(turn, 6u)); s = vec4f(ball(turn, 7u) * shell * (4.0 + 7.0 * b + 5.0 * u.bass), f32(i % 64u) / 64.0); }
    s = vec4f((s.xyz + (curl(p.xyz * 0.5) * 0.9 + vec3f(0.0, -2.3, 0.0)) * dt) * exp(-dt * 1.35), s.w); p = vec4f(p.xyz + s.xyz * dt, p.w - dt * 0.75);
  } else if (v == 2) {
    let h = home(i); if (fresh) { p = vec4f(h * 0.2, rnd(i, 6u)); s = vec4f(0.0, 0.0, 0.0, rnd(i, 8u)); } let r = h + curl(h * 0.25) * 0.10; s = vec4f((s.xyz + (r - p.xyz) * dt * 5.0 + normalize(p.xyz + 1e-4) * u.onset.x * u.onset.x * dt * 5.0) * exp(-dt * 3.0), s.w); p = vec4f(p.xyz + s.xyz * dt, p.w);
  } else {
    if (fresh || p.w <= 0.0 || length(p.xyz) > 11.0) { let a = rnd(turn, 1u) * TAU; let r = 2.2 + 3.6 * sqrt(rnd(turn, 2u)); p = vec4f(cos(a) * r, (rnd(turn, 3u) - 0.5) * 2.4, sin(a) * r, 2.0 + 7.0 * rnd(turn, 4u)); s = vec4f(0.0, 0.0, 0.0, rnd(i, 8u)); }
    let q = p.xyz; let spin = vec3f(-q.z, 0.0, q.x) / (1.0 + 0.25 * dot(q.xz, q.xz)) * 2.4; let want = (curl(q * (0.42 + 0.30 * u.onset.w)) * (0.5 + 1.1 * u.level1.y) + spin + normalize(q + 1e-4) * (2.4 * u.onset.x * u.onset.x - 0.25 * length(q) * 0.4)) * (0.5 + 0.7 * push); s = vec4f(mix(s.xyz, want, min(dt * 3.0, 1.0)), s.w); p = vec4f(q + s.xyz * dt, p.w - dt);
  }
  made[i * 2u] = p; made[i * 2u + 1u] = s;
}

// Un grain est un trait orienté selon sa vitesse, au moins aussi large qu'un pixel.
fn streak(i: u32, a: vec3f, b: vec3f, wide_: f32, tone: vec4f) -> Point {
  let c = corner(i); let ca = u.view * vec4f(a, 1.0); let cb = u.view * vec4f(b, 1.0); if (ca.w < 0.15 || cb.w < 0.15) { return nothing(); } let sa = ca.xy / ca.w * vec2f(ratio(), 1.0); let sb = cb.xy / cb.w * vec2f(ratio(), 1.0); var along = sb - sa; let l = length(along); along = select(vec2f(1.0, 0.0), along / max(l, 1e-6), l > 1e-5); let side = vec2f(-along.y, along.x);
  let least = 1.5 / u.size.y; let true_ = wide_ / ca.w; let w = max(true_, least); let dim = min(true_ / least, 1.0); let base = mix(sa, sb, c.x) + along * (c.x * 2.0 - 1.0) * w + side * (c.y * 2.0 - 1.0) * w; let clip = select(ca, cb, c.x > 0.5); var o = point(a, vec3f(0.0, 1.0, 0.0), vec2f((c.x * 2.0 - 1.0) * (l * 0.5 + w) / w, c.y * 2.0 - 1.0), tone, vec4f(l * 0.5 / w, dim, 0.0, 0.0)); o.clip = vec4f(base / vec2f(ratio(), 1.0) * clip.w, clip.zw); return o;
}
@vertex fn vs3(@builtin(vertex_index) i: u32, @builtin(instance_index) k: u32) -> Point {
  let p = cells[k * 2u]; let s = cells[k * 2u + 1u]; let v = variant();
  if (v == 0) { let c = vivid(s.w); return streak(i, p.xyz, p.xyz - s.xyz * 0.030, 0.005, vec4f(c, 0.20 + 0.80 * pow(band(p.w), 2.0))); }
  if (v == 1) { if (p.w <= 0.0) { return nothing(); } let c = mix(vivid(fract(s.w * 0.5 + 0.5 * rnd(k % 2u + u32(u.subject.w) / 2u, 40u))), vec3f(1.0), 0.45 * smoothstep(1.5, 2.3, p.w)); let glitter = 0.55 + 0.45 * sin(p.w * 40.0 + s.w * 90.0); return streak(i, p.xyz, p.xyz - s.xyz * 0.045, 0.007 + 0.006 * band(s.w), vec4f(c, smoothstep(0.0, 0.9, p.w) * 0.72 * mix(1.0, glitter, smoothstep(1.2, 0.5, p.w)))); }
  if (v == 2) {
    // Les étoiles d'une même figure se relient quand sa note sonne.
    let figs = 12u * 24u; if (k < figs) { let lit = note(i32(k % 12u)); let c = mix(hue(fract(keyhue() + f32(k % 12u) / 12.0)), u.accent.rgb, 0.55); return streak(i, p.xyz, p.xyz, 0.055 + 0.075 * lit, vec4f(mix(c, vec3f(1.0), 0.4), 0.9 + 3.0 * lit)); }
    if (k < figs * 2u) { let j = k - figs; let n = j / 12u; let a = cells[j * 2u]; var best = 1e9; var to_ = a.xyz; for (var m = 0u; m < 24u; m++) { if (m <= n) { continue; } let q = cells[(m * 12u + j % 12u) * 2u].xyz; let d = distance(q, a.xyz); if (d < best) { best = d; to_ = q; } } let lit = note(i32(j % 12u)); return streak(i, a.xyz, to_, 0.010 + 0.012 * lit, vec4f(vivid(f32(j % 12u) / 11.0), 0.16 + 1.5 * lit * lit)); }
    let blink = 0.35 + 0.65 * pow(0.5 + 0.5 * sin(u.time * (0.8 + 2.0 * s.w) + p.w * 60.0), 3.0); return streak(i, p.xyz, p.xyz, 0.010 + 0.028 * pow(p.w, 6.0), vec4f(mix(vivid(s.w), vec3f(1.0), 0.45), blink * (0.45 + 1.6 * band(s.w))));
  }
  let speed = length(s.xyz); let c = vivid(smoothstep(0.7, 3.6, speed)); return streak(i, p.xyz, p.xyz - s.xyz * 0.07, 0.007, vec4f(c, (0.16 + 0.50 * band(s.w)) * smoothstep(0.0, 1.0, p.w)));
}
@fragment fn fs3(in: Point) -> @location(0) vec4f {
  let x = max(abs(in.uv.x) - in.mix_.x, 0.0); let d = length(vec2f(x, in.uv.y)); let a = exp(-d * d * 3.2) - 0.04; if (a <= 0.0) { discard; } return vec4f(in.tone.rgb * a * in.tone.w * in.mix_.y, 0.0);
}
