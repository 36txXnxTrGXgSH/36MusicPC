// Années 80 : soleil rayé, néons, borne d'arcade, lasers.
fn scan(uv: vec2f) -> f32 { return 0.93 + 0.07 * sin(uv.y * u.size.y * 1.4); }

fn sunset(uv: vec2f) -> vec3f {
  let hz = 0.60; let p = vec2f((uv.x - 0.5) * ratio(), uv.y - hz); var c: vec3f;
  if (p.y < 0.0) {
    let h = clamp(-p.y / hz, 0.0, 1.0); c = mix(mix(u.accent.rgb, u.second.rgb, 0.15) * 0.75, u.back.rgb, pow(h, 0.55));
    let star = step(0.9965, hash(floor(uv * u.size / 2.0) * 0.37)) * h; c += star * (0.5 + 0.5 * sin(u.time * 3.0 + uv.x * 90.0));
    let q = p - vec2f(0.0, -0.20); let d = length(q); let rr = 0.215 + 0.012 * u.beat; let s = (q.y + rr) / (2.0 * rr);
    let cut = step(0.5, fract((q.y - u.time * 0.012) * 26.0)) + step(s, 0.42 + 0.12 * (1.0 - s)); let sun = smoothstep(rr + 0.002, rr - 0.002, d) * clamp(cut, 0.0, 1.0);
    c = mix(c, mix(vec3f(1.0, 0.92, 0.45), u.accent.rgb, smoothstep(0.1, 0.95, s)), sun); c += u.accent.rgb * exp(-max(d - rr, 0.0) * (9.0 - 5.0 * u.beat)) * 0.42;
    // Crête de montagnes : le spectre en dessine le contour.
    let x = abs(uv.x * 2.0 - 1.0); let ridge = (0.03 + 0.24 * band(1.0 - x) * smoothstep(0.02, 0.35, x)) * (0.65 + 0.7 * noise(vec2f(x * 34.0, 3.0)));
    let e = -p.y - ridge; c = mix(u.back.rgb * 0.7, c, smoothstep(-0.0015, 0.0015, e)); c += u.second.rgb * (exp(-abs(e) * 260.0) + 0.25 * exp(-abs(e) * 40.0));
    c += mix(u.accent.rgb, vec3f(1.0), 0.4) * exp(p.y * 70.0) * 0.5;
  } else {
    let z = 0.22 / (p.y + 0.012); let drive = u.time * 1.6; let g = vec2f(p.x * z * 2.6, z * 2.2 + drive);
    let w = vec2f(0.030, 0.045) * (0.6 + z * 0.55); let f = abs(fract(g) - 0.5); let near = exp(-z * 0.13);
    let l = max(smoothstep(0.5 - w.x, 0.5, f.x), smoothstep(0.5 - w.y, 0.5, f.y)); let row = band(clamp(fract(floor(g.y) * 0.137), 0.0, 1.0));
    c = u.back.rgb * 0.55 + mix(u.second.rgb, u.accent.rgb, clamp(z * 0.12, 0.0, 1.0)) * l * near * (0.55 + 1.1 * row + 0.5 * u.beat);
    c += u.accent.rgb * exp(-p.y * 16.0) * 0.45; c += mix(vec3f(1.0, 0.8, 0.4), u.accent.rgb, 0.5) * exp(-abs(p.x) * 5.0) * exp(-p.y * 3.0) * 0.28 * (0.6 + 0.4 * sin(p.y * 240.0 - u.time * 5.0));
  }
  return c * scan(uv);
}

fn tri(p: vec2f, r: f32) -> f32 {
  let k = 1.7320508; var q = vec2f(abs(p.x) - r, p.y + r / k); if (q.x + k * q.y > 0.0) { q = vec2f(q.x - k * q.y, -k * q.x - q.y) / 2.0; }
  q.x -= clamp(q.x, -2.0 * r, 0.0); return -length(q) * sign(q.y);
}
fn neon(uv: vec2f) -> vec3f {
  var p = centre(uv); p.y = -p.y - 0.03; let fog = fbm(p * 2.2 + vec2f(u.time * 0.08, -u.time * 0.05)); var c = u.back.rgb * (0.5 + fog) + u.second.rgb * fog * 0.10;
  for (var i = 0; i < 7; i++) {
    let k = f32(i); let z = fract(k / 7.0 - u.time * 0.045 - 0.03 * u.beat); let r = 0.10 + 0.95 * z * z; let q = rot(0.45 * sin(u.time * 0.11 + z * 2.0)) * p;
    let level = band(1.0 - z); let d = abs(tri(q, r)); let fade = smoothstep(0.0, 0.15, z) * smoothstep(1.0, 0.6, z); let col = tint(fract(k * 0.37 + 0.1));
    c += (mix(col, vec3f(1.0), 0.75) * exp(-d * 420.0) + col * exp(-d * 48.0) * 0.55 + col * exp(-d * 9.0) * 0.10) * fade * (0.35 + 1.25 * level);
  }
  // Sol mouillé : le bas reflète, brouillé.
  return film(c * 1.15) * scan(uv);
}

