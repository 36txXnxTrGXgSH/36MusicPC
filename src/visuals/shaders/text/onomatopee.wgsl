// Bulle de bande dessinée : une explosion en pointes, des trames et des lettres en bataille.
fn decor(uv: vec2f) -> vec3f { return paper(uv); }
fn ground() -> f32 { return 9.0; }
fn pose(i: i32) -> vec4f { let h = fate(f32(i) * 3.0) - 0.5; let k = kick(6.0); let x = (f32(i) + 0.5) / w.size.x - 0.5; return vec4f(0.0, 0.10 * h - 0.10 * (1.0 - 4.0 * x * x), 0.26 * h + 0.22 * x + 0.10 * k * h, 1.02 + 0.16 * abs(h) + 0.12 * k); }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(5.0); let half_ = vec2f(w.size.z * 0.5 + 0.55, w.size.w * 0.5 + 0.50) * (1.0 + 0.10 * k); let e = p / half_; let a = atan2(e.y, e.x) / TAU; let n = 17.0; let id = floor(a * n + 0.5); let saw = abs(fract(a * n + 0.5) - 0.5) * 2.0;
  let tip = 0.92 + 0.34 * hash(vec2f(id + 40.0, w.life.z)) + 0.10 * k * hash(vec2f(id, hit())); let edge = mix(tip, 0.80, saw); let r = length(e); let s = min(half_.x, half_.y); let b = (r - edge) * s * 0.75;
  let q = rot(0.6) * p * 13.0; let dots = smoothstep(0.08, -0.08, length(fract(q) - 0.5) - 0.42 * smoothstep(0.35, 1.0, r)); let sun = mix(vec3f(1.0, 0.90, 0.16), one(), 0.10); let h = word(p);
  var o = paint(vec3f(0.02), ink(b - 0.075)); o = upon(paint(vec3f(1.0), ink(b - 0.045)), o); o = upon(paint(mix(sun, mix(vec3f(1.0, 0.45, 0.05), two(), 0.35), dots), ink(b)), o);
  o = upon(paint(vec3f(0.02), ink(word(p - vec2f(0.045, 0.06)).d - 0.055)), o); o = upon(paint(vec3f(0.02), ink(h.d - 0.055)), o); let shine = smoothstep(0.02, -0.02, h.q.y + 0.10 + 0.05 * sin(h.q.x * 6.0));
  return upon(paint(mix(lively(mix(two(), vec3f(1.0, 0.1, 0.15), 0.5)), vec3f(1.0), 0.10 + 0.35 * shine + 0.4 * k), ink(h.d)), o);
}
