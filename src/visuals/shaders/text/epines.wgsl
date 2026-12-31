// Lettres de fer forgé, hérissées de pointes et griffonnées ; leur forme change plusieurs fois par
// seconde, et les pointes s'allongent à la basse.
fn thorns(p: vec2f, a: f32, n: f32, s: f32) -> f32 {
  let t = dot(p, vec2f(cos(a), sin(a))) * n + 0.9 * noise(p * 1.7 + s) + s; let id = floor(t);
  return pow(1.0 - abs(fract(t) - 0.5) * 2.0, 9.0) * (0.25 + 0.75 * hash(vec2f(id, s * 3.0)));
}
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(5.0); let beat = floor(u.time * 5.0) + hit() * 7.0; let s = 40.0 * hash(vec2f(beat, 3.0)); let bend = (vec2f(noise(p * 2.3 + s), noise(p * 2.3 + s + 20.0)) - 0.5) * (0.02 + 0.09 * k); let h = word(p + bend);
  let spike = max(thorns(p, 0.5 + s, 3.1, s), max(thorns(p, 2.0 + s * 1.7, 2.7, s + 5.0), thorns(p, 3.4 + s * 0.6, 3.6, s + 9.0))); let d = h.d - spike * (0.15 + 0.27 * k) * smoothstep(-0.12, 0.02, h.d);
  let edge = exp(-abs(d) / 0.009); let rim = mix(one(), vec3f(1.0), 0.45); var metal = vec4f(0.0);
  if (d < 2.0 * px()) {
    // Fer martelé : le studio s'y reflète en taches allongées.
    let brush = vec2f(noise(vec2f(p.x * 5.0 + p.y * 3.0, p.y * 9.0)), noise(p * 7.0 + 30.0)) - 0.5; let g = slope(h); let t = clamp(1.0 + h.d / 0.055, 0.0, 1.0); let n = normalize(vec3f(g * t * 1.5 + brush * 0.55, 1.0)); let v = eye(p);
    let col = studio(reflect(-v, n)) * vec3f(0.62, 0.66, 0.74) + vec3f(1.0) * gloss(n, v, lamp(), 0.30) * 0.45 + 0.012; metal = paint(col * (0.75 + 0.6 * k), soft_(d, px() * 1.6));
  }
  // Griffonnage : le contour repassé trois fois, jamais au même endroit.
  var lines = 0.0; for (var j = 0; j < 3; j++) { let o = f32(j) * 13.0 + s; lines += exp(-abs(h.d - 0.03 - 0.16 * (noise(p * 3.4 + o) - 0.45)) / 0.0050); }
  return upon(metal, dusk(d, 0.22, 0.65)) + light(rim * (edge * (0.40 + 0.7 * k) + lines * (0.10 + 0.40 * k)) + one() * exp(-max(d, 0.0) / 0.10) * (0.05 + 0.50 * k));
}
