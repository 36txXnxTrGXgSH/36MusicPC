fn fire(uv: vec2f) -> vec3f {
  let y = 1.0 - uv.y; let x = uv.x * ratio();
  let push = 0.26 + 0.42 * band(abs(uv.x * 2.0 - 1.0) * 0.8) + 0.25 * u.beat;
  var q = vec2f(x * 2.6, y * 1.9 - u.time * 1.1);
  q += 0.55 * vec2f(fbm(q * 1.3 + u.time * 0.2), fbm(q * 1.1 + 8.0)) ;
  let n = fbm(q * 1.5);
  let f = clamp(n * 1.7 - y / push * 0.62 - 0.12, 0.0, 1.0);
  var c = u.second.rgb * smoothstep(0.02, 0.35, f) * 0.75 + u.accent.rgb * smoothstep(0.22, 0.62, f) * 0.8 + vec3f(1.0, 0.95, 0.8) * smoothstep(0.62, 1.0, f) * 0.7;
  for (var i = 0; i < i32(26.0 * u.shape.z); i++) {
    let h = hash(vec2f(f32(i), 2.0)); let g = hash(vec2f(f32(i), 6.0)); let t = fract(h + u.time * (0.10 + 0.18 * g));
    let s = vec2f(g * ratio() + 0.06 * sin(u.time * 2.0 + h * 40.0) * t, t);
    let d = distance(vec2f(x, y), s); c += mix(u.accent.rgb, vec3f(1.0), 0.4) * (1.0 - t) * 0.00003 / (d * d + 0.00001);
  }
  return c;
}
fn bolts(uv: vec2f) -> vec3f {
  let p = (uv - 0.5) * vec2f(ratio(), 1.0); var c = u.second.rgb * 0.22 * fbm(p * 3.0 + vec2f(u.time * 0.12, 0.0)) * (0.4 + 1.2 * u.beat);
  for (var i = 0; i < 5; i++) {
    let k = f32(i); let seed = floor(u.time * (2.2 + k * 0.6) + k * 3.0) + u.subject.w * 7.0;
    let live = pow(1.0 - fract(u.time * (2.2 + k * 0.6) + k * 3.0), 1.6) * (0.15 + 1.6 * band(k * 0.16) + 0.6 * u.beat);
    let a = (hash(vec2f(seed, k)) - 0.5) * 1.1 + select(0.0, 1.5708, i % 2 == 1);
    let q = rot(a) * p; var off = 0.0; var amp = 0.20; var fr = 2.2;
    for (var j = 0; j < 5; j++) { off += amp * (noise(vec2f(q.y * fr + seed * 3.7, f32(j) * 9.0 + k)) - 0.5) * 2.0; amp *= 0.52; fr *= 2.1; }
    let d = abs(q.x - off) * u.size.y;
    c += (mix(u.accent.rgb, vec3f(1.0), 0.65) * 2.2 / (1.0 + d * d * 0.35) + u.accent.rgb * exp(-d * 0.035) * 0.45) * live;
  }
  return c;
}
fn ink(uv: vec2f) -> vec3f {
  var p = uv * vec2f(ratio(), 1.0) * 1.6; let t = u.time * 0.10;
  for (var i = 0; i < 5; i++) {
    let k = f32(i) + 1.0;
    p += vec2f(sin(p.y * 1.7 * k * 0.6 + t * 3.0 + k), cos(p.x * 1.5 * k * 0.6 - t * 2.6)) * (0.42 + 0.20 * u.bass) / k;
  }
  let a = 0.5 + 0.5 * sin(p.x * 2.4 + p.y); let b = 0.5 + 0.5 * sin(p.y * 3.1 - p.x * 0.7 + 1.0);
  var c = mix(u.back.rgb * 0.5, u.second.rgb, a * a); c = mix(c, u.accent.rgb, pow(b, 2.5));
  let gloss = pow(0.5 + 0.5 * sin(p.x * 7.0 + p.y * 6.0), 14.0);
  return c * (0.75 + 0.5 * u.energy) + gloss * 0.30;
}
fn plasma(uv: vec2f) -> vec3f {
  let p = (uv - 0.5) * vec2f(ratio(), 1.0); let r = length(p); var c = vec3f(0.0);
  let R = 0.36 + 0.015 * u.beat;
  if (r < R) {
    let z = sqrt(R * R - r * r); let a = atan2(p.y, p.x);
    for (var i = 0; i < 9; i++) {
      let k = f32(i); let v = band(k / 9.0);
      let to = k * 0.698 + 0.9 * sin(u.time * 0.23 + k * 1.9) + u.time * 0.12;
      let bend = (noise(vec2f(r * 9.0 - u.time * 2.2, k * 11.0)) - 0.5) * 1.1 * r / R;
      let da = abs(fract((a - to - bend) / TAU + 0.5) - 0.5) * TAU * r * u.size.y;
      c += (mix(u.accent.rgb, vec3f(1.0), 0.6) * 1.3 / (1.0 + da * da * 0.25) + u.second.rgb * exp(-da * 0.06) * 0.45) * (0.12 + 1.3 * v);
    }
    c += mix(u.accent.rgb, vec3f(1.0), 0.5) * exp(-r * 26.0) * 1.6 + u.second.rgb * 0.10 * (1.0 - z / R);
  }
  c += u.accent.rgb * exp(-abs(r - R) * 60.0) * 0.45 + u.accent.rgb * exp(-max(r - R, 0.0) * 8.0) * 0.12 * (0.5 + u.bass);
  return c;
}
@fragment fn fs(in: Out) -> @location(0) vec4f {
  let b = u.back.rgb * 0.18; var c = vec3f(0.0);
  switch variant() {
    case 1: { c = bolts(in.uv); }
    case 2: { return dither(ink(in.uv) * u.look.y * vignette(in.uv, 0.35), in.uv); }
    case 3: { c = plasma(in.uv); }
    default: { c = fire(in.uv); }
  }
  return dither(film(b + c * u.look.y), in.uv);
}
