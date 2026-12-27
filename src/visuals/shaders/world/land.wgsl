// Monde : un relief qui se construit à l'horizon avec le son, puis défile sous la caméra.
const W: i32 = 192;
const D: i32 = 256;
const CELL: f32 = 0.55;
const BLOCK: i32 = 5;

fn sun() -> vec3f { let a = (luck(3.0) - 0.5) * 0.9; return normalize(vec3f(sin(a), 0.10 + 0.16 * luck(4.0), -cos(a))); }
fn sky(d: vec3f) -> vec3f {
  let s = sun(); let up = max(d.y, 0.0); let toward = max(dot(d, s), 0.0); let v = variant();
  let low = mix(u.second.rgb, u.accent.rgb, pow(toward, 3.0)); var c = mix(low * (0.45 + 0.35 * u.level1.x), u.back.rgb * 0.55 + u.second.rgb * 0.04, 1.0 - exp(-up * 5.5));
  c += mix(u.accent.rgb, vec3f(1.0, 0.86, 0.62), 0.6) * (smoothstep(0.99925, 0.99965, toward) * 9.0 + pow(toward, 420.0) * 1.6 + pow(toward, 28.0) * (0.20 + 0.25 * u.beat));
  let g = d.xz / (up + 0.12); let veil = fbm(g * 0.9 + seeded(5.0) + u.time * 0.01); c += low * smoothstep(0.48, 0.85, veil) * 0.35 * smoothstep(0.0, 0.10, up);
  let cell = floor(d * 190.0); let star = hash(cell.xy * 1.3 + cell.z * 7.1); c += step(0.9972, star) * smoothstep(0.08, 0.4, up) * (0.5 + 0.7 * u.level2[1].z);
  if (v == 2) { c = mix(c, u.back.rgb * 0.35, 0.45); } return c;
}

// Relief d'une rangée, calculé une seule fois : chaque octave pèse comme une bande du son.
fn raise(x: i32, r: i32) -> vec4f {
  let p = vec2f(f32(x - W / 2), f32(r)) * CELL; let part = u.walk.z; let rough = 0.8 + 0.5 * hash(vec2f(part * 3.0 + 1.0, u.track.x * 40.0)); let from_ = seeded(1.0);
  let b = band(clamp(abs(p.x) / 34.0, 0.0, 1.0)); let v = variant();
  if (v == 1) { var h = 0.0; var a = 1.0; var q = p * 0.045 + from_; for (var i = 0; i < 5; i++) { h += a * (noise(q) - 0.5); q = rot(0.6) * q * 2.1; a *= 0.48; } let calm = smoothstep(3.0, 13.0, abs(p.x)); return vec4f(mix(-2.4, (h - 0.10) * (13.0 + 8.0 * u.level1.x), calm), b, noise(p * 0.4 + from_), 0.0); }
  if (v == 2) { let k = vec2f(floor(f32(x) / f32(BLOCK)), floor(f32(r) / f32(BLOCK))); let h = hash(k + from_); let near = smoothstep(5.0, 20.0, abs(p.x)); return vec4f(0.6 + (1.5 + 13.0 * h * h * h) * (0.35 + 0.65 * near) * (0.6 + 0.8 * band(hash(k * 3.1))), b, hash(k * 1.7 + 3.0), h); }
  var h = 0.0; var a = 0.55; var q = p * 0.052 * rough + from_; var prev = 1.0;
  for (var i = 0; i < 6; i++) { var n = 1.0 - abs(noise(q) * 2.0 - 1.0); n *= n; h += n * a * prev * (0.60 + 0.70 * sub(i)); prev = n; q = rot(0.5) * q * 2.07; a *= 0.52; }
  let valley = smoothstep(2.5, 24.0, abs(p.x + 5.0 * sin(p.y * 0.035))); return vec4f(h * valley * (13.0 + 7.0 * b) + 0.35 * noise(p * 0.7), b, noise(p * 0.11 + from_), 0.0);
}
fn place_(x: i32, r: i32) -> u32 { return u32((((r % D) + D) % D) * W + clamp(x, 0, W - 1)); }
fn behind(d: vec3f) -> vec3f { return sky(d); }
@compute @workgroup_size(8, 8) fn advance(@builtin(global_invocation_id) g: vec3u) {
  let r0 = i32(u.ground.x); let r = r0 + i32(g.y); if (r < i32(u.ground.z) && u.ground.w < 0.5) { return; } made[place_(i32(g.x), r)] = raise(i32(g.x), r);
}

