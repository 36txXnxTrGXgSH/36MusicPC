// Une goutte vivante dévoile l'image nette ; dehors, la suivante attend dans l'ombre.
fn effect(v: View) -> vec3f {
  let p = (v.uv - 0.5) * vec2f(ratio(), 1.0); let wide = min(ratio(), 1.0); let n = select(4, 6, u.shape.z > 0.7);
  var sum = 0.0; var slope = vec2f(0.0);
  for (var i = 0; i < n; i++) {
    let k = f32(i); let t = u.time * (0.23 + 0.05 * k) + k * 2.1 + u.photo.w;
    let at = vec2f(cos(t) * 0.38 * ratio(), sin(t * 1.31) * 0.31) * select(1.0, 0.30, i == 0);
    let r = wide * (select(0.075, 0.125, i == 0) + 0.10 * sub(i) * v.force + 0.03 * u.beat);
    let o = p - at; let l = dot(o, o) + 0.0004; sum += r * r / l; slope -= 2.0 * r * r * o / (l * l);
  }
  // Distance au bord, tirée du champ et de sa pente.
  let steep = max(length(slope), 0.001); let d = (sum - 1.0) / steep; let way = slope / steep;
  let lens = exp(-max(sum - 1.0, 0.0) * 1.9); let k = tint(0.5 + 0.5 * way.x);
  let outside = mix(coming(v.uv, 1.15), far(v.uv), 0.35) * 0.26 * (1.0 - 0.45 * exp(min(d, 0.0) * 20.0)) + k * exp(min(d, 0.0) * 26.0) * (0.12 + 0.5 * u.bass) * v.force;
  if (d < -0.02) { return outside; }
  let inner = shot(v, v.uv + way * lens * 0.055 / vec2f(ratio(), 1.0)) * (1.0 + 0.10 * u.beat);
  let shine = pow(max(dot(normalize(vec3f(-way * lens, 0.6)), normalize(vec3f(-0.5, -0.7, 0.6))), 0.0), 18.0);
  let c = inner + k * lens * lens * 0.45 + shine * lens * 0.5;
  return mix(outside, c, covered(-d));
}
