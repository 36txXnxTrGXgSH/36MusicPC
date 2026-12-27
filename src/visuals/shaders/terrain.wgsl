// Paysage vu en avançant : le spectre soulève les reliefs.
fn ground(p: vec2f) -> f32 {
  let v = variant(); let side = abs(p.x);
  if (v == 2) {
    let b = 0.10 + 0.55 * u.bass;
    return 0.16 * sin(p.x * 1.3 + u.time * 1.1) * b + 0.22 * sin(p.y * 1.7 - u.time * 0.9 + p.x * 0.4) * b
      + 0.30 * (noise(p * 1.6 + u.time * 0.35) - 0.5) * (0.4 + band(fract(side * 0.12)));
  }
  let valley = smoothstep(0.5, 3.2, side);
  if (valley <= 0.0) { return 0.0; }
  let e = band(clamp(side * 0.13, 0.0, 1.0));
  if (v == 1) { return valley * (fbm(p * 0.55) * 2.5 - 0.35 + 0.9 * e * noise(p * 1.3)); }
  let q = floor(p * 2.0) / 2.0;
  return valley * (noise(q * 1.7) * 1.1 + 1.6 * e * noise(q * 2.3 + 40.0));
}
@fragment fn fs(in: Out) -> @location(0) vec4f {
  let v = variant();
  let p = vec2f((in.uv.x - 0.5) * ratio(), 0.5 - in.uv.y);
  let go = u.time * select(1.7, 0.9, v == 2);
  let ro = vec3f(0.35 * sin(u.time * 0.13), select(1.05, 1.5, v == 1), go);
  let rd = normalize(vec3f(p.x, p.y - 0.10, 0.95));
  // Ciel, étoiles et soleil rayé.
  var sky = mix(u.second.rgb * 0.42, u.back.rgb * 0.25, clamp(p.y * 2.2 + 0.1, 0.0, 1.0));
  sky += step(0.9978, hash(floor(in.uv * u.size / 2.5))) * smoothstep(0.02, 0.3, p.y) * 0.8;
  let sun = p - vec2f(0.0, 0.17); let sr = length(sun); let big = 0.17 + 0.012 * u.beat;
  if (v == 0) {
    let cut = smoothstep(0.0, 0.04, fract(sun.y * 26.0 + u.time * 0.25) - clamp(0.35 - sun.y * 2.6, 0.0, 0.8));
    sky = mix(sky, mix(u.accent.rgb, vec3f(1.0, 0.86, 0.35), clamp(sun.y * 3.0 + 0.45, 0.0, 1.0)), smoothstep(big, big - 0.004, sr) * max(cut, step(0.06, sun.y)));
  } else {
    sky += mix(u.accent.rgb, vec3f(1.0), 0.6) * smoothstep(0.05, 0.045, length(p - vec2f(0.25, 0.30)));
  }
  sky += u.accent.rgb * exp(-max(sr - big, 0.0) * 7.0) * (0.22 + 0.25 * u.bass);
  var t = 0.2; var hit = false; var last = 0.0;
  let steps = i32(96.0 * (0.4 + 0.6 * u.shape.z));
  for (var i = 0; i < steps; i++) {
    let q = ro + rd * t;
    let h = q.y - ground(q.xz);
    if (h < 0.002 * t) { hit = true; break; }
    last = t; t += max(h * 0.42, 0.012 * t);
    if (t > 26.0 || (q.y > 3.2 && rd.y > 0.0)) { break; }
  }
  var c = sky;
  if (hit) {
    var lo = last; var hi = t;
    for (var i = 0; i < 5; i++) { let m = 0.5 * (lo + hi); let q = ro + rd * m; if (q.y < ground(q.xz)) { hi = m; } else { lo = m; } }
    t = hi; let q = ro + rd * t;
    let e = 0.02 + 0.004 * t;
    let n = normalize(vec3f(ground(q.xz - vec2f(e, 0.0)) - ground(q.xz + vec2f(e, 0.0)), 2.0 * e, ground(q.xz - vec2f(0.0, e)) - ground(q.xz + vec2f(0.0, e))));
    let fog = exp(-t * t * 0.008);
    if (v == 0) {
      let g = abs(fract(q.xz * 2.0) - 0.5) * -1.0 + 0.5;
      let w = 0.012 + 0.004 * t;
      let line = max(smoothstep(w, 0.0, g.x), smoothstep(w * (1.0 + 2.0 * abs(rd.z / min(rd.y, -0.05)) * 0.12), 0.0, g.y));
      let high = clamp(q.y * 0.8, 0.0, 1.0);
      c = u.back.rgb * 0.22 + tint(high) * (line * (0.9 + 0.8 * u.beat) + exp(-min(g.x, g.y) * 22.0) * 0.16 + high * 0.10);
    } else if (v == 1) {
      let sunlight = clamp(dot(n, normalize(vec3f(0.5, 0.55, 0.65))), 0.0, 1.0);
      let snow = smoothstep(0.75, 1.15, q.y + 0.3 * noise(q.xz * 6.0)) * smoothstep(0.45, 0.75, n.y);
      c = mix(mix(u.back.rgb, u.second.rgb, 0.45) * 0.6, vec3f(0.92, 0.95, 1.0), snow) * (0.12 + sunlight);
      c += u.accent.rgb * band(clamp(q.y * 0.6, 0.0, 1.0)) * smoothstep(0.05, 0.0, abs(fract(q.y * 5.0) - 0.5) - 0.02) * 0.35;
    } else {
      let r = reflect(rd, n); let fres = pow(1.0 - clamp(-dot(rd, n), 0.0, 1.0), 4.0);
      let glit = pow(clamp(dot(r, normalize(vec3f(0.25, 0.40, 1.0))), 0.0, 1.0), 60.0);
      c = u.back.rgb * 0.35 + u.second.rgb * (0.10 + 0.25 * clamp(q.y * 2.0 + 0.4, 0.0, 1.0)) + mix(u.accent.rgb, vec3f(1.0), 0.4) * (fres * 0.55 + glit * 1.4);
    }
    c = mix(sky, c, fog);
  }
  return dither(film(c * u.look.y), in.uv);
}
