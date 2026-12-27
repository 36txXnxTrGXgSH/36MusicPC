// Années 70 : cercles, rubans, spirale et papier peint aux tons chauds.
fn cream() -> vec3f { return mix(vec3f(0.96, 0.88, 0.72), u.accent.rgb, 0.10); }
// Quatre tons : fond, seconde, vive, crème.
fn warm(i: i32) -> vec3f {
  switch ((i % 4 + 4) % 4) { case 0: { return u.back.rgb; } case 1: { return u.second.rgb; } case 2: { return u.accent.rgb; } default: { return cream(); } }
}
fn paper(c: vec3f, uv: vec2f) -> vec3f { return c * (0.94 + 0.09 * noise(uv * u.size * 0.5) + 0.03 * noise(uv * 60.0)); }

fn rings(uv: vec2f) -> vec3f {
  let p = centre(uv); var c = u.back.rgb;
  let spots = array<vec3f, 5>(vec3f(-0.52, 0.10, 0.46), vec3f(0.50, -0.16, 0.50), vec3f(0.02, 0.38, 0.30), vec3f(-0.10, -0.40, 0.26), vec3f(0.86, 0.42, 0.28));
  for (var i = 0; i < 5; i++) {
    let s = spots[i]; let k = f32(i); let q = p - s.xy * vec2f(ratio() / 1.78, 1.0) - 0.02 * vec2f(sin(u.time * 0.3 + k), cos(u.time * 0.23 + k * 2.0)); let r = length(q); let size = s.z * (0.86 + 0.24 * sub(i));
    if (r > size) { continue; }
    let n = 7.0; let t = r / size * n; let ring = i32(floor(t)); let swell = band(f32(ring) / n); let edge = fract(t);
    c = warm(ring + i + 1); c = mix(c, warm(ring + i + 2), smoothstep(0.02, 0.0, edge - (0.10 + 0.75 * swell)) * step(edge, 0.10 + 0.75 * swell) * 0.9);
    c *= 0.90 + 0.10 * smoothstep(size, size - 0.03, r);
  }
  return paper(c, uv);
}

fn ribbons(uv: vec2f) -> vec3f {
  var p = centre(uv); let sway = 0.05 * sin(p.x * 3.0 + u.time * 0.5) * (0.6 + 1.4 * u.level1.y); p.y += sway; let n = 6.0; let w = 0.060 + 0.018 * u.bass;
  // Une descente, un quart de tour, puis une ligne droite.
  let q = p - vec2f(-0.42, -0.10); var t = 0.0; let mid = 0.34;
  if (q.x < 0.0) { t = q.y - mid + n * w * 0.5; t = select(t, 99.0, q.y < 0.0); let l = -q.x; if (q.y >= 0.0) { t = (q.y - mid) / w; } else { t = 99.0; } } else if (q.y > 0.0) { t = (length(q) - mid) / w; } else { t = (q.x - mid) / w; }
  let back = mix(cream(), u.accent.rgb, 0.12); var c = back; let s = t + n * 0.5;
  if (s >= 0.0 && s < n) {
    let i = i32(floor(s)); let f = fract(s); let level = band((f32(i) + 0.5) / n); let k = f32(i) / (n - 1.0); let col = mix(mix(u.accent.rgb, cream(), 0.25), mix(u.second.rgb, u.back.rgb, 0.35), k);
    let run = q.x + q.y; let flash = exp(-pow(fract(run * 0.35 - u.time * 0.25 + k * 0.4) - 0.5, 2.0) * 60.0); c = mix(back, col * (0.82 + 0.35 * level + 0.25 * flash * u.onset.y), smoothstep(0.0, 0.03, f) * smoothstep(1.0, 0.97, f) * 0.98 + 0.02);
  }
  let sun = p - vec2f(0.52, -0.22); let d = length(sun); let r = 0.17 + 0.02 * u.beat; c = mix(c, u.accent.rgb, smoothstep(r + 0.002, r - 0.002, d)); c = mix(c, back, step(d, r) * step(0.62, fract(sun.y * 22.0)) * step(0.0, sun.y));
  return paper(c, uv);
}

fn spiral(uv: vec2f) -> vec3f {
  let p = centre(uv); let r = length(p) + 0.0001; let a = atan2(p.y, p.x); let petals = 0.13 * sin(a * 8.0 + sin(u.time * 0.2) * 3.0) * (0.35 + u.level1.y);
  let s = a / TAU * 4.0 + log(r + petals * r) * 2.3 - u.time * 0.28 - 0.10 * u.beat; let i = i32(floor(s * 1.0)); let f = fract(s); let e = 0.004 / r;
  let level = band(clamp(r * 1.2, 0.0, 1.0)); var c = mix(warm(i), warm(i + 1), smoothstep(1.0 - e * 2.0 - 0.02, 1.0, f)); let rib = 0.18 + 0.34 * level;
  c = mix(c, warm(i + 2), smoothstep(rib + 0.02, rib, abs(f - 0.5)) * 0.85); let heart = 0.055 + 0.035 * u.bass; c = mix(c, cream(), smoothstep(heart + 0.003, heart - 0.003, r)); c = mix(c, u.accent.rgb, smoothstep(heart * 0.6 + 0.003, heart * 0.6 - 0.003, r));
  return paper(c, uv);
}

fn soft(p: vec2f, b: f32, r: f32) -> f32 { let q = abs(p) - b + r; return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - r; }
fn wallpaper(uv: vec2f) -> vec3f {
  let n = 4.0; var p = centre(uv) * n + vec2f(u.time * 0.10, u.time * 0.06); let row = floor(p.y); p.x += 0.5 * (row % 2.0); let id = floor(p); let q = fract(p) - 0.5;
  let which = i32(hash(id * 1.7) * 11.99); let lit = note(which); let level = band(fract(hash(id) * 3.0)); var c = u.back.rgb; let d0 = soft(q, 0.47, 0.20);
  let e = 0.006 * n / 4.0; c = mix(c, u.second.rgb, smoothstep(e, -e, d0)); let grow = 0.05 * lit;
  c = mix(c, u.accent.rgb, smoothstep(e, -e, soft(q, 0.35 + grow, 0.18))); c = mix(c, cream(), smoothstep(e, -e, soft(q, 0.23 + 0.09 * level, 0.15))); c = mix(c, warm(which), smoothstep(e, -e, length(q) - 0.06 - 0.12 * lit));
  return paper(c * (0.80 + 0.35 * lit), uv);
}

@fragment fn fs(in: Out) -> @location(0) vec4f {
  let k = u.look.y; var c: vec3f;
  switch variant() {
    case 1: { c = ribbons(in.uv); }
    case 2: { c = spiral(in.uv); }
    case 3: { c = wallpaper(in.uv); }
    default: { c = rings(in.uv); }
  }
  return dither(c * mix(1.0, k, 0.4) * vignette(in.uv, 0.28), in.uv);
}
