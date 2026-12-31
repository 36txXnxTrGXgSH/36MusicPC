// Chaque lettre a sa couleur et l'arc-en-ciel tourne ; la basse gonfle la lueur, puis le trait revient net.
fn decor(uv: vec2f) -> vec3f { return wall(uv); }
fn pose(i: i32) -> vec4f { let k = kick(7.0) * hash(vec2f(f32(i), hit())); return vec4f(0.0, -0.05 * k, 0.05 * k * (hash(vec2f(f32(i), hit() + 9.0)) - 0.5), 1.0 + 0.05 * k); }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(4.0); let h = word(p); let turn = u.time * 0.07 + steps(8.0) * 0.06; let n = max(w.size.x, 1.0); let wide = hue((p.x / w.size.z + 0.5) * n * 0.13 + turn - 0.06); let c = mix(hue(f32(h.i) * 0.13 + turn), vec3f(1.0), 0.06);
  let swell = 0.020 + 0.050 * k; let haze = wide * (0.65 * k + 0.12) * exp(-max(h.d, 0.0) / (0.05 + 0.30 * k));
  let a = abs(h.d); let glass = smoothstep(swell * 1.7, swell * 0.8, a); let core = smoothstep(swell, swell * 0.2, a); let power = 0.75 + 0.7 * k;
  let tube = vec4f((c * (glass * 0.9 + 0.5 * exp(-a / (swell * 2.6))) + wide * 0.22 * exp(-a / 0.20) + vec3f(0.85) * core) * power, glass);
  return upon(tube, dusk(h.d, 0.5, 0.45)) + light(haze + c * 0.10 * ink(h.d));
}
