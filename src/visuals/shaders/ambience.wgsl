fn clouds(in: Out) -> vec4f {
  let p = in.uv * vec2f(u.size.x / u.size.y, 1.0) * 1.35;
  let t = u.time * 0.045;
  let q = vec2f(fbm(p + t), fbm(p + vec2f(5.2, 1.3) - t));
  let r = vec2f(fbm(p + 3.0 * q + vec2f(1.7, 9.2) + t * 1.4), fbm(p + 3.0 * q + vec2f(8.3, 2.8)));
  let v = fbm(p + 2.6 * r);
  var c = mix(u.back.rgb * 0.45, u.accent.rgb, smoothstep(0.25, 0.85, v) * (0.55 + 0.3 * u.bass));
  c = mix(c, u.second.rgb, smoothstep(0.35, 0.9, r.x) * 0.45);
  c += u.accent.rgb * smoothstep(0.55, 0.95, q.y) * 0.18 * (0.5 + u.energy);
  c *= 1.0 - 0.55 * pow(distance(in.uv, vec2f(0.5)) * 1.3, 2.0);
  return dither(c * (0.92 + 0.10 * u.beat), in.uv);
}

fn aurora(uv: vec2f) -> vec3f {
  var c = mix(u.back.rgb * 0.7, vec3f(0.0), uv.y * 0.6);
  let s = hash(floor(uv * u.size / 3.0)); c += step(0.9975, s) * (0.3 + 0.5 * uv.y) * (1.0 - uv.y);
  for (var i = 0; i < 4; i++) {
    let k = f32(i);
    let x = uv.x * (1.4 + 0.3 * k) + k * 3.7;
    let base = 0.62 - 0.10 * k + 0.16 * (fbm(vec2f(x * 1.3 + u.time * 0.05, k * 5.0 + u.time * 0.03)) - 0.4);
    let h = (base - uv.y);
    let curtain = 0.45 + 0.55 * noise(vec2f(x * 26.0 + 5.0 * fbm(vec2f(x * 2.0, u.time * 0.1)), u.time * 0.4));
    let v = 0.35 + 1.1 * band(fract(x * 0.4));
    c += mix(u.accent.rgb, u.second.rgb, clamp(h * 2.6, 0.0, 1.0)) * smoothstep(-0.03, 0.02, h) * exp(-max(h, 0.0) * 5.2) * curtain * v * 0.75;
  }
  return c;
}
fn lava(uv: vec2f) -> vec3f {
  let p = (uv - 0.5) * vec2f(ratio(), 1.0);
  var f = 0.0; var hue_ = 0.0;
  for (var i = 0; i < 13; i++) {
    let k = f32(i); let h = hash(vec2f(k, 4.0)); let g = hash(vec2f(k, 8.0));
    let t = u.time * (0.10 + 0.10 * h) + g * 20.0;
    let q = vec2f((g - 0.5) * ratio() * 0.95 + 0.07 * sin(t * 1.7), 0.58 * sin(t));
    let r = 0.045 + 0.055 * h + 0.05 * band(h);
    let d = r * r / (dot(p - q, p - q) + 0.0006); f += d; hue_ += d * h;
  }
  let m = smoothstep(0.92, 1.10, f);
  let c = mix(u.second.rgb, u.accent.rgb, clamp(hue_ / max(f, 0.001) + uv.y - 0.4, 0.0, 1.0));
  let shine = smoothstep(1.0, 2.6, f);
  return u.back.rgb * (0.5 + 0.5 * uv.y) + c * (exp(-max(1.0 - f, 0.0) * 4.0) * 0.28 + m * (0.55 + 0.45 * shine));
}
fn dunes(uv: vec2f) -> vec3f {
  var c = mix(u.accent.rgb * 0.55 + 0.10, u.second.rgb * 0.75 + 0.12, uv.y * 1.3);
  let s = vec2f(0.68, 0.30); let d = distance((uv - s) * vec2f(ratio(), 1.0), vec2f(0.0));
  c += (smoothstep(0.075 + 0.006 * u.beat, 0.07, d) * 0.8 + exp(-d * 6.0) * 0.35) * vec3f(1.0, 0.95, 0.85);
  for (var i = 0; i < 6; i++) {
    let k = f32(i) / 5.0;
    let x = uv.x * (2.6 - 1.4 * k) * ratio() + u.time * (0.02 + 0.09 * k) + k * 13.0;
    let y = 0.42 + 0.52 * k - 0.17 * fbm(vec2f(x, k * 7.0)) - 0.05 * u.bass * (1.0 - k) * sin(x * 3.0);
    let f = smoothstep(0.0, 1.5, (uv.y - y) * u.size.y);
    let ink = mix(mix(u.accent.rgb, u.second.rgb, k) * 0.7, u.back.rgb * 0.35, 0.15 + 0.85 * k);
    c = mix(c, ink + u.accent.rgb * 0.10 * exp(-(uv.y - y) * 16.0), f);
  }
  return c;
}
@fragment fn fs(in: Out) -> @location(0) vec4f {
  switch variant() {
    case 1: { return dither(film(aurora(in.uv) * u.look.y), in.uv); }
    case 2: { return dither(lava(in.uv) * u.look.y, in.uv); }
    case 3: { return dither(dunes(in.uv) * (0.6 + 0.4 * u.look.y) * vignette(in.uv, 0.25), in.uv); }
    default: { return clouds(in) * vec4f(vec3f(u.look.y), 1.0); }
  }
}
