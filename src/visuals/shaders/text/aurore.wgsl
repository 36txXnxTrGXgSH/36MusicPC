// Le mot s'étire en rideaux de lumière, comme une aurore, puis redevient un tube net.
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(1.7); let h = word(p); let tall = 0.25 + 2.1 * k; var curtain = vec3f(0.0); let shake = hash(uv * u.size + u.time);
  if (abs(p.y) < w.size.w * 0.5 + tall + 0.1 && abs(p.x) < w.size.z * 0.5 + 0.4) {
    for (var j = 0; j < 9; j++) {
      let s = (f32(j) + shake) / 9.0 * tall; let sway = vec2f(0.10 * s * sin(p.x * 2.6 + u.time * 1.3 + s * 2.0), 0.0); let fade = exp(-s / tall * 2.6);
      let up = soft_(within(p + sway + vec2f(0.0, s), 0.03).d, 0.05); let c = mix(two(), one(), fract(p.x * 0.17 + 0.5 + s * 0.15));
      curtain += mix(c, hue(0.38 + 0.12 * sin(p.x * 0.9 + u.time * 0.4) + 0.30 * s / tall), 0.55) * up * fade;
    }
  }
  let folds = 0.55 + 0.45 * sin(p.x * 23.0 + 3.0 * noise(vec2f(p.x * 3.0, u.time * 0.7)));
  return upon(neon(h.d, 0.022, mix(one(), vec3f(1.0), 0.15), 0.9 - 0.35 * k), dusk(h.d, 0.6, 0.42)) + light(curtain / 9.0 * folds * (0.9 + 2.6 * k));
}
