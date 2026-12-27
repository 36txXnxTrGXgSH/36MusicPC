fn stars(in: Out) -> vec4f {
  let p = (in.uv - 0.5) * vec2f(u.size.x / u.size.y, 1.0);
  let r = length(p); let a = atan2(p.y, p.x);
  var c = u.back.rgb * 0.5 + u.second.rgb * 0.10 * exp(-r * 3.0) * (0.6 + u.energy);
  for (var l = 0; l < 7; l++) {
    let z = fract(f32(l) / 7.0 + u.time * 0.055);
    let scale = mix(16.0, 1.2, z);
    let turn = u.time * 0.05 + f32(l);
    let q = mat2x2f(cos(turn), sin(turn), -sin(turn), cos(turn)) * p * scale + f32(l) * 13.7;
    let cell = floor(q); let f = fract(q) - 0.5;
    let h = hash(cell);
    let off = vec2f(hash(cell + 3.1), hash(cell + 7.7)) * 0.6 - 0.3;
    let v = band(h);
    let size = 0.012 + 0.075 * v * v;
    let d = length(f - off);
    let fade = smoothstep(0.0, 0.25, z) * smoothstep(1.0, 0.75, z);
    let tint = mix(u.accent.rgb, u.second.rgb, hash(cell + 1.9));
    c += tint * fade * step(0.35, h) * (size * size / (d * d + 0.0004)) * (0.25 + v);
  }
  // Anneau central, dessiné par le spectre.
  let ring = 0.17 + 0.10 * band(abs(a) / 3.14159) + 0.03 * u.beat;
  let d = abs(r - ring) * u.size.y;
  c += mix(u.second.rgb, u.accent.rgb, abs(a) / 3.14159) * (1.4 / (1.0 + d * 0.7) + exp(-d * 0.05) * 0.22);
  return dither(1.0 - exp(-c * 1.25), in.uv);
}

fn warp(p: vec2f) -> vec3f {
  var c = vec3f(0.0);
  let r = length(p); let a = atan2(p.y, p.x) / TAU + 0.5;
  for (var l = 0; l < 4; l++) {
    let n = 60.0 + 40.0 * f32(l);
    let id = floor(a * n); let h = hash(vec2f(id, f32(l) * 9.0));
    let z = fract(h * 7.0 + u.time * (0.25 + 0.35 * h));
    let at = z * z * 1.3; let len = 0.03 + 0.35 * at * (0.35 + u.bass);
    let side = abs(fract(a * n) - 0.5) * r * TAU / n * u.size.y;
    let s = smoothstep(at - len, at, r) * smoothstep(at + 0.004, at, r);
    c += mix(tint(h), vec3f(1.0), 0.35) * s * exp(-side * side * 0.35) * (0.3 + 1.4 * band(h)) * smoothstep(0.0, 0.08, r);
  }
  return c + u.accent.rgb * exp(-r * 9.0) * (0.35 + 0.9 * u.beat);
}
fn fireflies(p: vec2f) -> vec3f {
  var c = u.second.rgb * 0.10 * smoothstep(0.9, 0.0, distance(p, vec2f(0.0, 0.6)));
  for (var i = 0; i < i32(46.0 * (0.3 + 0.7 * u.shape.z)); i++) {
    let h = vec3f(hash(vec2f(f32(i), 1.0)), hash(vec2f(f32(i), 2.0)), hash(vec2f(f32(i), 3.0)));
    let t = u.time * (0.10 + 0.12 * h.z);
    let q = vec2f((h.x - 0.5) * ratio() * 1.1 + 0.10 * sin(t * 5.0 + h.y * 30.0),
                  0.62 - 1.24 * fract(h.y + t * 0.45) + 0.05 * sin(t * 7.0 + h.x * 20.0));
    let d = distance(p, q); let z = 0.4 + h.z;
    let blink = 0.35 + 0.65 * pow(0.5 + 0.5 * sin(u.time * (1.0 + 2.0 * h.x) + h.y * 50.0), 2.0);
    let v = blink * (0.35 + 1.5 * band(h.x));
    c += tint(h.z) * v * z * (0.00012 / (d * d + 0.00006) + 0.05 * exp(-d * 26.0));
  }
  return c;
}
fn vortex(p: vec2f) -> vec3f {
  var c = vec3f(0.0); let r = length(p) + 0.001;
  let a = atan2(p.y, p.x) + 0.9 / (r + 0.12) - u.time * 0.6;
  for (var l = 0; l < 5; l++) {
    let k = f32(l);
    let q = vec2f(a * 3.8197 + k * 5.3, log(r) * (5.0 + k) + u.time * (0.5 + 0.12 * k));
    let id = floor(q); let wrapped = vec2f(id.x - 24.0 * floor(id.x / 24.0), id.y);
    let h = hash(wrapped + k * 31.0); let f = fract(q) - 0.5;
    let d = length(f - vec2f(h - 0.5, fract(h * 9.0) - 0.5) * 0.6);
    c += tint(h) * step(0.45, h) * 0.006 / (d * d + 0.004) * (0.25 + 1.3 * band(h)) * smoothstep(0.0, 0.12, r);
  }
  return c * 0.6 + u.accent.rgb * exp(-r * 12.0) * (0.6 + u.beat);
}
@fragment fn fs(in: Out) -> @location(0) vec4f {
  let p = (in.uv - 0.5) * vec2f(ratio(), 1.0);
  let b = u.back.rgb * 0.45 * vignette(in.uv, 0.5);
  switch variant() {
    case 1: { return dither(film(b + warp(p) * u.look.y), in.uv); }
    case 2: { return dither(film(b + fireflies(p) * u.look.y), in.uv); }
    case 3: { return dither(film(b + vortex(p) * u.look.y), in.uv); }
    default: { return stars(in) * vec4f(vec3f(u.look.y), 1.0); }
  }
}
