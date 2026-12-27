// Organique : liquide épais, orgue, tournesol, cellules.
fn oil(p: vec2f) -> f32 {
  let t = u.time * 0.07; let q = vec2f(fbm(p * 1.4 + t), fbm(p * 1.4 + vec2f(5.2, 1.3) - t)); let r = vec2f(fbm(p * 1.4 + 3.0 * q + vec2f(1.7, 9.2) + t * 1.4), fbm(p * 1.4 + 3.0 * q + vec2f(8.3, 2.8)));
  return fbm(p * 1.3 + (2.2 + 1.6 * u.level1.x) * r);
}
fn liquid(uv: vec2f) -> vec3f {
  let p = centre(uv) * 1.5 + u.track.x * 9.0; let e = 0.006; let h = oil(p);
  // La pente se lit entre pixels voisins ; en pleine qualité, elle est calculée.
  var slope = -vec2f(dpdx(h) / max(dpdx(p.x), 1e-5), dpdy(h) / max(dpdy(p.y), 1e-5)) * e;
  if (u.shape.z > 0.9) { slope = vec2f(h - oil(p + vec2f(e, 0.0)), h - oil(p + vec2f(0.0, e))); }
  let n = normalize(vec3f(slope, e * 1.5));
  let l = normalize(vec3f(0.5 * sin(u.time * 0.3), 0.6, 0.7)); let shade = max(dot(n, l), 0.0); let shine = pow(max(dot(reflect(-l, n), vec3f(0.0, 0.0, 1.0)), 0.0), 40.0);
  let s = smoothstep(0.25, 0.75, h); var c = mix(u.back.rgb, u.second.rgb, smoothstep(0.0, 0.55, s)); c = mix(c, u.accent.rgb, smoothstep(0.5, 0.95, s + 0.25 * (u.level1.y - 0.3)));
  return c * (0.35 + 0.85 * shade) + mix(vec3f(1.0), u.accent.rgb, 0.3) * shine * (0.35 + 0.6 * u.level1.z + 0.3 * u.beat);
}

fn organ(uv: vec2f) -> vec3f {
  let n = 24.0; let x = (uv.x - 0.5) * 0.94 + 0.5; let wood = u.back.rgb * (0.9 + 0.5 * fbm(vec2f(uv.x * 40.0, uv.y * 3.0))) + u.second.rgb * 0.05;
  var c = wood * 0.55; let base = 0.80; let s = (x - 0.03) / 0.94 * n; let i = floor(s); let f = fract(s) - 0.5;
  if (s >= 0.0 && s < n) {
    let side = abs(i - (n - 1.0) * 0.5) / (n * 0.5); let top = 0.10 + 0.20 * (0.5 + 0.5 * cos(side * TAU)) + 0.10 * side; let k = i32(i); let lit = note(k) * (0.35 + 0.65 * step(0.35, note(k))); let half_ = 0.40;
    let body = step(abs(f), half_) * step(top, uv.y) * step(uv.y, base); let round_ = sqrt(max(1.0 - pow(f / half_, 2.0), 0.0));
    let metal = mix(u.second.rgb, vec3f(0.85, 0.83, 0.78), 0.62) * (0.18 + 0.70 * pow(round_, 1.4)) + vec3f(1.0) * 0.55 * pow(max(1.0 - abs(f + 0.14) * 4.2, 0.0), 3.0);
    let glow = lit * exp(-abs(uv.y - base + 0.10) * 5.0); let warm_ = mix(u.accent.rgb, vec3f(1.0), 0.25); var pipe = metal * (0.45 + 0.4 * lit) + warm_ * (glow * 1.1 + lit * 0.16);
    // Bouche du tuyau : une fente, d'où sort l'air.
    let my = (uv.y - base + 0.12) / 0.030; let mouth = step(abs(f), half_ * 0.62) * smoothstep(1.0, 0.75, abs(my)); pipe = mix(pipe, warm_ * (0.05 + 1.5 * lit), mouth);
    c = mix(c, pipe, body); let up = top - uv.y; let puff = smoothstep(0.45, 0.0, abs(f)) * lit * step(0.0, up) * exp(-up * 9.0) * (0.35 + 0.8 * noise(vec2f(s * 3.0, uv.y * 20.0 + u.time * 4.0))); c += u.accent.rgb * puff * 0.9;
  }
  let shelf = smoothstep(base - 0.002, base + 0.002, uv.y); c = mix(c, wood * (1.25 - 1.6 * (uv.y - base)), shelf); c += u.accent.rgb * 0.5 * exp(-abs(uv.y - base) * 240.0) * (0.3 + u.bass);
  let key = i32(floor((uv.x - 0.2) / 0.6 * 14.0)); let fx = fract((uv.x - 0.2) / 0.6 * 14.0);
  if (uv.x > 0.2 && uv.x < 0.8 && uv.y > 0.87 && uv.y < 0.965) { var white = array<i32, 7>(0, 2, 4, 5, 7, 9, 11); let on = note(white[u32(key % 7)]); c = mix(vec3f(0.90, 0.87, 0.80) * (1.0 - 0.3 * (0.965 - uv.y) * 4.0), u.accent.rgb, 0.75 * smoothstep(0.3, 0.9, on)) * smoothstep(0.0, 0.06, fx) * smoothstep(1.0, 0.94, fx); }
  return c;
}

