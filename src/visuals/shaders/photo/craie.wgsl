// « Contours à la craie » : un trait blanc redessiné huit fois par seconde suit le sujet, et des
// gribouillis surgissent sur les coups pendant quelques poses.
fn chalk(d: f32, w: f32, p: vec2f, s: f32) -> f32 { let g = noise(p * 210.0 + s * 11.0) * 0.6 + noise(p * 90.0 + s * 3.0) * 0.4; return smoothstep(w, w * 0.25, d + (g - 0.45) * w * 1.3); }
fn doodle(q: vec2f, k: i32, grown: f32) -> f32 {
  let r = length(q); if (r > 1.5) { return 9.0; }
  switch k {
    case 0: { var d = 9.0; for (var i = 0; i < 5; i++) { if (f32(i) / 5.0 > grown) { break; } let a = f32(i) * 4.0 * 3.14159 / 5.0 + 1.5708; let b = f32(i + 1) * 4.0 * 3.14159 / 5.0 + 1.5708; d = min(d, seg(q, vec2f(cos(a), sin(a)) * 0.9, vec2f(cos(b), sin(b)) * 0.9)); } return d; }
    case 1: { var d = seg(q, vec2f(0.25, 1.0), vec2f(-0.35, 0.05)); if (grown > 0.4) { d = min(d, seg(q, vec2f(-0.35, 0.05), vec2f(0.30, 0.10))); } if (grown > 0.7) { d = min(d, seg(q, vec2f(0.30, 0.10), vec2f(-0.20, -1.0))); } return d; }
    case 2: { let m = vec2f(abs(q.x), q.y); let a = atan2(m.x, -m.y) / 3.14159; if (a > grown) { return 9.0; } return min(max(abs(length(m - vec2f(0.38, 0.30)) - 0.42), -(m.y - 0.10 + 0.8 * (m.x - 0.38)) * 0.7), max(seg(m, vec2f(0.76, 0.12), vec2f(0.0, -0.85)), m.y - 0.16)); }
    case 3: { var d = 9.0; let x = array<vec2f, 7>(vec2f(-0.9, -0.55), vec2f(-0.95, 0.45), vec2f(-0.45, -0.05), vec2f(0.0, 0.70), vec2f(0.45, -0.05), vec2f(0.95, 0.45), vec2f(0.9, -0.55)); for (var i = 0; i < 6; i++) { if (f32(i) / 6.0 > grown) { break; } d = min(d, seg(q, x[i], x[i + 1])); } return min(d, select(9.0, seg(q, x[6], x[0]), grown > 0.9)); }
    case 4: { let a = atan2(q.y, q.x) / TAU + 0.5; let turn_ = r * 3.0 - a; let i = round(turn_); return select(9.0, abs(turn_ - i) / 3.0, (i + a) / 3.0 < grown && i >= 0.0); }
    default: { return min(select(9.0, seg(q, vec2f(-0.55, 0.55), vec2f(0.55, -0.55)), grown > 0.1), select(9.0, seg(q, vec2f(0.55, 0.55), vec2f(-0.55, -0.55)), grown > 0.5)); }
  }
}
fn effect(v: View) -> vec3f {
  let t = since(); let n = u.eye.x; let f = min(v.force, 1.3); let first = u.eye.w < 0.5; let s3 = floor(u.time * 8.0); let p = vec2f(v.uv.x - 0.5, 0.5 - v.uv.y) * vec2f(ratio(), 1.0); let wob = boil(p, s3); let uv = v.uv + jolt(t, 9.0) * 0.012 * f * select(1.0, 0.0, first);
  let hit_ = select(exp(-t * 2.2), 0.0, first); var c = shot(v, uv); let wash = mix(tint(0.9), hue(fract(n * 0.381 + 0.45)), 0.5);
  // Sur le coup, une teinte vive lave l'image.
  c = mix(c, luma(c) * wash * 1.35 + c * 0.25, hit_ * 0.62 * f); let g = place(uv + wob * 0.006 / vec2f(ratio(), 1.0), u.photo.x, v.zoom, v.shift); let e = contour(g); let white = vec3f(0.97, 0.96, 0.92); let own = u.subject.z;
  // Deux traits autour du sujet : l'un colle, l'autre s'écarte sur les basses.
  let far_ = 0.012 + 0.016 * u.bass * f + 0.020 * hit_; let bit = noise(vec2f(turn(e) * 60.0, s3)); let one = chalk(abs(e.x - 0.003), 0.0030 + 0.0016 * bit, p, s3); let two = chalk(abs(e.x - far_ - 0.006 * wob.x), 0.0022, p, s3 + 9.0) * step(0.28, noise(vec2f(turn(e) * 24.0 + 7.0, floor(s3 * 0.5)))); c = mix(c, white, one * own * 0.95); c = mix(c, mix(wash, white, 0.35), two * own * 0.90);
  // Les traits de l'image, à la craie, le temps du coup.
  let lines = smoothstep(0.10, 0.22, edges(g, 1.2)) * smoothstep(0.30, 0.55, noise(p * 160.0 + s3)); c = mix(c, white, lines * (hit_ * 0.95 + 0.16 * u.beat * f + 0.55 * (1.0 - own)));
  // Gribouillis autour du sujet : ils se tracent en trois poses et tiennent jusqu'au prochain coup.
  if (!first) {
    let mid = (heart() - 0.5) * vec2f(1.0, -1.0) * vec2f(min(u.photo.x, ratio()), 1.0) * step(0.5, own); let left = slip(1.9, 1.5, t); for (var i = 0; i < 6; i++) {
      let j = f32(i); let h = hash2(vec2f(n + 1.0, j * 3.0 + 1.0)); let a = (j + 0.5 * h.x) / 6.0 * TAU + n; var at = mid + vec2f(cos(a) * ratio() * 0.36, sin(a) * 0.34); at = clamp(at, vec2f(-ratio() * 0.44, -0.40), vec2f(ratio() * 0.44, 0.40)); let size = (0.035 + 0.040 * h.y) * (1.0 + 0.12 * u.beat * f); let age = posed(3.0, t - 0.05 * j); if (age <= 0.0) { continue; } let q = rot((h.x - 0.5) * 0.9 + 0.10 * wob.x) * (p - at) / size + wob * 0.10; if (dot(q, q) > 2.4) { continue; }
      let d = doodle(q, i32(h.x * 5.99), min(age * 5.0, 1.0)) * size; c = mix(c, vec3f(0.02), chalk(d, 0.0075, p, s3) * left * 0.35); c = mix(c, select(white, mix(wash, white, 0.25), i % 2 == 1), chalk(d, 0.0046, p, s3) * left);
    }
  }
  return c;
}
