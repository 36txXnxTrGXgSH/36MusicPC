// « Vieux téléviseur » : un poste dans son salon, un mur de postes, ou l'écran seul. Les chaînes
// changent avec les parties du morceau et leurs programmes jouent la musique.
fn seg(p: vec2f, a: vec2f, b: vec2f) -> f32 { let e = b - a; return length(p - a - e * clamp(dot(p - a, e) / dot(e, e), 0.0, 1.0)); }
fn on(d: f32, w: f32) -> f32 { return smoothstep(w, -w, d); }
fn bar_colour(i: i32) -> vec3f { switch clamp(i, 0, 6) { case 0: { return vec3f(0.80, 0.80, 0.78); } case 1: { return vec3f(0.80, 0.76, 0.10); } case 2: { return vec3f(0.10, 0.74, 0.76); } case 3: { return vec3f(0.12, 0.70, 0.16); } case 4: { return vec3f(0.76, 0.14, 0.72); } case 5: { return vec3f(0.78, 0.14, 0.12); } default: { return vec3f(0.12, 0.16, 0.74); } } }
fn signal(q: vec2f, ch: f32) -> vec3f {
  let p = (q - 0.5) * vec2f(1.333, -1.0); let w = 0.005; let a = u.accent.rgb; let b = u.second.rgb;
  switch i32(ch + 0.5) % 9 {
    case 0: {
      // Analyseur de spectre d'un plateau de variétés.
      let n = 14.0; let x = q.x * n; let i = floor(x); let v = band((i + 0.5) / n) * 0.80; let y = (0.90 - q.y); let cell = fract(y * 22.0); var c = mix(vec3f(0.02, 0.03, 0.10), vec3f(0.10, 0.04, 0.18), q.y); let on_ = step(0.14, fract(x)) * step(0.22, cell) * step(0.0, y);
      c += mix(mix(vec3f(0.10, 0.85, 0.35), vec3f(0.95, 0.80, 0.15), smoothstep(0.25, 0.50, y)), vec3f(0.98, 0.20, 0.15), smoothstep(0.52, 0.66, y)) * on_ * (0.09 + 1.0 * step(floor(y * 22.0) / 22.0, v)); return c;
    }
    case 1: {
      // Mire : barres, cercle, dégradé, et le nom du poste.
      let g = abs(fract(p * 9.0) - 0.5); var c = vec3f(0.20) + 0.42 * smoothstep(0.455, 0.48, max(g.x, g.y)); let r = length(p); let in_ = on(r - 0.42, w); var m = vec3f(0.05);
      if (p.y > 0.05) { m = bar_colour(i32(floor((p.x + 0.42) / 0.84 * 7.0))); } else if (p.y > -0.12) { m = vec3f(floor((p.x + 0.42) / 0.84 * 6.0) / 5.0); } else { m = vec3f(0.03) + vec3f(0.85) * step(0.5, fract(p.x * mix(12.0, 46.0, clamp(p.x + 0.5, 0.0, 1.0)))) * step(-0.24, p.y); }
      let plate = box(p - vec2f(0.0, 0.05), vec2f(0.215, 0.052), 0.0); m = mix(m, vec3f(0.03), on(plate, w)); m = mix(m, vec3f(0.95), on(centred(vec4u(0xf244052u, 0x21780u, 0x0u, 0x0u), 8, vec2f(p.x, 0.05 - p.y), 0.050) - 0.0052, w * 0.7)); c = mix(c, m, in_); c = mix(c, vec3f(0.92), on(abs(r - 0.42) - 0.006, w));
      return c * (0.85 + 0.25 * u.beat);
    }
    case 2: { let y = p.y - wave(q.x) * 0.36; let g = abs(fract(p * vec2f(6.0, 6.0)) - 0.5); return vec3f(0.01, 0.055, 0.03) + vec3f(0.04, 0.24, 0.10) * smoothstep(0.47, 0.495, max(g.x, g.y)) + vec3f(0.35, 1.0, 0.45) * (on(abs(y) - 0.006, 0.006) + 0.42 * exp(-abs(y) * 24.0)); }
    case 3: {
      // Amorce de film : le compte à rebours tombe sur les temps.
      let turn = u.place.x; let r = length(p); let an = fract(atan2(p.x, p.y) / TAU + 1.0); var c = vec3f(0.62, 0.58, 0.50) * (0.92 + 0.10 * hash(vec2f(ticks(18.0), 4.0))); c *= 1.0 - 0.30 * step(an, turn); c = mix(c, vec3f(0.08), on(min(min(abs(r - 0.40), abs(r - 0.34)) - 0.004, min(abs(p.x), abs(p.y)) - 0.0022), w * 0.7)); let k = 3u - u32(i32(u.subject.w) % 4); c = mix(c, vec3f(0.06), on(glyph(27u + k, (vec2f(p.x, -p.y) + vec2f(0.12, 0.24)) / 0.12) * 0.12 - 0.026, w)); let sc = hash(vec2f(ticks(9.0), 11.0)); return mix(c, vec3f(0.15), 0.5 * on(abs(p.x - (sc - 0.5) * 1.3) - 0.0015, 0.002));
    }
    case 4: {
      // Générique : le titre en cours sur des rayons.
      let an = atan2(p.y + 0.05, p.x) / TAU * 18.0 + u.time * 0.25; var c = mix(b * 0.75, a * 0.90, on(abs(fract(an) - 0.5) - 0.25, 0.03)) * (0.55 + 0.35 * u.beat); let size = vec2f(0.50, 0.24) * (1.0 + 0.05 * u.beat); let d = fitted(0, vec2f(p.x, -p.y - 0.03), size); c = mix(c, vec3f(0.05, 0.02, 0.08), on(fitted(0, vec2f(p.x - 0.014, -p.y - 0.046), size) - 0.022, w)); c = mix(c, vec3f(0.99, 0.95, 0.84), on(d - 0.016, w));
      let e = fitted(1, vec2f(p.x, -p.y - 0.355), vec2f(0.42, 0.040)); return mix(c, vec3f(0.99, 0.90, 0.45), on(e - 0.007, w));
    }
    case 5: {
      // Robot présentateur : il parle avec la voix, ses yeux clignent.
      let hop = 0.030 * u.beat; let e = p - vec2f(0.03 * sin(u.time * 1.3), hop - 0.02); var c = mix(vec3f(0.09, 0.22, 0.30), vec3f(0.22, 0.40, 0.44), step(0.5, fract((p.x + p.y) * 4.0 + u.time * 0.15))) * 0.8; let head = box(e - vec2f(0.0, 0.08), vec2f(0.24, 0.20), 0.05); let neck = box(e + vec2f(0.0, 0.17), vec2f(0.07, 0.07), 0.01); let body = box(e + vec2f(0.0, 0.42), vec2f(0.34, 0.20), 0.07); let ear = box(vec2f(abs(e.x) - 0.265, e.y - 0.08), vec2f(0.030, 0.07), 0.01); let rod = min(seg(e, vec2f(0.0, 0.27), vec2f(0.02 * sin(u.time * 7.0), 0.37)) - 0.008, length(e - vec2f(0.02 * sin(u.time * 7.0), 0.38)) - 0.026);
      c = mix(c, vec3f(0.35, 0.37, 0.40), on(min(neck, ear), w)); c = mix(c, vec3f(0.72, 0.74, 0.76) * (0.8 + 0.6 * e.y), on(min(head, body), w)); c = mix(c, a, on(rod, w)); let blink = step(0.06, fract(u.time * 0.31)); let eye = length(vec2f(abs(e.x) - 0.105, (e.y - 0.13) / max(blink, 0.12))) - 0.052; c = mix(c, vec3f(0.05), on(eye - 0.012, w)); c = mix(c, vec3f(0.98, 0.92, 0.55), on(eye, w)); c = mix(c, vec3f(0.05), on(length(vec2f(abs(e.x) - 0.105 - 0.015 * sin(u.time * 0.9), e.y - 0.13)) - 0.018, w));
      let m = box(e - vec2f(0.0, -0.035), vec2f(0.13, 0.012 + 0.050 * clamp(u.level1.y * 0.6 + u.ahead.x, 0.0, 1.2)), 0.008); c = mix(c, vec3f(0.06, 0.04, 0.05), on(m, w)); c += vec3f(0.95, 0.30, 0.20) * on(m + 0.006, w) * step(0.4, fract(e.x * 22.0)) * (0.4 + 0.6 * u.beat); let dial = length(e - vec2f(-0.14, -0.38)) - 0.055; c = mix(c, vec3f(0.05), on(dial, w)); return mix(c, b, on(abs(e.y + 0.38 - 0.10 * wave(0.5 + e.x)) - 0.006, w) * step(-0.02, e.x) * step(e.x, 0.25));
    }
    case 6: { let r = max(abs(p.x) / 1.333, abs(p.y)) * 2.0; let z = 0.30 / max(r, 0.02) + u.go.x * 0.16; let i = floor(z * 3.0); let v = band(fract(i * 0.137)); return mix(a, b, fract(i * 0.5)) * (0.10 + 1.05 * v) * on(abs(fract(z * 3.0) - 0.5) - 0.24, 0.05) * smoothstep(0.02, 0.5, r); }
    case 7: {
      // Couché de soleil de vacances.
      let sun = length(p - vec2f(0.12, 0.02)) - 0.17 - 0.012 * u.beat; var c = mix(vec3f(0.98, 0.56, 0.22), vec3f(0.42, 0.12, 0.42), smoothstep(-0.05, 0.50, p.y)); c = mix(c, vec3f(1.0, 0.92, 0.55), on(sun, w)); if (p.y < -0.06) { let k = -0.06 - p.y; let rip = step(0.5, fract(0.35 / (k + 0.06) + u.time * 0.6 + 0.6 * noise(vec2f(p.x * 7.0, k * 30.0 + u.time)))); c = mix(vec3f(0.30, 0.12, 0.36), vec3f(0.98, 0.62, 0.30), rip * exp(-abs(p.x - 0.12) * (3.6 - 4.0 * k)) * (0.7 + 0.5 * u.bass)); }
      let bow = p.y * 0.18; let trunk = max(abs(p.x + 0.44 - bow) - 0.012, p.y - 0.24); let l = p - vec2f(-0.395, 0.24); let t = atan2(l.y, l.x); let leaf = length(l + vec2f(0.0, l.x * l.x * 1.6)) - 0.20 * pow(abs(cos(t * 2.5 + 0.12 * sin(u.time * 2.0))), 0.6); return mix(c, vec3f(0.07, 0.03, 0.08), on(min(trunk, leaf), w));
    }
    default: { let plate = box(p, vec2f(0.44, 0.075), 0.01); let n = snow(q, 5.0); return mix(vec3f(n * 0.8), mix(vec3f(0.04, 0.05, 0.30), vec3f(0.95), on(centred(vec4u(0x4ce053u, 0x1387253u, 0xcu, 0x0u), 11, vec2f(p.x, -p.y), 0.062) - 0.006, w * 0.7)), on(plate, w)); }
  }
}
fn channel(n: f32) -> f32 { return f32((i32(n) * 5 + i32(luck(3.0) * 9.0)) % 9); }
// Lumière moyenne de l'écran sur la pièce.
fn mood(ch: f32) -> vec3f {
  var c = mix(u.accent.rgb, u.second.rgb, 0.4); switch i32(ch + 0.5) % 9 { case 1: { c = vec3f(0.62, 0.66, 0.70); } case 2: { c = vec3f(0.20, 0.85, 0.36); } case 3: { c = vec3f(0.80, 0.74, 0.62); } case 5: { c = vec3f(0.40, 0.66, 0.74); } case 7: { c = vec3f(1.0, 0.50, 0.30); } case 8: { c = vec3f(0.60, 0.66, 0.80); } case 0: { c = vec3f(0.42, 0.72, 0.50); } default: {} }
  let cut = exp(-since() * 7.0); return mix(c, vec3f(0.75, 0.80, 0.95), cut) * (0.62 + 0.30 * u.energy + 0.22 * u.beat + 0.10 * hash(vec2f(ticks(18.0), 1.0)));
}
fn salon(p: vec2f, at: vec2f) -> vec3f {
  let ch = channel(u.eye.x); let cut = exp(-since() * 6.5); let half_ = vec2f(0.436, 0.327); let glow = mood(ch); let e = p - vec2f(-0.075, 0.005); var c = parlor(p, e, half_, 0.150, -0.415, glow);
  let s = bulge(e, half_); let d = tube(s, half_); if (d < 0.004) { var q = lit_tube(e, half_, at, ch, rough(), cut, clamp(u.time * 2.5, 0.0, 1.0), 1.0);
    if (since() < 1.6) { let o = vec2f(e.x - half_.x * 0.52, half_.y * 0.76 - e.y) / 0.0135; let k = min(phrase(vec4u(0xc04e043u, 0x0u, 0x0u, 0x0u), 5, o + vec2f(8.0, 0.0)), glyph(27u + u32(ch), o - vec2f(9.0, 0.0))); q += vec3f(0.25, 1.0, 0.35) * smoothstep(0.62, 0.38, k) * 0.85; }
    c = mix(c, q, covered(d)); }
  return c + glow * exp(-max(d, 0.0) * 9.0) * 0.050 * step(0.0, d);
}
// Mur de postes : chacun sa chaîne, puis tous ensemble sur une même image.
fn pick(id: vec2f, h: vec2f, x: f32) -> Pick {
  let n = u.eye.x; let own = floor(h.y * 9.0) + 2.0 * id.y; let ripple = since() * 2.6 - length(id * vec2f(0.55, 0.8)); let cut = clamp(1.0 - abs(ripple) * 1.7, 0.0, 1.0) * step(since(), 2.2); let mine = channel(select(n, n - 1.0, ripple < 0.0) + own);
  switch i32(n) % 5 {
    case 1: { return Pick(channel(n), true, cut, 1.0); }
    case 2: { return Pick(6.0, false, 0.0, select(0.12, 1.25, id.y + 1.0 < band(clamp(x * 0.8 + 0.05, 0.0, 1.0)) * 3.4 - 0.15)); }
    case 3: { let k = (i32(id.x) + i32(id.y) + i32(u.subject.w)) % 2 == 0; return Pick(select(8.0, 1.0, k), false, 0.0, select(0.55, 1.05, k)); }
    case 4: { let k = u.shape.w < 0.30; return Pick(select(mine, channel(n), k), k, 0.0, 1.0); }
    default: { return Pick(mine, false, cut, 1.0); }
  }
}
fn close_up(p: vec2f, at: vec2f) -> vec3f {
  let ch = channel(u.eye.x); let half_ = vec2f(ratio() * 0.5, 0.5) * 0.985; let s = bulge(p, half_); let d = tube(s, half_); let cut = exp(-since() * 6.5); let q0 = vec2f(s.x, -s.y) * 0.5 + 0.5; let wide = ratio() / 1.333; let q = vec2f((q0.x - 0.5) * wide + 0.5, q0.y);
  var c = phosphor(received(q, ch, rough() * 1.15, cut), q0, at, 1.0); c *= 1.0 - 0.55 * smoothstep(0.62, 1.12, length(s * 0.76)); if (since() < 1.6) { let o = vec2f(p.x - half_.x * 0.66, half_.y * 0.80 - p.y) / 0.017; let k = min(phrase(vec4u(0xc04e043u, 0x0u, 0x0u, 0x0u), 5, o + vec2f(8.0, 0.0)), glyph(27u + u32(ch), o - vec2f(9.0, 0.0))); c += vec3f(0.25, 1.0, 0.35) * smoothstep(0.62, 0.38, k); }
  return mix(vec3f(0.012) + mood(ch) * 0.05 * exp(-max(d, 0.0) * 30.0), c, covered(d));
}
@fragment fn fs(in: Out) -> @location(0) vec4f {
  var p = centre(in.uv); p.y = -p.y; var c = vec3f(0.0);
  switch variant() { case 1: { c = rack(p, in.pos.xy); } case 2: { c = close_up(p, in.pos.xy); } default: { let z = 1.0 - 0.006 * u.beat * u.look.y; c = salon(p * z, in.pos.xy); } }
  return dither(film(c * 1.25), in.uv);
}
