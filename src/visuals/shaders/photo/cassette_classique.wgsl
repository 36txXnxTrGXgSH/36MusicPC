// Cassette d'origine : tremblement de lignes et couleurs qui bavent.
fn effect(v: View) -> vec3f {
  let uv0 = v.uv0; let uv = v.uv; let zoom = v.zoom; let shift = v.shift;
  let t = u.time; let row = floor(uv.y * 240.0); let j = (hash(vec2f(row, floor(t * 24.0))) - 0.5) * 0.0025; let roll = exp(-abs(fract(uv.y - t * 0.09) - 0.5) * 60.0);
  let q = uv + vec2f(j + roll * 0.020 * (noise(vec2f(uv.y * 90.0, t * 20.0)) - 0.5) + 0.004 * u.beat * sin(uv.y * 40.0 + t * 9.0), 0.0);
  let a = at_now(place(q + vec2f(0.0035, 0.0), u.photo.x, zoom, shift), uv); let b = at_now(place(q - vec2f(0.0035, 0.0), u.photo.x, zoom, shift), uv);
  var c = vec3f(a.r, (a.g + b.g) * 0.5, b.b); let g = dot(c, vec3f(0.3, 0.59, 0.11)); c = mix(vec3f(g), c, 0.82) * vec3f(1.04, 0.98, 1.02) + vec3f(0.035, 0.02, 0.05);
  c *= 0.90 + 0.10 * sin(uv.y * u.size.y * 1.05); return c + (hash(uv0 * u.size * 0.5 + floor(t * 24.0) * 3.0) - 0.5) * 0.07 + roll * 0.05;
}
