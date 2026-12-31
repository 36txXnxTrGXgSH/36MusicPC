// Bulle de bande dessinée : une explosion en pointes, des trames et des lettres épaisses en bataille.
fn decor(uv: vec2f) -> vec3f {
  // Des rayons à l'encre partent du mot.
  let q = (uv - w.place.xy) * vec2f(ratio(), 1.0); let a = (atan2(q.y, q.x) / TAU + 0.5) * 48.0; let ray = step(0.45, hash(vec2f(floor(a), 6.0))) * smoothstep(0.0, 0.10, 0.5 - abs(fract(a) - 0.5) - 0.28 * (1.0 - smoothstep(0.25, 0.95, length(q)))); return paper(uv) * mix(1.0, 0.70, ray);
}
fn ground() -> f32 { return 9.0; }
fn pose(i: i32) -> vec4f { let h = fate(f32(i) * 3.0) - 0.5; let k = kick(6.0); let x = (f32(i) + 0.5) / w.size.x - 0.5; return vec4f(0.0, 0.10 * h - 0.10 * (1.0 - 4.0 * x * x), 0.20 * h + 0.20 * x + 0.10 * k * h, 1.02 + 0.16 * abs(h) + 0.12 * k); }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(5.0); let half_ = vec2f(w.size.z * 0.5 + 0.55, w.size.w * 0.5 + 0.50) * (1.0 + 0.10 * k); let e = p / half_; let a = atan2(e.y, e.x) / TAU; let n = 17.0; let id = floor(a * n + 0.5); let saw = abs(fract(a * n + 0.5) - 0.5) * 2.0;
  let tip = 0.92 + 0.34 * hash(vec2f(id + 40.0, w.life.z)) + 0.10 * k * hash(vec2f(id, hit())); let edge = mix(tip, 0.80, saw); let r = length(e); let s = min(half_.x, half_.y); let b = (r - edge) * s * 0.75;
  let q = rot(0.6) * p * 13.0; let cell_ = length(fract(q) - 0.5); let dots = smoothstep(0.08, -0.08, cell_ - 0.42 * smoothstep(0.35, 1.0, r)); let sun = mix(vec3f(1.0, 0.90, 0.16), one(), 0.10);
  var o = vec4f(0.0, 0.0, 0.0, 0.42 * ink((length((p - vec2f(0.10, 0.13)) / half_) - edge) * s * 0.75 - 0.06)); o = upon(paint(vec3f(0.02), ink(b - 0.080)), o); o = upon(paint(vec3f(1.0), ink(b - 0.045)), o); o = upon(paint(mix(sun, mix(vec3f(1.0, 0.45, 0.05), two(), 0.35), dots), ink(b)), o);
  // L'épaisseur des lettres, dessinée d'un trait plein vers le bas à droite.
  let h = word(p); var deep = h.d; for (var j = 1; j < 5; j++) { deep = min(deep, within(p - vec2f(0.026, 0.034) * f32(j), 0.3).d); } let body = lively(mix(two(), vec3f(1.0, 0.1, 0.15), 0.5));
  o = upon(paint(vec3f(0.02), ink(deep - 0.050)), o); o = upon(paint(body * 0.34, ink(deep - 0.004)), o); o = upon(paint(vec3f(0.02), ink(h.d - 0.046)), o);
  // Lettre : trame dans l'ombre du bas, reflet blanc posé le long du bord haut.
  let tone = smoothstep(-0.30, 0.42, h.q.y); let small = rot(0.6) * p * 24.0; let shade_ = smoothstep(0.10, -0.10, length(fract(small) - 0.5) - 0.62 * tone + 0.06); let col = mix(mix(body, vec3f(1.0), 0.10 + 0.4 * k), body * vec3f(0.62, 0.45, 0.55), shade_ * 0.85);
  let gleam = ink(abs(h.d + 0.040) - 0.013) * smoothstep(0.02, -0.10, h.q.y) * smoothstep(-0.1, -0.8, slope(h).y - 0.4 * slope(h).x) * step(0.16, abs(h.q.x + 0.02)); return upon(paint(mix(col, vec3f(1.0), gleam), ink(h.d)), o);
}
