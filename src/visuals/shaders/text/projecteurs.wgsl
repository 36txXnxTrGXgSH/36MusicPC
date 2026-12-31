// Monument de cinéma : de grandes lettres dorées sous des projecteurs qui balaient la nuit.
fn decor(uv: vec2f) -> vec3f { return mix(stars(uv), mix(two(), vec3f(0.9, 0.45, 0.2), 0.5) * 0.25, smoothstep(0.45, 1.0, uv.y) * 0.8); }
fn beams(q: vec2f) -> f32 {
  var l = 0.0;
  for (var j = 0; j < 5; j++) { let x = (f32(j) - 2.0) * 0.36; let a = 0.55 * sin(steps(2.5) * 1.1 + u.time * 0.35 + f32(j) * 2.1); let d = q - vec2f(x, 0.62); let dir = vec2f(sin(a), -cos(a)); let along = dot(d, dir); let off = abs(dot(d, vec2f(-dir.y, dir.x))); if (along > 0.0) { let wide = 0.012 + 0.085 * along; l += exp(-off * off / (wide * wide)) * exp(-along * 0.9); } }
  return l;
}
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(3.0); let q = (uv - 0.5) * vec2f(ratio(), 1.0); let l = beams(q); let up = vec2f(0.0, 0.30); let front = word(p).d; var s = 0.0; var got = false; let v = normalize(vec2f(p.x * 0.10, 1.0)); let deep = 0.30;
  for (var j = 0; j < 12 && s < deep; j++) { let d = word(p - v * s).d; if (d < px()) { got = true; break; } s += max(d, 0.006); }
  let gold = mix(vec3f(1.0, 0.80, 0.36), one(), 0.12); let y = clamp(p.y / max(w.size.w, 0.5) + 0.5, 0.0, 1.0); let face = gold * (0.32 + 0.45 * y + 0.75 * min(l, 1.2) * (0.6 + 0.6 * k)) + vec3f(1.0) * 0.30 * smoothstep(-0.05, 0.0, front) * (0.4 + l) + up.x;
  var o = dusk(front, 0.4, 0.4); o = o + light(mix(vec3f(1.0, 0.95, 0.85), one(), 0.25) * l * (0.16 + 0.42 * k)); if (got) { o = upon(paint(gold * mix(0.30, 0.07, s / deep) * (0.6 + 0.8 * l), 1.0), o); } return upon(paint(face, ink(front)), o);
}
