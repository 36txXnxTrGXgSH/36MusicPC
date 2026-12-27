fn mandala(p0: vec2f) -> vec3f {
  var p = p0 * 1.7; var c = vec3f(0.0); let r0 = length(p0);
  for (var i = 0; i < 5; i++) {
    let k = f32(i);
    let n = 5.0 + floor(3.0 * hash(vec2f(floor(u.time / 45.0), 1.0))); let s = TAU / n;
    let a = abs(fract(atan2(p.y, p.x) / s + 0.5) - 0.5) * s; p = length(p) * vec2f(cos(a), sin(a));
    p = rot(0.35 * sin(u.time * 0.07 + k)) * (p - vec2f(0.46 + 0.08 * u.bass, 0.10)) * 1.42;
    let d = abs(sin(length(p) * 7.0 - u.time * 0.6 + k)) / 7.0;
    let v = band(fract(k * 0.17 + r0 * 0.6));
    c += tint(fract(k * 0.31 + r0)) * pow(0.013 / max(d, 0.002), 1.25) * (0.25 + 1.2 * v) * exp(-k * 0.25);
  }
  return c * smoothstep(1.2, 0.2, r0);
}
fn julia(p0: vec2f) -> vec3f {
  var z = rot(u.time * 0.05) * p0 * (2.5 - 0.25 * u.bass);
  let a = u.time * 0.11; let k = vec2f(0.7885 * cos(a), 0.7885 * sin(a)) + 0.02 * u.beat;
  var trap = 9.0; var n = 0.0;
  for (var i = 0; i < 80; i++) {
    z = vec2f(z.x * z.x - z.y * z.y, 2.0 * z.x * z.y) + k;
    trap = min(trap, abs(length(z) - 0.5 - 0.3 * u.energy));
    if (dot(z, z) > 60.0) { break; }
    n += 1.0;
  }
  let m = n + 1.0 - log2(max(log2(max(dot(z, z), 1.01)), 0.01)); let e = clamp(m / 42.0, 0.0, 1.0);
  return tint(0.5 + 0.5 * sin(m * 0.22 + u.time * 0.3)) * pow(e, 0.8) * (0.6 + 1.2 * band(fract(m * 0.03))) + u.accent.rgb * exp(-trap * 14.0) * 0.6;
}
// Éponge de Menger creusée sans fin : on en parcourt les nefs.
fn nave(q: vec3f) -> vec2f {
  var p = q; var d = -9.0; var s = 1.0; var level = 0.0;
  for (var i = 0; i < 4; i++) {
    let a = fract(p * s * 0.5) * 2.0 - 1.0; s *= 3.0;
    let r = abs(1.0 - 3.0 * abs(a));
    let c = (min(max(r.x, r.y), min(max(r.y, r.z), max(r.z, r.x))) - 1.0 - 0.10 * u.bass) / s;
    if (c > d) { d = c; level = f32(i); }
  }
  return vec2f(d, level);
}
fn cathedral(p: vec2f) -> vec3f {
  let ro = vec3f(0.10 * sin(u.time * 0.3), 0.08 * cos(u.time * 0.23), u.time * 0.32);
  var rd = normalize(vec3f(p.x, -p.y, 0.8)); let w = rot(u.time * 0.06) * rd.xy; rd = vec3f(w, rd.z);
  var t = 0.02; var n = 0; var h = vec2f(0.0);
  for (var i = 0; i < 80; i++) {
    h = nave(ro + rd * t); n = i;
    if (h.x < 0.0007 * (1.0 + t * 2.0) || t > 9.0) { break; }
    t += h.x;
  }
  let far = u.back.rgb * 0.35 + tint(0.5) * (0.10 + 0.30 * u.bass);
  if (t > 9.0) { return far; }
  let q = ro + rd * t; let e = vec2f(0.001, -0.001);
  let nn = normalize(e.xyy * nave(q + e.xyy).x + e.yyx * nave(q + e.yyx).x + e.yxy * nave(q + e.yxy).x + e.xxx * nave(q + e.xxx).x);
  let ao = pow(1.0 - f32(n) / 80.0, 1.6); let face = 0.25 + 0.55 * abs(nn.y) + 0.30 * abs(nn.x);
  var c = tint(h.y / 3.0) * face * ao * 0.75 * exp(-t * 0.25);
  let g = abs(fract(q * 4.5) - 0.5); let vein = smoothstep(0.03, 0.0, min(min(g.x + abs(nn.x), g.y + abs(nn.y)), g.z + abs(nn.z)));
  c += tint(1.0 - h.y / 3.0) * vein * (0.10 + 1.4 * band(fract(q.z * 0.25))) * exp(-t * 0.35);
  c += u.accent.rgb * exp(-abs(t - (1.0 - u.beat) * 6.0) * 2.5) * u.beat * 0.8;
  return mix(far, c, exp(-t * 0.30));
}
@fragment fn fs(in: Out) -> @location(0) vec4f {
  let p = (in.uv - 0.5) * vec2f(ratio(), 1.0) / min(ratio(), 1.0);
  var c = vec3f(0.0);
  switch variant() {
    case 1: { c = cathedral(p); }
    case 2: { c = julia(p); }
    default: { c = mandala(p); }
  }
  return dither(film(c * u.look.y + u.back.rgb * 0.15), in.uv);
}
