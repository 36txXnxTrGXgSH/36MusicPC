@fragment fn fs(in: Out) -> @location(0) vec4f {
  let v = variant();
  var p = (in.uv - 0.5) * vec2f(ratio(), 1.0);
  p += 0.10 * vec2f(sin(u.time * 0.37), cos(u.time * 0.29));
  p = rot(u.time * 0.08) * p;
  var r = length(p); let a = atan2(p.y, p.x);
  if (v == 1) {
    // Section hexagonale.
    let k = TAU / 6.0; let s = (fract(a / k + 0.5) - 0.5) * k; r = r * cos(s);
  }
  let twist = select(0.0, 0.55, v == 2);
  let z = 0.32 / max(r, 0.004);
  let depth = z + u.time * 1.6;
  let turn = a / TAU + twist * z * 0.35;
  var c = vec3f(0.0);
  let fog = exp(-z * 0.10) ;
  if (v == 2) {
    let n = fbm(vec2f(cos(turn * TAU), sin(turn * TAU)) * 2.2 + vec2f(depth * 0.55, 0.0));
    let m = fbm(vec2f(sin(turn * TAU * 2.0) * 1.5 + 7.0, depth * 0.9));
    c = mix(u.second.rgb, u.accent.rgb, n * 1.4) * pow(n * 1.5, 2.6) * (0.7 + 1.6 * u.bass);
    c += vec3f(1.0) * pow(m, 7.0) * 9.0 * (0.4 + u.energy);
  } else {
    let sides = select(24.0, 6.0, v == 1);
    let id = floor(depth * 1.5); let f = fract(depth * 1.5);
    let sec = floor(fract(turn) * sides); let g = fract(fract(turn) * sides);
    let b = band(hash(vec2f(sec, id)));
    let w = 0.02 + 0.010 * z;
    let ring = smoothstep(w, 0.0, min(f, 1.0 - f)); let rail = smoothstep(w * 2.0, 0.0, min(g, 1.0 - g));
    let panel = b * b * smoothstep(0.02, 0.12, min(f, 1.0 - f)) * smoothstep(0.03, 0.12, min(g, 1.0 - g));
    let k = tint(hash(vec2f(sec, id) + 5.0));
    c = k * (panel * 1.5 + ring * (0.7 + u.beat) + rail * 0.35);
    // Une onde de lumière part de l'auditeur à chaque temps fort.
    c += u.accent.rgb * exp(-abs(z - (1.0 - u.beat) * 14.0) * 1.2) * u.beat * 0.9;
  }
  c = c * fog + mix(u.accent.rgb, vec3f(1.0), 0.4) * exp(-r * 13.0) * (0.35 + 0.9 * u.bass);
  return dither(film((c + u.back.rgb * 0.12) * u.look.y), in.uv);
}
