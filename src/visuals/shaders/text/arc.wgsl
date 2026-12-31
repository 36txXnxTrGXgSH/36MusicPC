// Trois tubes l'un dans l'autre, chacun à sa place dans l'arc-en-ciel qui tourne ; la basse gonfle la
// lueur, puis le trait revient net.
fn decor(uv: vec2f) -> vec3f { return wall(uv); }
fn pose(i: i32) -> vec4f { let k = kick(7.0) * hash(vec2f(f32(i), hit())); return vec4f(0.0, -0.05 * k, 0.05 * k * (hash(vec2f(f32(i), hit() + 9.0)) - 0.5), 1.0 + 0.05 * k); }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(4.0); let h = word(p); let turn = u.time * 0.07 + steps(8.0) * 0.06; let n = max(w.size.x, 1.0); let at = (p.x / w.size.z + 0.5) * n * 0.13 + turn; let wide = hue(at - 0.06);
  let r = 0.0125 + 0.012 * k; let power = 0.80 + 0.7 * k; var o = vec4f(0.0);
  for (var j = 0; j < 3; j++) { let d = h.d + 0.004 + 0.050 * f32(j); let c = mix(hue(at + 0.11 * f32(j) - p.y * 0.05), vec3f(1.0), 0.05); let mid = select(d, max(d, 0.0), j == 2); o = upon(o, tube(mid, r, c, power * (1.0 - 0.10 * f32(j)))); }
  // Le verre du fond, à peine teinté, et l'ombre portée sur le mur.
  let back_ = paint(wide * 0.10 + 0.02, 0.60 * ink(h.d)); let cast_ = 0.45 * smoothstep(0.06, -0.02, within(p - vec2f(0.05, 0.075), 0.1).d);
  return upon(o, upon(back_, upon(vec4f(0.0, 0.0, 0.0, cast_), dusk(h.d, 0.5, 0.45)))) + light(wide * (halo(h.d, vec3f(1.0), power * 0.9) + 0.65 * k * exp(-max(h.d, 0.0) / (0.05 + 0.30 * k))));
}
