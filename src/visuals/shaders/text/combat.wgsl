// Annonce de jeu de combat : lettres d'or penchées et brûlantes, écrasées à l'écran par la basse.
fn decor(uv: vec2f) -> vec3f { return room(uv) * 0.7; }
fn ground() -> f32 { return 9.0; }
fn effect(p0: vec2f, uv: vec2f) -> vec4f {
  let k = kick(5.0); let q = (uv - w.place.xy) * vec2f(ratio(), 1.0); let p = p0 / (1.0 + 0.16 * k); let s = vec2f(p.x + p.y * 0.26, p.y); let h = word(s); let a = atan2(q.y, q.x); let r = length(q);
  // Traits de vitesse, tirés au sort à chaque basse, et onde de choc.
  let n = 90.0; let id = floor((a / TAU + 0.5) * n); let ray = step(0.62, hash(vec2f(id, hit()))) * smoothstep(0.5, 0.1, abs(fract((a / TAU + 0.5) * n) - 0.5)); let from_ = 0.30 + 0.35 * hash(vec2f(id, hit() + 3.0)); let lines = ray * smoothstep(from_, from_ + 0.35, r) * k;
  let wave_ = w.low.y * 2.4; let shock = exp(-abs(r - wave_) * 26.0) * exp(-w.low.y * 4.0) * w.low.z; let y = clamp(p.y / max(w.size.w, 0.5) + 0.5, 0.0, 1.0);
  let hot = mix(mix(vec3f(1.0, 0.97, 0.70), mix(vec3f(1.0, 0.70, 0.08), one(), 0.12), smoothstep(0.05, 0.5, y)), mix(vec3f(0.85, 0.10, 0.02), two(), 0.20), smoothstep(0.45, 1.0, y)); let shine = exp(-abs(s.x * 0.5 + s.y - 5.0 + 10.0 * fract(steps(3.0) * 0.5)) * 5.0);
  var o = paint(vec3f(0.0), 0.35 * exp(-max(h.d, 0.0) / 0.3)); let drop = word(s - vec2f(0.07, 0.09)).d - 0.10; o = upon(paint(mix(vec3f(0.03, 0.0, 0.02), two() * 0.20, smoothstep(0.0, -0.10, drop)), ink(drop)), o);
  // Trois cadres : blanc biseauté, bordeaux, puis l'or.
  if (h.d < 0.12) {
    let g = slope(h); let up = 0.5 - 0.5 * g.y; o = upon(paint(mix(vec3f(0.55, 0.60, 0.72), vec3f(1.0), smoothstep(0.15, 0.75, up)), ink(h.d - 0.10)), o); o = upon(paint(vec3f(0.12, 0.01, 0.03) * (0.6 + up), ink(h.d - 0.062)), o);
    if (h.d < px()) {
      let e = eye(p); let t = clamp(1.0 + h.d / 0.050, 0.0, 1.0); let n3 = normalize(vec3f(g * t * 1.5, 1.0)); let cut = smoothstep(-0.052, -0.044, h.d); let grain_ = fbm(vec2f(s.x * 3.0, s.y * 26.0));
      let face = hot * (0.86 + 0.22 * grain_) * mix(1.0, 0.55 + 0.75 * up, cut); o = upon(paint(face + studio(reflect(-e, n3)) * mix(0.05, 0.35, cut) + vec3f(1.0, 0.95, 0.85) * gloss(n3, e, lamp(), 0.20) * 0.7 + shine * 0.6 + k * 0.25, ink(h.d)), o);
    }
  }
  // Étincelles projetées par l'impact.
  let z = a / TAU * 34.0; let j = floor(z); let far_ = 0.16 + (0.35 + 0.65 * hash(vec2f(j, hit() + 8.0))) * (1.0 - exp(-w.low.y * 5.0)); let spark = smoothstep(0.35, 0.0, abs(fract(z) - 0.5)) * exp(-abs(r - far_) / (0.012 + 0.05 * exp(-w.low.y * 8.0))) * step(0.35, hash(vec2f(j, hit() + 5.0))) * exp(-w.low.y * 5.5) * w.low.z * w.mode.z;
  return o + light((mix(vec3f(1.0), one(), 0.4) * lines * 0.6 + mix(vec3f(1.0, 0.7, 0.3), one(), 0.4) * shock * 0.8) * (1.0 - o.a) + vec3f(1.0, 0.75, 0.35) * spark * 1.1);
}