fn depth_(j: f32) -> f32 { return u.ground.y - j * CELL; }
// Houle : quatre trains de vagues, un par bande grave, plus une ride d'aigus.
fn swell(p: vec2f) -> f32 {
  let t = u.time; return (0.10 + 0.42 * sub(0)) * sin(p.x * 0.16 + p.y * 0.23 + t * 0.9) + (0.08 + 0.34 * sub(1)) * sin(p.x * -0.34 + p.y * 0.41 + t * 1.3) + (0.05 + 0.20 * sub(2)) * sin(p.x * 0.75 + p.y * 0.62 - t * 1.7) + (0.03 + 0.12 * sub(3)) * sin(p.x * -1.3 + p.y * 1.1 + t * 2.3);
}
fn ground_(x: i32, j: i32) -> f32 {
  let r0 = i32(u.ground.x); let c = cells[place_(x, r0 + j)]; if (variant() == 1) { let p = vec2f(f32(x - W / 2), f32(r0 + j)) * CELL; return max(c.x, swell(p) - 0.35); }
  return c.x * (1.0 + 0.07 * u.bass * sin(f32(j) * 0.09 - u.time * 2.4)) + 0.25 * c.y * u.level1.x;
}
@vertex fn vs3(@builtin(vertex_index) i: u32, @builtin(instance_index) k: u32) -> Point {
  let r0 = i32(u.ground.x);
  if (variant() == 2) {
    let bx = i32(k) % (W / BLOCK); let first = ((r0 + BLOCK - 1) / BLOCK) * BLOCK; let row = first + (i32(k) / (W / BLOCK)) * BLOCK; let s = box(i); let side = f32(BLOCK) * CELL;
    let at = vec2f((f32(bx * BLOCK - W / 2) + 2.5) * CELL, depth_(f32(row - r0) + 2.5)); let c = cells[place_(bx * BLOCK + 2, row + 2)]; if (row + 2 >= r0 + D) { return nothing(); }
    if (i >= 36u) { let q = corner(i) - 0.5; return point(vec3f(at.x + q.x * side, 0.0, at.y + q.y * side), vec3f(0.0, 1.0, 0.0), q * side, vec4f(0.0, 0.0, 0.0, 1.0), vec4f(0.0)); }
    if (abs(at.x) < 2.4) { return nothing(); }
    let live = band(fract(c.z * 5.0)); let h = c.x * (0.72 + 0.55 * live); let w = side * (0.62 + 0.12 * c.w); return point(vec3f(at.x + s.p.x * w, s.p.y * h, at.y + s.p.z * w), s.n, vec2f(s.uv.x, s.uv.y + 0.5), vec4f(h, live, c.z, 0.0), vec4f(s.p.y * h, w, 0.0, 0.0));
  }
  if (k > 0u || i >= u32((W - 1) * (D - 1) * 6)) { return nothing(); }
  let q = i32(i / 6u); let o = vec2i(corner(i)); let x = q % (W - 1) + o.x; let j = q / (W - 1) + o.y; let h = ground_(x, j); let c = cells[place_(x, r0 + j)];
  let n = normalize(vec3f(ground_(x - 1, j) - ground_(x + 1, j), 2.0 * CELL, ground_(x, j + 1) - ground_(x, j - 1)));
  let hollow = (ground_(x - 2, j) + ground_(x + 2, j) + ground_(x, max(j - 2, 0)) + ground_(x, j + 2)) * 0.25 - h; return point(vec3f(f32(x - W / 2) * CELL, h, depth_(f32(j))), n, vec2f(f32(x - W / 2), f32(r0 + j)) * CELL, vec4f(0.0), vec4f(c.x, c.y, c.z, hollow));
}

