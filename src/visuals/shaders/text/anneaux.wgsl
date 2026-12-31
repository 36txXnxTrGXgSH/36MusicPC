// Le mot tourne sur deux anneaux autour du sujet, l'un dans chaque sens.
// Un texte trop long pour l'anneau s'écrit plus petit.
fn ring(q: vec2f, radius: f32, most: f32, turn: f32) -> f32 {
  let unit = w.size.z + 0.7; let tall = min(most, TAU * radius / unit); let n = max(floor(TAU * radius / (unit * tall)), 1.0); let wide = TAU * radius / n / unit;
  let a = fract((atan2(q.x, -q.y) / TAU + turn) * n) - 0.5; return word(vec2f(a * unit * wide / tall, (radius - length(q)) / tall)).d * tall;
}
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  var mid = w.place.xy; if (w.mode.x > 1.5 && u.subject.z > 0.5) { mid = clamp(u.subject.xy / vec2f(u.photo.x, 1.0), vec2f(0.3), vec2f(0.7)); }
  let k = kick(3.5); let q = (uv - mid) * vec2f(ratio(), 1.0); let r = length(q); let size = clamp(w.place.z * 0.42, 0.065, 0.105) * (1.0 + 0.05 * k);
  let go = steps(5.0) / 32.0 + u.time * 0.012; let a = 0.250 + 0.010 * k; let b = a + size * 1.35; var d = 9.0;
  if (abs(r - a) < size * 1.2) { d = ring(q, a, size, go); } if (abs(r - b) < size * 1.2) { d = min(d, ring(q, b, size * 0.8, -go)); }
  let out_ = max(abs(r - (a + b) * 0.5) - size * 1.1, 0.0); let c = mix(vec3f(1.0), one(), 0.25 + 0.35 * step((a + b) * 0.5, r)); let e = 1.0 / u.size.y;
  let near = min(d, 0.2); let glow = exp(-max(near, 0.0) / (size * (0.10 + 0.35 * k))) * (0.35 + 1.0 * k) * exp(-out_ * 30.0);
  return upon(paint(c, clamp(0.5 - near / e, 0.0, 1.0)), vec4f(0.0, 0.0, 0.0, 0.38 * exp(-out_ * 18.0))) + light(mix(c, two(), 0.35) * glow);
}
fn ground() -> f32 { return 9.0; }
