fn segments(in: Out) -> vec4f {
  let n = clamp(floor(u.size.x / 14.0), 24.0, 96.0);
  let x = in.uv.x * n; let id = floor(x); let f = fract(x);
  let v = band((id + 0.5) / n);
  let base = 0.74;
  let bar = smoothstep(0.08, 0.14, f) * smoothstep(0.92, 0.86, f);
  var c = u.back.rgb * (1.0 - 0.35 * distance(in.uv, vec2f(0.5)));
  let tint = mix(u.second.rgb, u.accent.rgb, (id + 0.5) / n);
  if (in.uv.y < base) {
    let h = (base - in.uv.y) / base;
    let top = v * 0.94;
    let lit = step(h, top);
    // Segments, comme sur un afficheur de chaîne hi-fi.
    let seg = smoothstep(0.0, 0.25, fract(h * u.size.y * base / 9.0));
    c += tint * bar * lit * seg * (0.45 + 0.75 * h / max(top, 0.05));
    c += tint * exp(-abs(h - top) * 26.0) * v * 0.35;
  } else {
    let h = (in.uv.y - base) / (1.0 - base);
    let lit = step(h, v * 0.9);
    c += tint * bar * lit * 0.28 * (1.0 - h);
  }
  c += u.accent.rgb * u.beat * 0.05;
  return dither(c, in.uv);
}

// Barres rondes qui partent du milieu.
fn mirror(uv: vec2f) -> vec3f {
  let n = clamp(floor(u.size.x / 16.0), 20.0, 90.0);
  let x = uv.x * n; let id = floor(x);
  let v = band(abs((id + 0.5) / n * 2.0 - 1.0) * 0.95);
  let w = u.size.x / n;
  let h = max(v * 0.40 * u.size.y, w * 0.2);
  let p = vec2f((fract(x) - 0.5) * w, (uv.y - 0.5) * u.size.y);
  let d = length(vec2f(p.x, max(abs(p.y) - h, 0.0))) - w * 0.28;
  let c = tint(abs(uv.x * 2.0 - 1.0));
  return c * (smoothstep(1.0, -1.0, d) * (0.6 + 0.6 * v) + exp(-max(d, 0.0) * 0.12) * 0.25 * v);
}
fn wheel(uv: vec2f) -> vec3f {
  let p = (uv - 0.5) * vec2f(ratio(), 1.0) / min(ratio(), 1.0);
  let r = length(p); let a = atan2(p.x, -p.y) / TAU + 0.5;
  let n = 120.0; let id = floor(a * n); let f = abs(fract(a * n) - 0.5);
  let v = loopband((id + 0.5) / n);
  let base = 0.20 + 0.012 * u.beat;
  let px = 1.0 / u.size.y;
  let bar = smoothstep(0.32 + px * 40.0, 0.30, f);
  let out = step(base, r) * step(r, base + 0.006 + v * 0.24);
  let inner = step(r, base - 0.008) * step(base - 0.012 - v * 0.07, r);
  let c = mix(u.accent.rgb, u.second.rgb, abs(a * 2.0 - 1.0));
  var o = c * bar * (out * (0.7 + (r - base) * 2.0) + inner * 0.35);
  o += c * exp(-abs(r - base) * 26.0) * (0.10 + 0.30 * u.bass);
  return o + u.accent.rgb * 0.10 * u.beat * exp(-r * 7.0);
}
fn hills(uv: vec2f) -> vec3f {
  var c = vec3f(0.0);
  for (var i = 3; i >= 0; i--) {
    let k = f32(i) / 3.0;
    let x = fract(uv.x * 0.5 + 0.25 + 0.04 * sin(u.time * 0.2 + k * 4.0)) ;
    let s = 0.012;
    let v = (band(x - s) + band(x) * 2.0 + band(x + s)) * 0.25 * (0.80 - 0.42 * k);
    let y = 0.80 - 0.10 * k - v * 0.62;
    let d = (uv.y - y) * u.size.y;
    let t = tint(1.0 - k);
    c = mix(c, t * (0.16 + 0.42 * (1.0 - k)) * (1.0 - clamp((uv.y - y) * 1.5, 0.0, 0.85)), smoothstep(-1.0, 1.0, d));
    c += t * (exp(-abs(d) * 0.35) * 0.8 + exp(-abs(d) * 0.05) * 0.12);
  }
  return c;
}
fn dots(uv: vec2f) -> vec3f {
  let cell = clamp(u.size.y / 34.0, 7.0, 22.0);
  let n = floor(u.size / cell); let q = uv * n; let id = floor(q);
  let v = band((id.x + 0.5) / n.x) * 0.92;
  let h = 1.0 - (id.y + 0.5) / n.y;
  let d = length(fract(q) - 0.5);
  let lit = smoothstep(0.02, -0.02, h - v);
  let c = mix(u.second.rgb, u.accent.rgb, h * 1.2);
  let head = exp(-abs(h - v) * n.y * 0.8);
  return c * smoothstep(0.42, 0.30, d) * (0.05 + lit * (0.4 + 0.6 * h) + head * 0.9) + c * lit * 0.05;
}
@fragment fn fs(in: Out) -> @location(0) vec4f {
  let b = u.back.rgb * vignette(in.uv, 0.4);
  switch variant() {
    case 1: { return dither(b + mirror(in.uv) * u.look.y, in.uv); }
    case 2: { return dither(b + wheel(in.uv) * u.look.y, in.uv); }
    case 3: { return dither(b + hills(in.uv) * u.look.y, in.uv); }
    case 4: { return dither(b + dots(in.uv) * u.look.y, in.uv); }
    default: { return segments(in) * vec4f(vec3f(u.look.y), 1.0); }
  }
}