fn wave_ring(at: vec3f) -> f32 { let d = length(at.xz); return exp(-pow((d - u.shape.w * 70.0) * 0.22, 2.0)) * exp(-u.shape.w * 2.2); }
@fragment fn fs3(in: Point) -> @location(0) vec4f {
  let l = sun(); let light = mix(u.accent.rgb, vec3f(1.0, 0.9, 0.75), 0.6) * 4.5; var n = normalize(in.n); var c: vec3f; let ring = wave_ring(in.at); let v = variant();
  if (v == 2) {
    if (in.tone.w > 0.5) { let e = abs(abs(in.uv) - 1.375); let near = exp(-min(e.x, e.y) * 22.0); c = u.back.rgb * 0.10 + vivid(0.5 + in.at.x * 0.02) * near * (0.35 + 2.4 * ring + 0.4 * u.beat); let lane = smoothstep(0.10, 0.03, abs(in.at.x)) * step(0.5, fract((in.uv.y + 1.375) * 0.73)); c += u.accent.rgb * lane * 1.6; return vec4f(mist(c, in.at, 0.0135), 1.0); }
    let w = in.mix_.y; let e = min(0.5 - abs(in.uv.x), select(min(in.mix_.x, in.tone.x - in.mix_.x) / w, 0.5 - abs(in.uv.y - 0.5), abs(in.n.y) > 0.5)); let px = fwidth(e) + 0.004; let edge = 1.0 - smoothstep(0.012, 0.012 + px * 1.6, e); let col = vivid(in.tone.z);
    let floor_ = in.mix_.x * 2.2; let lit = step(in.mix_.x / in.tone.x, in.tone.y) * step(abs(in.n.y), 0.5); let rows = smoothstep(0.35, 0.5, abs(fract(floor_) - 0.5)) * lit; let win = step(0.5, hash(vec2f(floor(in.uv.x * 7.0) + in.tone.z * 90.0, floor(floor_)))) * step(0.22, abs(fract(in.uv.x * 7.0) - 0.5) * -1.0 + 0.5) * step(abs(in.n.y), 0.5);
    c = matter(in.at, n, u.back.rgb * 0.5 + 0.012, 0.2, 0.35, l, light * 0.25) + col * edge * (0.9 + 2.6 * in.tone.y + 2.0 * ring) + col * rows * 0.30 * (0.3 + in.tone.y) + mix(col, vec3f(1.0, 0.85, 0.6), 0.5) * win * lit * 0.55; return vec4f(mist(c, in.at, 0.0125), 1.0);
  }
  if (v == 1 && in.at.y > in.mix_.x + 0.02) {
    let q = in.uv; let e = 0.05; let t = u.time; let fine = 0.045 * (0.35 + 1.4 * u.level1.z) * exp(-length(in.at.xz) * 0.03);
    let dx = noise(q * 2.3 + vec2f(t * 0.8 + e, t * 0.5)) - noise(q * 2.3 + vec2f(t * 0.8 - e, t * 0.5)); let dz = noise(q * 2.3 + vec2f(t * 0.8, t * 0.5 + e)) - noise(q * 2.3 + vec2f(t * 0.8, t * 0.5 - e)); n = normalize(n + vec3f(dx, 0.0, dz) * fine * 60.0);
    let eye = normalize(u.eye.xyz - in.at); let f = 0.03 + 0.97 * pow(1.0 - max(dot(n, eye), 0.0), 5.0); var r = reflect(-eye, n); r.y = abs(r.y); let deep_ = mix(u.back.rgb * 0.35, u.second.rgb * 0.45, clamp(0.35 + in.at.y * 0.6, 0.0, 1.0));
    c = deep_ * (0.5 + 0.5 * n.y) + sky(normalize(r)) * f * 1.15 + light * 2.2 * pow(max(dot(normalize(r), l), 0.0), 260.0); let shore = exp(-max(in.at.y - in.mix_.x, 0.0) * 3.2) + smoothstep(0.55, 1.0, in.at.y + 0.35) * 0.4; c += mix(u.accent.rgb, vec3f(1.0), 0.6) * shore * smoothstep(0.35, 0.75, noise(q * 3.0 + t * 0.4)) * 0.55; c += u.accent.rgb * ring * 0.5;
    return vec4f(mist(c, in.at, 0.0115), 1.0);
  }
  let steep = 1.0 - n.y; let grain = noise(in.uv * 3.1) * 0.6 + noise(in.uv * 9.0) * 0.4; let h = in.at.y;
  let rock = mix(u.back.rgb * 1.2 + 0.03, u.second.rgb * 0.55, 0.35 + 0.4 * in.mix_.z) * (0.55 + 0.7 * grain); let grass = mix(u.second.rgb, u.back.rgb, 0.55) * (0.5 + 0.6 * grain); let snow = mix(vec3f(0.92, 0.95, 1.0), u.accent.rgb, 0.10);
  let line_ = select(7.0, 3.4, v == 1); let cap = smoothstep(line_, line_ + 2.5, h + grain * 2.0 - steep * 4.0) * smoothstep(0.62, 0.38, steep);
  var albedo = mix(grass, rock, smoothstep(0.18, 0.42, steep + 0.12 * grain)); if (v == 1) { albedo = mix(vec3f(0.62, 0.52, 0.38), albedo, smoothstep(0.2, 1.3, h + 0.4 * grain)); } albedo = mix(albedo, snow, cap);
  c = matter(in.at, n, albedo, 0.0, mix(0.85, 0.45, cap), l, light) * clamp(1.0 - in.mix_.w * 0.35, 0.35, 1.2);
  // Courbes de niveau, allumées par la bande qui a sculpté cette rangée.
  let level = h * 1.4; let f = abs(fract(level) - 0.5); let w = fwidth(level); let line = smoothstep(0.5 - w * 1.6, 0.5, f) * smoothstep(0.9, 0.3, w); c += vivid(in.mix_.y) * line * (0.05 + 1.5 * in.mix_.y * band(in.mix_.z) + 2.2 * ring) * (1.0 - 0.6 * cap); c += u.accent.rgb * ring * 0.22;
  return vec4f(mist(c, in.at, 0.0115), 1.0);
}
