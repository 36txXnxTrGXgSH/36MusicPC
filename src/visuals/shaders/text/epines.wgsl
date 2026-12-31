// Lettres de métal noir, hérissées de pointes et griffonnées ; leur forme change plusieurs fois par
// seconde, et les pointes s'allongent à la basse.
fn thorns(p: vec2f, a: f32, n: f32, s: f32) -> f32 {
  let t = dot(p, vec2f(cos(a), sin(a))) * n + 0.9 * noise(p * 1.7 + s) + s; let id = floor(t);
  return pow(1.0 - abs(fract(t) - 0.5) * 2.0, 7.0) * (0.25 + 0.75 * hash(vec2f(id, s * 3.0)));
}
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(5.0); let beat = floor(u.time * 5.0) + hit() * 7.0; let s = 40.0 * hash(vec2f(beat, 3.0)); let bend = (vec2f(noise(p * 2.3 + s), noise(p * 2.3 + s + 20.0)) - 0.5) * (0.04 + 0.10 * k); let h = word(p + bend);
  let spike = max(thorns(p, 0.5 + s, 3.1, s), max(thorns(p, 2.0 + s * 1.7, 2.7, s + 5.0), thorns(p, 3.4 + s * 0.6, 3.6, s + 9.0))); let d = h.d - spike * (0.20 + 0.24 * k) * smoothstep(-0.12, 0.02, h.d);
  let metal = mix(vec3f(0.02, 0.02, 0.03), vec3f(0.62, 0.66, 0.75), pow(noise(vec2f(p.x * 9.0 + p.y * 16.0, p.y * 3.0) + s), 2.0) * (0.35 + 0.8 * smoothstep(-0.10, 0.0, h.d)));
  // Griffonnage : le contour repassé trois fois, jamais au même endroit.
  var lines = 0.0; for (var j = 0; j < 3; j++) { let o = f32(j) * 13.0 + s; lines += exp(-abs(h.d - 0.03 - 0.16 * (noise(p * 3.4 + o) - 0.45)) / 0.0055); }
  let rim = mix(one(), vec3f(1.0), 0.45); let edge = exp(-abs(d) / 0.010); let body = soft_(d, px() * 1.6);
  return upon(paint(metal, body), dusk(d, 0.22, 0.65)) + light(rim * (edge * (0.55 + 0.7 * k) + lines * (0.16 + 0.40 * k)) + one() * exp(-max(d, 0.0) / 0.10) * (0.06 + 0.50 * k));
}
