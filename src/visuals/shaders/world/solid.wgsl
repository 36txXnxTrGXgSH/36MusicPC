// Objet : une matière déformée par le spectre, posée sur un sol qui la reflète.
const LOW: f32 = -1.45;
fn sky(d: vec3f) -> vec3f {
  let a = atan2(d.z, d.x) + u.time * 0.05; var c = mix(u.back.rgb * 0.22, u.second.rgb * 0.30, smoothstep(-0.6, 0.9, d.y)); let key_ = normalize(vec3f(0.55, 0.65, 0.5)); let side = normalize(vec3f(-0.85, 0.15, 0.25));
  c += mix(u.accent.rgb, vec3f(1.0), 0.7) * smoothstep(0.86, 0.93, dot(d, key_)) * 3.2; c += u.accent.rgb * smoothstep(0.78, 0.95, dot(d, side)) * (0.7 + 1.4 * u.level1.y); c += u.second.rgb * smoothstep(0.75, 0.98, dot(d, vec3f(0.75, 0.05, -0.65))) * (0.8 + u.level1.x);
  let strip = smoothstep(0.93, 1.0, sin(a * 6.0)) * exp(-pow((d.y - 0.25) * 3.0, 2.0)); return c + mix(u.accent.rgb, vec3f(1.0), 0.5) * strip * 0.8;
}
fn behind(d: vec3f) -> vec3f {
  let spot = pow(max(dot(d, normalize(vec3f(u.ahead.x, 0.02, u.ahead.z))), 0.0), 5.0); let low = smoothstep(0.02, -0.25, d.y);
  let c = mix(u.back.rgb * 0.25, mix(u.back.rgb, u.second.rgb, 0.45) * (0.45 + 0.35 * u.level1.x), spot) * (1.0 - 0.72 * low); return c + mix(u.second.rgb, u.accent.rgb, 0.5) * exp(-abs(d.y + 0.10) * 26.0) * 0.14 * (0.5 + u.beat);
}
@compute @workgroup_size(16, 8) fn advance(@builtin(global_invocation_id) g: vec3u) { keep(g); }