fn flower(uv: vec2f) -> vec3f {
  let p = rot(u.time * 0.04) * centre(uv); let r = length(p); let gold = 2.39996323; let size = 0.0185 * (1.0 + 0.10 * u.bass); let n0 = floor(pow(r / size, 2.0)); var c = u.back.rgb * (0.55 + 0.5 * exp(-r * 2.0)); var best = 1e9; var id = 0.0;
  // Seules les graines à peu près à la même distance du cœur peuvent être voisines.
  let reach = i32(1.7 * sqrt(n0)) + 2;
  for (var i = -reach; i <= reach; i++) { let n = n0 + f32(i); if (n < 1.0 || n > 620.0) { continue; } let a = n * gold; let d = distance(p, size * sqrt(n) * vec2f(cos(a), sin(a))); if (d < best) { best = d; id = n; } }
  if (best < 1.0) {
    let k = sqrt(id / 620.0); let level = band(k * 0.95); let dot = size * (0.34 + 0.62 * level); let col = mix(mix(u.accent.rgb, vec3f(1.0), 0.35), mix(u.second.rgb, u.accent.rgb, 0.3 + 0.7 * sin(k * 9.0 - u.time * 0.8) * 0.5), k);
    let lit = smoothstep(dot, dot * 0.55, best); c = mix(c, col * (0.40 + 1.0 * level), lit); c += col * exp(-best / size * 2.2) * 0.22 * level;
  }
  let a = atan2(p.y, p.x); let petal = 0.475 + 0.045 * u.level1.y; let edge = petal + 0.075 * abs(sin(a * 10.5)) * (0.8 + 0.8 * loopband(a / TAU)); let ring = smoothstep(edge + 0.004, edge - 0.004, r) * smoothstep(petal - 0.012, petal, r); return mix(c, mix(u.accent.rgb, u.second.rgb, (r - petal) * 9.0) * (0.7 + 0.4 * u.level1.y), ring * 0.95);
}

fn cells(uv: vec2f) -> vec3f {
  let p = centre(uv) * 5.0 + vec2f(u.time * 0.07, 0.0); let g = floor(p); var a = 9.0; var b = 9.0; var near = vec2f(0.0); var way = vec2f(0.0);
  for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) { let o = g + vec2f(f32(x), f32(y)); let h = vec2f(hash(o), hash(o + 57.0)); let at = o + 0.5 + 0.36 * sin(u.time * (0.3 + 0.5 * h) + h * 40.0); let d = distance(p, at); if (d < a) { b = a; a = d; near = o; way = p - at; } else if (d < b) { b = d; } } }
  let h = hash(near + 13.0); let level = band(h); let wall = b - a; let col = mix(u.second.rgb, u.accent.rgb, h); let inside_ = smoothstep(0.03, 0.22, wall);
  var c = mix(mix(col, vec3f(1.0), 0.35) * (0.35 + 0.6 * level), col * (0.10 + 0.55 * level), inside_) + u.back.rgb * 0.5; let heart = 0.13 + 0.10 * level; let q = length(way - 0.05 * vec2f(sin(h * 50.0), cos(h * 50.0)));
  c = mix(c, mix(u.accent.rgb, vec3f(1.0), 0.45) * (0.35 + 1.0 * level), smoothstep(heart, heart * 0.55, q)); c += col * exp(-wall * 26.0) * (0.15 + 0.5 * u.onset.y); let grain = smoothstep(0.72, 0.80, noise(p * 14.0 + h * 90.0)); return c + col * grain * 0.10 * inside_;
}

@fragment fn fs(in: Out) -> @location(0) vec4f {
  let k = u.look.y; var c: vec3f;
  switch variant() {
    case 1: { c = organ(in.uv); }
    case 2: { c = flower(in.uv); }
    case 3: { c = cells(in.uv); }
    default: { c = liquid(in.uv); }
  }
  return dither(c * mix(1.0, k, 0.6) * vignette(in.uv, 0.32), in.uv);
}
