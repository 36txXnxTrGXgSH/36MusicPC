fn effect(v: View) -> vec3f {
  let uv = v.uv; let at = v.at; let zoom = v.zoom; let shift = v.shift; let force = v.force;
  // Plan d'eau : le reflet ondule avec les graves, une ligne de spectre à la surface.
  let shore = 0.68; if (uv.y < shore) { let c = at_now(at, uv); let d = (shore - uv.y) * u.size.y; return c + tint(uv.x) * (exp(-abs(d - band(abs(uv.x * 2.0 - 1.0)) * 0.12 * u.size.y * force) * 0.45) + 0.15 * exp(-d * 0.03)); }
  let z = (uv.y - shore) / (1.0 - shore); let w = (0.004 + 0.016 * z) * (0.6 + 1.6 * u.bass) * force;
  let q = vec2f(uv.x + w * sin(uv.y * 90.0 / (0.3 + z) + u.time * 3.0) + w * (noise(vec2f(uv.x * 14.0, uv.y * 60.0 - u.time * 2.0)) - 0.5), shore - (uv.y - shore) * 1.35);
  let c = at_now(place(q, u.photo.x, zoom, shift), q); return mix(c * 0.62, u.back.rgb * 0.4 + tint(uv.x) * 0.10, 0.25 + 0.35 * z) + tint(uv.x) * exp(-z * 30.0) * 0.35;
}
