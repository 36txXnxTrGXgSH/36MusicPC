fn smin(a: f32, b: f32, k: f32) -> f32 { let h = max(k - abs(a - b), 0.0) / k; return min(a, b) - h * h * k * 0.25; }
fn shape(q: vec3f) -> f32 {
  let v = variant(); var p = q;
  if (v == 3) {
    var d = 9.0;
    for (var i = 0; i < 7; i++) {
      let k = f32(i); let t = u.time * (0.35 + 0.07 * k) + k * 2.4;
      let c = vec3f(sin(t), cos(t * 1.3), sin(t * 0.7 + k)) * (0.62 + 0.25 * u.bass);
      d = smin(d, length(p - c) - 0.24 - 0.22 * band(k / 7.0), 0.45);
    }
    return d;
  }
  let a = rot(u.time * 0.27); let b = rot(u.time * 0.19);
  let xz = a * p.xz; p = vec3f(xz.x, p.y, xz.y); let yz = b * p.yz; p = vec3f(p.x, yz.x, yz.y);
  if (v == 1) {
    // Cristal : octaèdre replié, dont les facettes suivent le spectre.
    var s = 1.0; var d = 9.0;
    for (var i = 0; i < 3; i++) {
      let e = abs(p); d = min(d, (e.x + e.y + e.z - 0.95 - 0.25 * band(f32(i) * 0.22)) * 0.577 * s);
      p = e - vec3f(0.62, 0.62, 0.62) * (0.9 + 0.12 * u.beat); let w = rot(0.6) * p.xy; p = vec3f(w.x, w.y, p.z) * 1.8; s /= 1.8;
    }
    return d;
  }
  if (v == 2) {
    let r = length(p.xz); let t = atan2(p.z, p.x);
    let w = rot(t * 1.5 + u.time * 0.4) * vec2f(r - 0.85, p.y);
    let q2 = abs(w) - vec2f(0.24, 0.0);
    return (length(vec2f(q2.x, w.y)) - 0.10 - 0.09 * loopband(t / TAU + 0.5)) * 0.6;
  }
  let n = normalize(p + 0.0001);
  let e = band(clamp(0.5 + 0.5 * n.y, 0.0, 1.0) * 0.7);
  let bump = sin(n.x * 8.0 + u.time) * sin(n.y * 9.0 - u.time * 1.2) * sin(n.z * 8.0 + u.time * 0.7);
  return (length(p) - 0.82 - 0.10 * u.beat - bump * (0.05 + 0.38 * e)) * 0.55;
}
@fragment fn fs(in: Out) -> @location(0) vec4f {
  let p = (in.uv - 0.5) * vec2f(ratio(), -1.0) / min(ratio(), 1.0);
  let ro = vec3f(0.0, 0.0, -3.1); let rd = normalize(vec3f(p, 1.25));
  let glowback = exp(-length(p) * 2.6);
  var c = u.back.rgb * 0.35 + mix(u.second.rgb, u.accent.rgb, 0.3 + 0.4 * sin(u.time * 0.2)) * glowback * (0.16 + 0.30 * u.bass);
  var t = 1.2; var near = 9.0; var hit = false;
  for (var i = 0; i < i32(80.0 * (0.4 + 0.6 * u.shape.z)); i++) {
    let d = shape(ro + rd * t); near = min(near, d);
    if (d < 0.0015) { hit = true; break; }
    t += d; if (t > 5.5) { break; }
  }
  if (hit) {
    let q = ro + rd * t; let e = vec2f(0.002, -0.002);
    let n = normalize(e.xyy * shape(q + e.xyy) + e.yyx * shape(q + e.yyx) + e.yxy * shape(q + e.yxy) + e.xxx * shape(q + e.xxx));
    let r = reflect(rd, n);
    // Reflets d'un studio imaginaire, aux couleurs choisies.
    let soft = smoothstep(0.15, 0.9, r.y); let strip = smoothstep(0.10, 0.0, abs(fract(r.x * 1.5 + r.y * 0.4 + u.time * 0.05) - 0.5) - 0.06);
    let fres = pow(1.0 - clamp(-dot(rd, n), 0.0, 1.0), 3.0);
    let k = clamp(0.5 + 0.5 * n.y + 0.25 * n.x, 0.0, 1.0);
    c = tint(k) * (0.10 + 0.45 * clamp(dot(n, normalize(vec3f(-0.5, 0.8, -0.6))), 0.0, 1.0));
    c += mix(tint(1.0 - k), vec3f(1.0), 0.45) * (soft * 0.35 + strip * 0.55) + u.accent.rgb * fres * (0.7 + u.beat);
  } else {
    c += u.accent.rgb * exp(-near * 9.0) * (0.12 + 0.35 * u.beat);
  }
  return dither(film(c * u.look.y), in.uv);
}
