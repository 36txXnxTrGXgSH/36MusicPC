// Annonce de jeu de combat : lettres penchées et brûlantes, écrasées à l'écran par la basse.
fn decor(uv: vec2f) -> vec3f { return room(uv) * 0.7; }
fn ground() -> f32 { return 9.0; }
fn effect(p0: vec2f, uv: vec2f) -> vec4f {
  let k = kick(5.0); let q = (uv - w.place.xy) * vec2f(ratio(), 1.0); let p = p0 / (1.0 + 0.16 * k); let s = vec2f(p.x + p.y * 0.26, p.y); let h = word(s); let a = atan2(q.y, q.x); let r = length(q);
  // Traits de vitesse, tirés au sort à chaque basse, et onde de choc.
  let n = 90.0; let id = floor((a / TAU + 0.5) * n); let ray = step(0.62, hash(vec2f(id, hit()))) * smoothstep(0.5, 0.1, abs(fract((a / TAU + 0.5) * n) - 0.5)); let from_ = 0.30 + 0.35 * hash(vec2f(id, hit() + 3.0)); let lines = ray * smoothstep(from_, from_ + 0.35, r) * k;
  let wave_ = w.low.y * 2.4; let shock = exp(-abs(r - wave_) * 26.0) * exp(-w.low.y * 4.0) * w.low.z; let y = clamp(p.y / max(w.size.w, 0.5) + 0.5, 0.0, 1.0);
  let hot = mix(mix(vec3f(1.0, 0.98, 0.75), mix(vec3f(1.0, 0.72, 0.10), one(), 0.12), smoothstep(0.05, 0.5, y)), mix(vec3f(0.85, 0.10, 0.02), two(), 0.20), smoothstep(0.45, 1.0, y)); let shine = exp(-abs(s.x * 0.5 + s.y - 5.0 + 10.0 * fract(steps(3.0) * 0.5)) * 5.0);
  var o = paint(vec3f(0.0), 0.35 * exp(-max(h.d, 0.0) / 0.3)); o = upon(paint(vec3f(0.03, 0.0, 0.02), ink(word(s - vec2f(0.07, 0.09)).d - 0.10)), o); o = upon(paint(vec3f(1.0), ink(h.d - 0.10)), o); o = upon(paint(vec3f(0.12, 0.01, 0.03), ink(h.d - 0.065)), o);
  o = upon(paint(hot * (0.85 + 0.35 * smoothstep(-0.05, 0.0, h.d)) + shine * 0.6 + k * 0.25, ink(h.d)), o);
  return o + light((mix(vec3f(1.0), one(), 0.4) * lines * 0.6 + mix(vec3f(1.0, 0.7, 0.3), one(), 0.4) * shock * 0.8) * (1.0 - o.a));
}