// Trois envahisseurs de 11 pixels sur 8, deux poses chacun.
fn sprite(kind: u32, pose: u32, at: vec2i) -> f32 {
  if (at.x < 0 || at.x > 10 || at.y < 0 || at.y > 7) { return 0.0; }
  var rows = array<u32, 48>(
    0x104u, 0x088u, 0x1fcu, 0x376u, 0x7ffu, 0x5fdu, 0x505u, 0x0d8u,  0x104u, 0x489u, 0x5fdu, 0x777u, 0x7ffu, 0x3feu, 0x104u, 0x202u,
    0x070u, 0x3feu, 0x7ffu, 0x673u, 0x7ffu, 0x0d8u, 0x1acu, 0x603u,  0x070u, 0x3feu, 0x7ffu, 0x673u, 0x7ffu, 0x18cu, 0x376u, 0x18cu,
    0x020u, 0x070u, 0x0f8u, 0x1acu, 0x1fcu, 0x050u, 0x0a8u, 0x154u,  0x020u, 0x070u, 0x0f8u, 0x1acu, 0x1fcu, 0x088u, 0x104u, 0x088u);
  return f32((rows[kind * 16u + pose * 8u + u32(at.y)] >> u32(10 - at.x)) & 1u);
}
fn arcade(uv: vec2f) -> vec3f {
  let px = vec2f(floor(ratio() * 150.0), 150.0); let id = vec2i(floor(uv * px)); let beats = i32(u.subject.w); var c = u.back.rgb * 0.35;
  let star = hash(vec2f(f32(id.x), f32((id.y + i32(u.time * 14.0)) % 150)) * 0.61); c += step(0.9975, star) * 0.6;
  let across = i32(px.x); let columns = (across - 30) / 17; let side = (across - columns * 17) / 2; let step_ = abs((beats % 16) - 8) - 4;
  let q = id - vec2i(side + step_ * 2, 14); let cell = vec2i(q.x / 17, q.y / 14);
  if (q.x >= 0 && q.y >= 0 && cell.x < columns && cell.y < 5) {
    let level = band(f32(cell.x) / f32(columns)); let kind = u32((cell.y + 1) / 2) % 3u; let hop = i32(level * 3.0);
    let on = sprite(kind, u32(beats % 2), vec2i(q.x % 17 - 3, q.y % 14 - 3 + hop)); c = mix(c, tint(f32(cell.y) / 4.0) * (0.55 + 0.9 * level), on);
  }
  let y = 144 - id.y; let bar = id.x / 6; let cb = (f32(bar) + 0.5) * 6.0 / px.x; let h = i32(band(cb) * 46.0);
  if (id.x % 6 < 5 && y >= 0 && y % 3 < 2) { if (y < h) { c = mix(u.second.rgb, u.accent.rgb, f32(y) / 46.0) * 1.1; } else if (abs(y - i32(peak(cb) * 46.0)) < 2) { c = vec3f(0.95); } }
  let shot = i32(px.x * (0.15 + 0.7 * hash(vec2f(f32(beats), 3.0)))); let sy = 100 - i32(u.shape.w * 220.0); if (abs(id.x - shot) < 1 && id.y > sy && id.y < sy + 7) { c = vec3f(1.0); }
  let f = abs(fract(uv * px) - 0.5); return c * (0.80 + 0.35 * smoothstep(0.5, 0.2, max(f.x, f.y))) * scan(uv);
}

fn lasers(uv: vec2f) -> vec3f {
  let p = centre(uv); let fog = 0.35 + 0.9 * fbm(p * vec2f(2.4, 3.4) + vec2f(u.time * 0.22, u.time * 0.05)); var c = u.back.rgb * (0.4 + 0.5 * fog);
  for (var s = 0; s < 3; s++) {
    let side = f32(s) - 1.0; let from_ = vec2f(side * 0.62 * ratio() * 0.8, 0.56); let q = p - from_; let r = length(q); let a = atan2(q.x, -q.y);
    let swing = -side * 0.55 + 0.35 * sin(u.time * (0.5 + 0.13 * f32(s)) + f32(s) * 2.0);
    for (var i = 0; i < 6; i++) {
      let k = f32(i) - 2.5; let open = 0.05 + 0.16 * u.level1.y; let d = abs(a - swing - k * open) * r; let level = band((f32(i) + 0.5 + 6.0 * f32(s)) / 18.0);
      c += tint(fract(f32(i) * 0.31 + f32(s) * 0.4)) * (exp(-d * 420.0) * 1.8 + exp(-d * 34.0) * 0.38) * fog * (0.18 + 1.5 * level) * smoothstep(1.7, 0.3, r);
    }
  }
  let floor_ = smoothstep(0.36, 0.5, p.y); c += tint(uv.x) * floor_ * 0.12 * (0.4 + u.beat); return film(c * 1.5);
}

@fragment fn fs(in: Out) -> @location(0) vec4f {
  let k = u.look.y; var c: vec3f;
  switch variant() {
    case 1: { c = neon(in.uv); }
    case 2: { c = arcade(in.uv); }
    case 3: { c = lasers(in.uv); }
    default: { c = sunset(in.uv); }
  }
  return dither(c * mix(1.0, k, 0.6) * vignette(in.uv, 0.38), in.uv);
}
