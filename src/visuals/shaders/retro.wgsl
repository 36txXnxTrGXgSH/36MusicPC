fn code(uv: vec2f) -> vec3f {
  let cell = max(floor(u.size.y / 34.0), 9.0); let n = floor(u.size / cell);
  let q = uv * u.size / cell; let id = floor(q); let f = fract(q);
  let h = hash(vec2f(id.x, 3.0)); let v = band(fract(h * 5.0));
  let head = fract(h + u.time * (0.09 + 0.16 * h)) * 1.6; let y = id.y / n.y;
  let trail = select(0.0, exp(-(head - y) * (6.0 - 3.5 * v)), y < head);
  // Signes tirés au hasard sur une matrice de 5 × 7 points.
  let g = floor(f * vec2f(6.0, 8.0)); let k = hash(id + floor(u.time * (1.0 + 5.0 * hash(id))) * 3.0);
  let on = step(0.5, hash(vec2f(min(g.x, 4.0 - g.x) + 9.0 * k * 40.0, g.y))) * step(g.x, 4.5) * step(g.y, 6.5);
  let first = step(abs(head - y), 1.2 / n.y);
  return on * (tint(0.3 + 0.7 * v) * trail * (0.35 + 1.3 * v) + vec3f(0.9) * first);
}
fn screen(uv0: vec2f) -> vec3f {
  var p = uv0 * 2.0 - 1.0; p *= 1.0 + 0.09 * vec2f(p.y * p.y, p.x * p.x); let uv = p * 0.5 + 0.5;
  if (max(abs(p.x), abs(p.y)) > 1.0) { return vec3f(0.0); }
  let n = vec2f(floor(28.0 * ratio()), 28.0); let id = floor(uv * n); let f = fract(uv * n);
  let v = band((id.x + 0.5) / n.x); let h = 1.0 - (id.y + 0.5) / n.y;
  var c = tint(h * 1.3) * step(h, v * 0.9) * step(0.12, f.x) * step(0.14, f.y);
  c += u.accent.rgb * 0.9 * step(abs(floor(h * n.y) - floor(v * 0.9 * n.y) - 1.0), 0.1) * step(0.12, f.x) * step(0.14, f.y);
  let px = vec3f(0.0, 1.0, 2.0) - (u.size.x * uv0.x % 3.0);
  c *= 0.75 + 0.35 * sin(uv.y * u.size.y * 1.6) * 0.5; c *= 1.0 + 0.22 * cos(px * 2.094);
  let roll = exp(-abs(fract(uv.y + u.time * 0.11) - 0.5) * 18.0);
  return (c * 1.5 + u.accent.rgb * 0.05) * (1.0 + 0.25 * roll) + 0.03 * hash(uv0 * u.size + u.time * 60.0);
}
fn radar(uv: vec2f) -> vec3f {
  let p = (uv - 0.5) * vec2f(ratio(), 1.0) / min(ratio(), 1.0); let r = length(p); let c0 = u.accent.rgb;
  if (r > 0.47) { return c0 * exp(-(r - 0.47) * 30.0) * 0.15; }
  let a = fract(atan2(p.y, p.x) / TAU + 1.0); let sweep = fract(u.time * 0.16); let after = fract(sweep - a);
  var c = c0 * exp(-after * 7.0) * 0.32 + c0 * 0.04;
  c += c0 * 0.35 * smoothstep(0.004, 0.0, abs(fract(r * 8.51) - 0.5) / 8.51) + c0 * 0.22 * smoothstep(0.003, 0.0, min(abs(p.x), abs(p.y)));
  let n = 72.0; let id = floor(a * n); let v = loopband((id + 0.5) / n); let d = abs(r - 0.10 - v * 0.33);
  c += mix(u.second.rgb, vec3f(1.0), 0.3) * smoothstep(0.012, 0.0, d) * smoothstep(0.5, 0.3, abs(fract(a * n) - 0.5)) * exp(-fract(sweep - (id + 0.5) / n) * 2.0) * 1.8;
  return c + c0 * smoothstep(0.006, 0.0, abs(r - 0.466)) * 0.8;
}
@fragment fn fs(in: Out) -> @location(0) vec4f {
  var c = vec3f(0.0);
  switch variant() {
    case 1: { c = screen(in.uv); }
    case 2: { c = radar(in.uv); }
    default: { c = code(in.uv); }
  }
  return dither(film(c * u.look.y + u.back.rgb * 0.10), in.uv);
}
