// Années 2000 : barres brillantes, afficheur à pixels, bulles d'eau, halo tournant.
fn gloss(f: f32) -> f32 { return 0.55 + 0.45 * smoothstep(0.0, 0.35, f) - 0.35 * smoothstep(0.35, 0.40, f) + 0.10 * f; }

fn bars(uv: vec2f) -> vec3f {
  let n = 40.0; let x = abs(uv.x * 2.0 - 1.0); let i = floor(x * n); let f = fract(x * n); let c = (i + 0.5) / n * 0.94;
  let level = 0.70; let up = level - uv.y; let y = select(up, -up * 1.9, up < 0.0); let dim = select(1.0, 0.30 * exp(up * 7.0), up < 0.0);
  let h = 0.012 + band(c) * 0.60; let top = 0.018 + peak(c) * 0.60; let wide = smoothstep(0.44, 0.40, abs(f - 0.5));
  var back = mix(u.back.rgb * 1.6, u.back.rgb * 0.4, distance(uv, vec2f(0.5, level)) * 1.3);
  back += u.second.rgb * 0.16 * exp(-abs(up) * 9.0) * (0.6 + u.bass);
  let col = mix(u.second.rgb, u.accent.rgb, clamp(y / 0.55, 0.0, 1.0)); var r = back;
  let body = wide * smoothstep(h + 0.002, h - 0.002, y);
  r = mix(r, col * (0.50 + 0.75 * gloss(f)), body * dim);
  // Pic qui retombe, lancé par les attaques.
  let cap = wide * smoothstep(0.0055, 0.0035, abs(y - top)); r = mix(r, mix(vec3f(1.0), u.accent.rgb, 0.25), cap * dim);
  r += col * exp(-max(y - h, 0.0) * 16.0) * (0.10 + 0.28 * u.onset.x) * dim * (1.0 - body);
  return r;
}

// Pixels verts d'un petit écran : oscilloscope en haut, spectre en bas.
fn display(uv: vec2f) -> vec3f {
  let px = vec2f(floor(ratio() * 72.0), 72.0); let id = floor(uv * px); let f = fract(uv * px); let q = (id + 0.5) / px;
  let dot = smoothstep(0.50, 0.40, max(abs(f.x - 0.5), abs(f.y - 0.5))); var on = 0.0;
  let w = 0.25 - wave(q.x) * 0.20; let w2 = 0.25 - wave(q.x + 1.0 / px.x) * 0.20;
  on = max(on, step(min(w, w2) - 0.6 / px.y, q.y) * step(q.y, max(w, w2) + 0.6 / px.y));
  let n = floor(px.x / 5.0); let i = floor(q.x * n); let gap = step(1.0, id.x - floor(i * px.x / n)); let c = (i + 0.5) / n * 0.95;
  let y = 0.95 - q.y; let bar = step(y, band(c) * 0.42) * step(0.0, y); let cap = step(abs(y - peak(c) * 0.42 - 0.014), 0.5 / px.y);
  on = max(on, gap * max(bar * step(1.0, id.y % 2.0 + step(0.30, y)), cap)); on = max(on, step(abs(q.y - 0.50), 0.4 / px.y) * step(1.0, id.x % 3.0));
  let hot = mix(u.accent.rgb, u.second.rgb, smoothstep(0.22, 0.42, y) * step(0.52, q.y));
  let glass = 0.05 * smoothstep(0.55, 0.0, distance(uv, vec2f(0.25, 0.1)));
  return u.back.rgb * 0.7 + u.accent.rgb * 0.035 * dot + hot * on * dot * (0.85 + 0.35 * u.beat) + hot * on * 0.12 + glass;
}

