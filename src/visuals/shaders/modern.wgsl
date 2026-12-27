// Moderne : dégradés vivants, vent, trame de points, verre cannelé.
fn palette(t: f32) -> vec3f {
  let k = fract(t) * 4.0; let deep = mix(u.back.rgb, u.second.rgb, 0.35); let light = mix(u.accent.rgb, vec3f(1.0), 0.55);
  let a = mix(deep, u.second.rgb, smoothstep(0.0, 1.0, k)); let b = mix(a, u.accent.rgb, smoothstep(1.0, 2.0, k)); let c = mix(b, light, smoothstep(2.0, 3.0, k)); return mix(c, deep, smoothstep(3.0, 4.0, k));
}
fn mesh(uv: vec2f) -> vec3f {
  let t = u.time * 0.12; var p = centre(uv); p += 0.10 * vec2f(sin(p.y * 4.0 + t * 3.0), cos(p.x * 3.5 - t * 2.6)) * (0.7 + u.level1.x); var c = vec3f(0.0); var total = 0.0001;
  for (var i = 0; i < 7; i++) {
    let k = f32(i); let at = vec2f(0.75 * sin(t * (0.7 + 0.13 * k) + k * 2.4 + u.track.x * 6.0), 0.42 * cos(t * (0.9 - 0.08 * k) + k * 1.7)); let level = sub(i);
    let w = exp(-pow(distance(p, at), 1.6) * (5.5 - 2.6 * level)); c += palette(k / 7.0 + 0.04 * u.time * 0.1) * w * (0.75 + 0.7 * level); total += w;
  }
  return c / total;
}
fn silk(uv: vec2f) -> vec3f {
  let c = mesh(uv); let g = hash(uv * u.size * 0.5 + fract(u.time) * 40.0) - 0.5; return c + g * (0.035 + 0.06 * u.track.w);
}

fn wind(p: vec2f) -> vec2f {
  let t = u.time * 0.10; let a = (noise(p * 1.7 + vec2f(t, -t)) + 0.5 * noise(p * 3.6 - t)) * TAU * 1.25 + u.track.x * 6.0; return vec2f(cos(a), sin(a));
}
fn streams(uv: vec2f) -> vec3f {
  let p = centre(uv); var q = p; var s = 0.0; let cell = 210.0; let n = 14 + i32(10.0 * u.shape.z);
  // Le bruit est lu en remontant le vent : les grains deviennent des traits.
  for (var i = 0; i < n; i++) { let f = wind(q); q -= f * 0.0052; let g = hash(floor(q * cell) * 0.7); s += step(0.955 - 0.05 * u.level2[1].w, g) * (0.4 + 0.6 * sin(u.time * 2.4 + g * 900.0 - f32(i) * 0.42)); }
  s = max(s, 0.0) / f32(n) * 7.0; let f = wind(p); let level = band(fract(length(p) * 0.9)); let col = palette(atan2(f.y, f.x) / TAU + 0.5);
  return u.back.rgb * 0.45 + col * (0.05 + 0.07 * u.bass) + mix(col, vec3f(1.0), 0.25) * s * (0.30 + 1.1 * level) + u.accent.rgb * 0.10 * u.beat * exp(-length(p) * 2.5);
}

fn halftone(uv: vec2f) -> vec3f {
  let p = rot(0.35) * centre(uv); let n = 34.0; let id = floor(p * n); let q = fract(p * n) - 0.5; let at = (id + 0.5) / n; let r = length(at);
  let ring = exp(-pow((r - u.shape.w * 1.4) * 7.0, 2.0)) * exp(-u.shape.w * 2.0); let level = band(clamp(r * 1.15, 0.0, 1.0)); let drift = 0.5 + 0.5 * sin(at.x * 3.0 + at.y * 4.0 + u.time * 0.6);
  let size = clamp(0.07 + 0.36 * level * (0.6 + 0.5 * drift) + 0.24 * ring, 0.0, 0.49); let d = length(q) - size; let col = mix(palette(r * 0.7 - u.time * 0.04), vec3f(1.0), 0.3 * ring);
  return mix(u.back.rgb * 0.55, col * (0.55 + 0.8 * level), smoothstep(0.045, -0.045, d));
}

fn glass(uv: vec2f) -> vec3f {
  let n = floor(9.0 * ratio()); let x = uv.x * n; let i = floor(x); let f = fract(x) - 0.5; let level = band((i + 0.5) / n); let bend = f * (0.45 + 0.9 * level) / n * 5.5;
  let at = vec2f(uv.x + bend, uv.y + 0.02 * sin(i * 1.7 + u.time * 0.4)); var c = mesh(at); let h = 0.30 + 0.62 * level; let y = 1.0 - uv.y;
  c = mix(c * 0.42, c * 1.12, smoothstep(h + 0.16, h - 0.16, y)); let shine = pow(1.0 - abs(f + 0.28), 14.0); c += vec3f(1.0) * shine * 0.16; c *= 1.0 - 0.45 * smoothstep(0.40, 0.5, abs(f)); return c;
}

@fragment fn fs(in: Out) -> @location(0) vec4f {
  let k = u.look.y; var c: vec3f;
  switch variant() {
    case 1: { c = streams(in.uv); }
    case 2: { c = halftone(in.uv); }
    case 3: { c = glass(in.uv); }
    default: { c = silk(in.uv); }
  }
  return dither(c * mix(1.0, k, 0.6) * vignette(in.uv, 0.25), in.uv);
}
