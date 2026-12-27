fn field_(uv: vec2f) -> vec3f {
  let q = uv * u.size / 5.0; let h = hash(floor(q)); let d = length(fract(q) - 0.5);
  return mix(vec3f(1.0), tint(fract(h * 90.0)), 0.4) * step(0.992, h) * smoothstep(0.35, 0.0, d) * (0.4 + 0.6 * sin(u.time * 2.0 + h * 900.0));
}
fn spiral(p0: vec2f) -> vec3f {
  let q = rot(0.35) * p0; let p = vec2f(q.x, q.y * 2.1); let r = length(p) + 0.0001; let a = atan2(p.y, p.x);
  let arm = a * 2.0 + log(r) * 5.2 - u.time * 0.35; let w = pow(0.5 + 0.5 * cos(arm), 2.2);
  let dust = fbm(vec2f(cos(a), sin(a)) * r * 9.0 + vec2f(log(r) * 3.0, u.time * 0.04));
  let v = band(clamp(r * 1.25, 0.0, 1.0)); let fall = exp(-r * 4.0);
  var c = mix(u.accent.rgb, u.second.rgb, clamp(r * 2.0, 0.0, 1.0)) * w * dust * fall * (1.6 + 4.0 * v);
  let g = rot(-u.time * 0.18 / (0.3 + r)) * p * 46.0; let h = hash(floor(g)); let d = length(fract(g) - 0.5);
  c += mix(vec3f(1.0), tint(h), 0.4) * step(0.80, h) * smoothstep(0.30, 0.0, d) * (0.25 + w) * fall * (0.7 + 2.6 * v);
  return c + mix(vec3f(1.0, 0.92, 0.8), u.accent.rgb, 0.3) * exp(-r * 13.0) * (1.3 + 0.9 * u.beat);
}
fn nebula(p: vec2f) -> vec3f {
  var c = vec3f(0.0);
  for (var i = 0; i < 5; i++) {
    let k = f32(i); let z = 1.0 + k * 0.45; let q = p * z * 1.5 + vec2f(u.time * 0.025 * z, k * 7.1);
    let w = vec2f(fbm(q + 3.0), fbm(q + 9.0)); let n = fbm(q * 1.4 + w * 1.7);
    let d = smoothstep(0.42, 0.85, n) * (0.7 + 1.3 * band(k * 0.18));
    c += mix(u.second.rgb, u.accent.rgb, w.x * 1.5 - 0.2) * d * (0.75 - 0.10 * k) + vec3f(1.0) * pow(d, 6.0) * 0.2;
  }
  return c;
}
fn hole(p0: vec2f) -> vec3f {
  // Rayons courbés par une masse, à travers un disque de matière.
  var ro = vec3f(0.0, 0.55, -4.2); var rd = normalize(vec3f(p0.x, -p0.y - 0.13, 1.1)); var c = vec3f(0.0); var free = 1.0;
  var q = ro; var v = rd;
  for (var i = 0; i < 90; i++) {
    let r2 = dot(q, q); let r = sqrt(r2);
    if (r < 0.42) { return c; }
    if (r > 6.0 && i > 20) { break; }
    let s = clamp(r * 0.11, 0.03, 0.22); v = normalize(v - q * (0.62 / (r2 * r)) * s); let n = q + v * s;
    if (q.y * n.y < 0.0) {
      let h = mix(q, n, abs(q.y) / (abs(q.y) + abs(n.y))); let d = length(h.xz);
      if (d > 0.75 && d < 2.6) {
        let a = atan2(h.z, h.x) + u.time * 1.4 / pow(d, 1.5); let k = (d - 0.75) / 1.85;
        let g = noise(vec2f(d * 13.0, 3.0)) * 0.6 + 0.8 * fbm(vec2f(cos(a), sin(a)) * d * 2.2 + 5.0);
        let hot = mix(mix(vec3f(1.0, 0.95, 0.85), u.accent.rgb, smoothstep(0.0, 0.35, k)), u.second.rgb, smoothstep(0.3, 1.0, k));
        let doppler = 1.0 + 0.55 * h.x / d;
        c += free * hot * g * (1.0 - k) * (0.8 + 2.2 * band(k * 0.8)) * doppler * 1.25; free *= 0.55;
      }
    }
    q = n;
  }
  return c + field_(v.xy * 0.5 + 0.5) * free;
}
@fragment fn fs(in: Out) -> @location(0) vec4f {
  let p = (in.uv - 0.5) * vec2f(ratio(), 1.0) / min(ratio(), 1.0); var c = vec3f(0.0);
  switch variant() {
    case 1: { c = nebula(p) + field_(in.uv); }
    case 2: { c = hole(p); }
    default: { c = spiral(p) + field_(in.uv) * 0.7; }
  }
  return dither(film(c * u.look.y + u.back.rgb * 0.10), in.uv);
}
