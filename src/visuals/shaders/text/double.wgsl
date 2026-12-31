// Deux contours qui se croisent : un grand qui ondule, un petit qui file vers le haut en traînées.
fn decor(uv: vec2f) -> vec3f { return wall(uv); }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(3.0); let wave_ = vec2f(sin(p.y * 6.0 + u.time * 2.4) * (0.025 + 0.06 * k), sin(p.x * 2.2 + u.time * 1.7) * 0.05 * k);
  let big = word((p + wave_) / 1.04).d; let t = 1.0 - exp(-w.low.y * 2.6); let lift = 0.62 * t * (0.6 + 0.4 * w.low.z); let left = 1.0 - smoothstep(0.55, 1.0, t);
  var trail = 0.0;
  for (var j = 0; j < 5; j++) { let s = f32(j) / 5.0; trail += exp(-abs(within((p + vec2f(0.0, lift - s * 0.42 * (0.2 + k))) / 0.80, 0.09).d) / 0.014) * (1.0 - s); }
  let small = word((p + vec2f(0.0, lift)) / 0.80).d; let c = one(); let m = two();
  return upon(neon(small, 0.016, m, (0.35 + 0.8 * k) * (0.35 + 0.65 * left)), upon(neon(big, 0.024, c, 0.75 + 0.6 * k), dusk(big, 0.5, 0.42))) + light(m * trail * 0.38 * left);
}
