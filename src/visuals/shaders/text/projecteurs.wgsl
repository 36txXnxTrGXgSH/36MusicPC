// Monument de cinéma : de grandes lettres dorées sous des projecteurs qui balaient la nuit.
fn decor(uv: vec2f) -> vec3f { return mix(stars(uv), mix(two(), vec3f(0.9, 0.45, 0.2), 0.5) * 0.25, smoothstep(0.45, 1.0, uv.y) * 0.8); }
fn beams(q: vec2f) -> f32 {
  var l = 0.0;
  for (var j = 0; j < 5; j++) { let x = (f32(j) - 2.0) * 0.36; let a = 0.55 * sin(steps(2.5) * 1.1 + u.time * 0.35 + f32(j) * 2.1); let d = q - vec2f(x, 0.62); let dir = vec2f(sin(a), -cos(a)); let along = dot(d, dir); let off = abs(dot(d, vec2f(-dir.y, dir.x))); if (along > 0.0) { let wide = 0.012 + 0.085 * along; l += exp(-off * off / (wide * wide)) * exp(-along * 0.9); } }
  return l;
}
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(3.0); let q = (uv - 0.5) * vec2f(ratio(), 1.0); let l = beams(q); let h = word(p); let front = h.d; let v = normalize(vec2f(p.x * 0.10, 1.0)); let deep = 0.34; let gold = mix(vec3f(1.0, 0.78, 0.34), one(), 0.12);
  let smoke = 0.55 + 0.9 * fbm(q * 3.2 + vec2f(u.time * 0.05, 0.0)); var o = dusk(front, 0.4, 0.4) + light(mix(vec3f(1.0, 0.95, 0.85), one(), 0.25) * l * smoke * (0.16 + 0.42 * k));
  if (abs(p.x) < w.size.z * 0.5 + 0.2 && abs(p.y) < w.size.w * 0.5 + deep + 0.2) {
    var s = 0.0; var got = false; var side_ = h; for (var j = 0; j < 12 && s < deep; j++) { side_ = word(p - v * s); if (side_.d < px()) { got = true; break; } s += max(side_.d, 0.006); }
    let e = eye(p); let lit = min(l, 1.3) * (0.6 + 0.6 * k);
    // Flancs striés, sombres vers le fond ; face d'or poli qui renvoie les faisceaux.
    if (got) { let g = slope(side_); let ribs = 0.80 + 0.20 * smoothstep(0.35, 0.5, abs(fract(s / deep * 6.0) - 0.5)); o = upon(paint(gold * vec3f(0.80, 0.55, 0.38) * mix(0.34, 0.05, s / deep) * ribs * (0.6 + 0.8 * lit + 0.5 * abs(g.x)), 1.0), o); }
    if (front < px()) {
      let n = bevel(h, 0.055); let y = clamp(p.y / max(w.size.w, 0.5) + 0.5, 0.0, 1.0); let r = reflect(-e, n); let env = studio(r) * 0.75 + vec3f(1.0, 0.93, 0.8) * lit * (0.30 + 0.9 * smoothstep(0.2, -0.7, n.y));
      o = upon(paint(gold * (0.22 + 0.34 * y + env) + vec3f(1.0, 0.95, 0.85) * gloss(n, e, lamp(), 0.18) * 0.9, ink(front)), o);
    }
  }
  return o;
}