// Mailles en tour et en hauteur ; l'image réduite n'en montrerait pas davantage.
fn mesh() -> vec2i { return select(vec2i(288, 144), vec2i(160, 80), u.shape.z < 0.7); }
// Point de la surface pour (tour, hauteur), entre 0 et 1.
fn form(s: vec2f) -> vec3f {
  let v = variant(); let t = u.time;
  if (v == 1) {
    // Disque : chaque sillon garde un instant du son.
    let r = 0.06 + 1.62 * s.y; let groove = smoothstep(0.50, 0.56, r) * smoothstep(1.66, 1.60, r); let e = abs(fract(s.x * 2.0) * 2.0 - 1.0); let h = past((1.62 - r) * 70.0, 0.02 + 0.9 * e); let a = s.x * TAU; let edge = 0.03 * smoothstep(1.68, 1.64, r);
    return vec3f(cos(a) * r, 0.05 + edge + groove * 0.20 * h * h, sin(a) * r);
  }
  if (v == 2) {
    // Nœud : ses tours viennent du morceau, son épaisseur du spectre.
    let k = i32(luck(20.0) * 3.99); let p = select(2.0, 3.0, k > 1); let q = select(3.0, 5.0, k == 1) + select(0.0, 1.0, k > 1) + select(0.0, 1.0, k == 3); let a = s.x * TAU; let c0 = knot(a, p, q); let c1 = knot(a + 0.01, p, q); let along = normalize(c1 - c0); let n0 = normalize(cross(along, vec3f(0.31, 0.92, 0.21))); let b0 = cross(along, n0);
    let level = loopband(s.x * 3.0); let fat = 0.115 + 0.20 * level * level + 0.02 * u.beat; let w = s.y * TAU; let ridge = 1.0 + 0.12 * u.onset.w * sin(w * 6.0 + a * 24.0 - t * 2.0); return c0 + (n0 * cos(w) + b0 * sin(w)) * fat * ridge;
  }
  let a = s.x * TAU; let b = s.y * 3.14159; let d = vec3f(sin(b) * cos(a), cos(b), sin(b) * sin(a)); let e = abs(d.y); let level = band(0.04 + 0.85 * e); let bright = u.onset.w; let freq = 1.6 + 4.2 * bright;
  let lump = noise3(d * freq + vec3f(0.0, 0.0, t * 0.55) + luck(2.0) * 50.0) - 0.5; let spike = pow(noise3(d * freq * 2.6 + vec3f(t * 0.4, 3.0, 0.0)), 3.0); return d * (0.92 + 0.10 * u.bass + lump * (0.28 + 0.75 * u.level1.x) + spike * (0.20 + 1.3 * level) * (0.3 + bright));
}
fn knot(a: f32, p: f32, q: f32) -> vec3f { let r = 1.02 + 0.40 * cos(q * a); return vec3f(r * cos(p * a), 0.52 * sin(q * a), r * sin(p * a)); }
fn pose(p: vec3f) -> vec3f {
  let v = variant(); let t = u.time; if (v == 1) { let q = rot(-t * 1.6) * p.xz; let tilt = rot(0.10 * sin(t * 0.3)); let y = tilt * vec2f(q.x, p.y - 0.35); return vec3f(y.x, y.y, q.y); }
  let q = rot(t * 0.23) * p.xz; let y = rot(0.25 * sin(t * 0.21)) * vec2f(p.y, q.y); return vec3f(q.x, y.x + 0.06 * sin(t * 0.8) + 0.10, y.y);
}
@vertex fn vs3(@builtin(vertex_index) i: u32, @builtin(instance_index) k: u32) -> Point {
  // La seconde instance est l'objet retourné sous le sol : un reflet au prix d'un dessin.
  let m = mesh(); if (i >= u32(m.x * m.y * 6)) { return nothing(); }
  let c = i32(i / 6u); let o = corner(i); let g = vec2f(f32(c % m.x), f32(c / m.x)) + o; let s = g / vec2f(m); let e = 0.0022; let p = pose(form(s)); let y0 = clamp(s.y, e * 2.0, 1.0 - e * 2.0);
  let q = pose(form(vec2f(s.x, y0))); let du = pose(form(vec2f(s.x + e, y0))) - q; let dv = pose(form(vec2f(s.x, y0 + e))) - q; var n = normalize(cross(dv, du) + vec3f(1e-9)); if (variant() == 1 && n.y < 0.0) { n = -n; } var at = p;
  if (k == 1u) { at.y = 2.0 * LOW - at.y; n.y = -n.y; }
  return point(at, n, s, vec4f(f32(k), 0.0, 0.0, 0.0), vec4f(length(form(s)), p.y, 0.0, 0.0));
}
@fragment fn fs3(in: Point) -> @location(0) vec4f {
  let l = normalize(vec3f(0.55, 0.65, 0.5)); let light = mix(u.accent.rgb, vec3f(1.0), 0.7) * 3.5; let k = in.tone.x; let v = variant(); let eye = normalize(u.eye.xyz - in.at);
  var n = normalize(in.n); if (dot(n, eye) < 0.0 && v != 1) { n = -n; } var c: vec3f;
  if (v == 1) {
    let r = 0.06 + 1.62 * in.uv.y; let a = in.uv.x; let label = smoothstep(0.52, 0.51, r); let e = abs(fract(a * 2.0) * 2.0 - 1.0); let h = past((1.62 - r) * 70.0, 0.02 + 0.9 * e); let fine = 0.5 + 0.5 * sin(r * 420.0); let t = normalize(vec3f(-in.at.z, 0.0, in.at.x)); let hv = normalize(eye + l); let sheen = pow(max(1.0 - pow(dot(t, hv), 2.0), 0.0), 24.0);
    let black = matter(in.at, n, vec3f(0.018) + u.back.rgb * 0.05, 0.1, 0.30, l, light) + (vec3f(0.35) + vivid(r) * 0.5) * sheen * (0.16 + 0.22 * fine) + vivid(h) * smoothstep(0.50, 1.0, h) * (0.35 + 0.65 * fine); let part = floor(a * 12.0); let lit = note(i32(part)); let paper_ = matter(in.at, n, mix(u.accent.rgb, u.second.rgb, step(0.34, r)) * 0.8, 0.0, 0.6, l, light) * (0.6 + 0.4 * smoothstep(0.02, 0.0, abs(r - 0.43) - 0.008)) + u.accent.rgb * lit * smoothstep(0.03, 0.02, abs(r - 0.43)) * 1.8;
    c = mix(black, paper_, label); if (r < 0.085) { c = vec3f(0.02); }
  } else if (v == 2) {
    let part = i32(floor(in.uv.x * 12.0)); let lit = note(part); let col = mix(vivid(fract(in.uv.x * 3.0)), hue(fract(keyhue() + f32(part) / 12.0)), 0.25); c = matter(in.at, n, mix(col, vec3f(0.9), 0.15), 0.9, 0.20 + 0.25 * u.track.w, l, light) + col * lit * lit * (0.25 + 1.5 * pow(1.0 - max(dot(n, eye), 0.0), 2.0));
  } else {
    let r = in.mix_.x; let hot = smoothstep(1.0, 1.75, r); let col = vivid(hot); let rim = pow(1.0 - max(dot(n, eye), 0.0), 3.0); c = matter(in.at, n, mix(col, vec3f(0.85), 0.12), 0.75, mix(0.38, 0.14, u.onset.w), l, light) + col * hot * 1.6 + u.accent.rgb * rim * (0.35 + 1.2 * u.beat);
  }
  if (k > 0.5) { let sink = exp(-(LOW - in.at.y) * 1.1); c *= 0.34 * sink; if (in.at.y > LOW) { discard; } }
  return vec4f(c, 1.0);
}
