// Chrome des années 80 : le ciel et l'horizon se reflètent dans les lettres, la ligne bouge à la basse.
fn decor(uv: vec2f) -> vec3f {
  let g = ground(); let sky_ = mix(vec3f(0.03, 0.01, 0.10), mix(two(), vec3f(1.0, 0.2, 0.6), 0.5) * 0.35, smoothstep(0.1, g, uv.y)); if (uv.y < g) { return sky_ + stars(uv) * 0.6; }
  let z = 0.16 / (uv.y - g + 0.02); let x = (uv.x - 0.5) * ratio() * z * 3.0; let y = z * 3.0 + u.time * 0.4 + steps(6.0) * 0.5;
  let e = 0.03 + 0.05 * z; let l = smoothstep(e, 0.0, abs(fract(x) - 0.5)) + smoothstep(e, 0.0, abs(fract(y) - 0.5));
  return sky_ * 0.15 + mix(one(), two(), 0.5) * l * exp(-z * 0.35) * (0.35 + 0.9 * kick(3.0));
}
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(4.0); let h = word(p); let y = p.y / max(w.size.w, 0.5) + 0.5; let bump = clamp(-h.d / 0.07, 0.0, 1.0); let line = 0.52 + 0.10 * sin(p.x * 1.5 + u.time * 0.7) * (1.0 - bump) - 0.20 * k;
  let t = y + (1.0 - bump) * 0.22 * sign(0.5 - y); let up = mix(vec3f(0.05, 0.12, 0.45), vec3f(0.90, 0.97, 1.0), smoothstep(line - 0.5, line, t)); let down = mix(vec3f(0.10, 0.03, 0.05), vec3f(1.0, 0.72, 0.40), smoothstep(line, line + 0.5, t));
  let metal = mix(mix(up, one(), 0.12), mix(down, two(), 0.15), step(line, t)) * (0.85 + 0.5 * k); var o = upon(paint(metal, ink(h.d)), upon(paint(vec3f(0.9, 0.95, 1.0), ink(h.d - 0.018)), paint(vec3f(0.02, 0.01, 0.06), ink(h.d - 0.045))));
  o = upon(o, dusk(h.d, 0.35, 0.4)); let edge = neon(h.d - 0.060, 0.010, two(), 0.55 + 0.9 * k);
  // Étoiles sur les coins, une nouvelle place à chaque basse.
  var glint = 0.0; for (var j = 0; j < 3; j++) { let i = i32(dice(f32(j) * 5.0 + 1.0) * w.size.x); let g = w.glyphs[min(i, max(count() - 1, 0))].at; let c = p - g.xy - vec2f(g.z - 0.16, -(g.w - 0.16)); let s = 0.45 * k + 0.05; glint += max(exp(-abs(c.x) / 0.006 - abs(c.y) / s * 3.0), exp(-abs(c.y) / 0.006 - abs(c.x) / s * 3.0)) + 0.6 * exp(-length(c) / 0.03); }
  return upon(edge, o) * vec4f(1.0) + light(vec3f(1.0) * glint * k * 1.3);
}