fn bubble(p: vec2f, r: f32, col: vec3f) -> vec4f {
  let d = length(p) / r; if (d > 1.0) { return vec4f(0.0); }
  let rim = pow(d, 5.0); let shine = smoothstep(0.42, 0.10, length((p / r - vec2f(-0.32, -0.42)) * vec2f(1.0, 1.7)));
  let low = smoothstep(0.65, 0.1, length((p / r - vec2f(0.15, 0.55)) * vec2f(0.8, 1.6)));
  let c = col * (0.35 + 0.8 * rim) + vec3f(1.0) * shine * 0.95 + mix(col, vec3f(1.0), 0.6) * low * 0.45;
  return vec4f(c, (0.22 + 0.65 * rim + shine * 0.8 + low * 0.3) * smoothstep(1.0, 0.96, d));
}
fn water(uv: vec2f) -> vec3f {
  let p = centre(uv); let sky = mix(mix(u.second.rgb, vec3f(1.0), 0.55), u.second.rgb * 0.55, smoothstep(0.0, 0.9, uv.y));
  let hill = 0.24 + 0.05 * sin(p.x * 2.2 + 0.7) + 0.05 * sin(p.x * 4.1 + u.time * 0.05); let wet = smoothstep(-0.004, 0.004, p.y - hill);
  var c = mix(sky, mix(u.accent.rgb, vec3f(1.0), 0.25) * (1.0 - 0.8 * (p.y - hill)), wet);
  c += vec3f(1.0) * 0.30 * exp(-length(p - vec2f(0.55, -0.42)) * (3.2 - u.beat)); let flare = p - vec2f(0.55, -0.42);
  c += 0.12 * pow(max(sin(atan2(flare.y, flare.x) * 9.0 + u.time * 0.1), 0.0), 6.0) * exp(-length(flare) * 1.6);
  for (var l = 0; l < 4; l++) {
    let k = f32(l); let s = 3.0 + k * 1.6; let move_ = vec2f(sin(u.time * 0.2 + k) * 0.1, u.time * (0.10 + 0.035 * k)); let g = p * s + move_ + k * 7.3; let id = floor(g);
    let h = hash(id + k * 31.0); if (h < 0.45) { continue; }
    let pulse = 0.55 + 0.75 * band(fract(h * 7.0)); let r = 0.36 * pulse * (0.5 + 0.5 * h);
    let at = (fract(g) - 0.5) - vec2f(0.14 * sin(u.time * 0.9 + h * 40.0), 0.0); let b = bubble(at, r, mix(tint(fract(h * 5.0)), vec3f(1.0), 0.25));
    c = mix(c, b.rgb, b.a * (0.9 - 0.14 * k));
  }
  return c;
}

fn swirl(uv: vec2f) -> vec3f {
  let p = centre(uv); let r = length(p) + 0.0001; let a = atan2(p.y, p.x); var c = u.back.rgb * 0.5;
  for (var i = 0; i < 5; i++) {
    let k = f32(i); let turn = a + log(r) * (1.6 + 0.3 * k) - u.time * (0.35 + 0.10 * k) + k * 1.3; let arms = 3.0 + k;
    let level = sub(i); let s = pow(0.5 + 0.5 * cos(turn * arms), 10.0 - 6.0 * level); let ray = 0.5 + 0.5 * noise(vec2f(turn * 9.0 / TAU * 3.0, log(r) * 3.0 - u.time));
    c += tint(fract(k * 0.29 + 0.2 * r)) * s * ray * (0.25 + 1.1 * level) * exp(-r * (2.6 - 1.2 * level)) * smoothstep(0.02, 0.18, r);
  }
  c += mix(u.accent.rgb, vec3f(1.0), 0.6) * exp(-r * (16.0 - 9.0 * u.beat)) * (0.6 + u.bass); return film(c * 1.25);
}

@fragment fn fs(in: Out) -> @location(0) vec4f {
  let k = u.look.y; var c: vec3f;
  switch variant() {
    case 1: { c = display(in.uv); }
    case 2: { c = water(in.uv); }
    case 3: { c = swirl(in.uv); }
    default: { c = bars(in.uv); }
  }
  return dither(c * mix(1.0, k, 0.6) * vignette(in.uv, 0.30), in.uv);
}
