fn ribbons(in: Out) -> vec4f {
  var c = u.back.rgb * 0.7;
  let edge = sin(in.uv.x * 3.14159);
  for (var i = 0; i < 6; i++) {
    let k = f32(i) / 5.0;
    let phase = u.time * (0.35 + k * 0.25) + k * 2.4;
    let swell = sin(in.uv.x * (3.0 + k * 2.0) + phase) * (0.05 + 0.10 * u.bass);
    let y = 0.5 + swell + wave(in.uv.x) * edge * (0.42 - 0.3 * k) + (k - 0.5) * 0.10;
    let d = abs(in.uv.y - y) * u.size.y;
    let tint = mix(u.accent.rgb, u.second.rgb, k);
    c += tint * (1.6 / (1.0 + d * 0.9) + exp(-d * 0.025) * 0.10 * (0.5 + u.energy)) * (1.0 - k * 0.45);
  }
  c *= 0.75 + 0.25 * edge;
  return dither(c + u.accent.rgb * u.beat * 0.03, in.uv);
}

fn scope(uv: vec2f) -> vec3f {
  let g = abs(fract(uv * vec2f(10.0, 8.0)) - 0.5) * u.size / vec2f(10.0, 8.0);
  let grid = smoothstep(1.2, 0.0, min(u.size.x / 20.0 - g.x, u.size.y / 16.0 - g.y));
  // Distance au segment voisin : le trait garde son épaisseur dans les pentes.
  let e = 1.5 / u.size.x;
  let y = wave(uv.x) * 0.40; let slope = (wave(uv.x + e) - wave(uv.x - e)) * 0.40 * u.size.y / 3.0;
  let d = abs(uv.y - 0.5 - y) * u.size.y / sqrt(1.0 + slope * slope);
  let c = u.accent.rgb;
  return c * grid * 0.12 + c * (exp(-d * d * 0.25) * 1.3 + exp(-d * 0.10) * 0.30) + vec3f(exp(-d * d * 0.9)) * 0.6;
}
fn ridges(uv: vec2f) -> vec3f {
  var c = u.back.rgb * 0.3;
  for (var i = 0; i < 26; i++) {
    let k = f32(i) / 25.0;
    let x = (uv.x - 0.5) * (1.55 - 0.45 * k) ;
    let w = exp(-x * x * 16.0);
    let b = band(fract(abs(x) * 1.4 + hash(vec2f(k * 40.0, 3.0)) * 0.35));
    let n = noise(vec2f(x * 26.0 + k * 91.0, u.time * 0.6 + k * 7.0));
    let y = 0.20 + 0.68 * k - w * (0.03 + 0.26 * b * (0.35 + n)) - 0.012 * n * w;
    let d = (uv.y - y) * u.size.y;
    let edge = smoothstep(0.62, 0.5, abs(x));
    c = mix(c, u.back.rgb * 0.3, smoothstep(0.0, 1.5, d) * edge);
    c += tint(k + b * w * 0.4) * (exp(-d * d * 0.45) + exp(-abs(d) * 0.13) * 0.12) * edge * (0.45 + 0.9 * w);
  }
  return c;
}
fn rings(uv: vec2f) -> vec3f {
  let p = (uv - 0.5) * vec2f(ratio(), 1.0) / min(ratio(), 1.0);
  var c = vec3f(0.0);
  for (var i = 0; i < 5; i++) {
    let k = f32(i) / 5.0;
    let q = rot(u.time * (0.10 + 0.08 * k) * (1.0 - 2.0 * f32(i % 2))) * p;
    let a = atan2(q.y, q.x) / TAU + 0.5;
    let r = 0.15 + 0.055 * f32(i) + 0.02 * u.beat + wave(a) * sin(a * 3.14159) * (0.09 - 0.012 * f32(i));
    let d = abs(length(p) - r) * u.size.y;
    c += tint(1.0 - k) * (1.5 / (1.0 + d * 0.8) + exp(-d * 0.05) * 0.14) * (1.0 - 0.5 * k);
  }
  return c;
}
@fragment fn fs(in: Out) -> @location(0) vec4f {
  let b = u.back.rgb * 0.6 * vignette(in.uv, 0.5);
  switch variant() {
    case 1: { return dither(b + scope(in.uv) * u.look.y, in.uv); }
    case 2: { return dither(ridges(in.uv) * u.look.y, in.uv); }
    case 3: { return dither(b + rings(in.uv) * u.look.y, in.uv); }
    default: { return ribbons(in) * vec4f(vec3f(u.look.y), 1.0); }
  }
}
