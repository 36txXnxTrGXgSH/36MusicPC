// Cercle d'incantation : dans une salle de pierre, un cercle se trace au sol, ses signes s'allument, la
// lumière monte autour, puis l'image apparaît dedans : d'abord une ombre, enfin elle-même. Le cercle
// tourne ensuite derrière elle, au son. Signes et dessin sont inventés.
const WIDE = 1.55; const LENS = 1.25;
fn gleam(c: vec3f) -> vec3f { return c / max(max(c.r, max(c.g, c.b)), 0.25); }
fn stroke(p: vec2f, a: vec2f, b: vec2f) -> f32 { let e = b - a; let q = p - a; return length(q - e * clamp(dot(q, e) / dot(e, e), 0.0, 1.0)); }
// Un signe : un fût, un bras, puis une boucle ou un crochet, selon son tirage.
fn rune(p: vec2f, id: f32) -> f32 {
  if (max(abs(p.x), abs(p.y)) > 0.8) { return 0.3; } let h = hash2(vec2f(id, 3.0)); let g = hash2(vec2f(id, 8.0)); let x = mix(-0.24, 0.24, step(0.5, h.x));
  var d = stroke(p, vec2f(x, -0.52), vec2f(x * 0.6, 0.52)); d = min(d, stroke(p, vec2f(-0.30, mix(-0.45, 0.15, h.y)), vec2f(0.32, mix(-0.15, 0.48, g.x))));
  if (g.y > 0.5) { let o = p - vec2f(-x * 0.55, mix(-0.26, 0.24, h.y)); d = min(d, abs(length(o) - 0.18)); } else { d = min(d, stroke(p, vec2f(-x, -0.50), vec2f(-x * 0.2, mix(-0.1, 0.3, h.x)))); d = min(d, stroke(p, vec2f(-x, 0.50), vec2f(-x * 1.4, 0.22))); }
  return min(d, max(length(p - vec2f(-x * 1.3, 0.46 - 0.92 * step(0.5, g.x))) - 0.05, 0.0));
}
// Loin tant que ce trait n'est pas arrivé à cet angle.
fn traced(a: f32, k: f32, draw: f32) -> f32 { return select(9.0, 0.0, fract(a + k * 0.37) <= clamp(draw * 2.4 - k * 0.20, 0.0, 1.0) * 1.001); }
fn ring(r: f32, at: f32, thick: f32, a: f32, k: f32, draw: f32) -> f32 { return max(abs(r - at) - thick, 0.0) + traced(a, k, draw); }
fn band_of(q: vec2f, r: f32, at: f32, n: f32, size: f32, spin: f32, seed: f32, draw: f32) -> f32 {
  if (abs(r - at) > size) { return 9.0; } let x = fract(atan2(q.y, q.x) / TAU + spin) * n; let i = floor(x);
  if (hash(vec2f(i, seed)) > draw * 2.0 - 0.7) { return 9.0; } return rune(vec2f((fract(x) - 0.5) * TAU * at / n, at - r) / size, i + seed) * size;
}
// Tout le cercle, de rayon 1 : son trait et sa lueur. `f` : taille d'un point de l'écran.
fn sigil(q: vec2f, f: f32, draw: f32, t: f32) -> vec2f {
  let r = length(q); if (r > 1.16) { return vec2f(0.0, exp(-(r - 1.0) * 7.0) * 0.30 * draw); }
  let a = atan2(q.y, q.x) / TAU + 0.5; var d = 9.0;
  // Six médaillons tournent avec l'étoile ; dedans, rien d'autre ne passe.
  let turn_ = t * 0.012; let k = floor(fract(a + turn_) * 6.0); let ang = ((k + 0.5) / 6.0 - 0.5 - turn_) * TAU; let e = rot(-ang) * q; let m = length(e - vec2f(0.862, 0.0)); let born = step(k / 6.0, draw * 1.8 - 0.55);
  if (m < 0.098 && born > 0.5) {
    d = min(abs(m - 0.092) - 0.0035, abs(m - 0.076)); d = min(d, rune(vec2f(-(e.y), 0.862 - e.x) / 0.066, k + 90.0) * 0.066 - 0.0015);
  } else {
    d = min(ring(r, 1.0, 0.006, a, 0.0, draw), ring(r, 0.970, 0.0012, -a, 1.0, draw)); d = min(d, min(ring(r, 0.862, 0.0025, a, 2.0, draw), ring(r, 0.840, 0.0010, -a, 3.0, draw)));
    d = min(d, min(ring(r, 0.490, 0.0035, a, 3.5, draw), ring(r, 0.395, 0.0015, -a, 4.0, draw))); d = min(d, ring(r, 0.375, 0.0010, a, 4.4, draw));
    d = min(d, band_of(q, r, 0.916, 46.0, 0.040, t * 0.020, 11.0, draw)); d = min(d, band_of(q, r, 0.442, 22.0, 0.036, -t * 0.034, 70.0, draw));
    // Graduations, une longue sur six.
    let tick = fract(a - t * 0.016) * 72.0; let long_ = step(fract(floor(tick) / 6.0), 0.01); if (r > 0.785 - 0.02 * long_ && r < 0.828) { d = min(d, abs(fract(tick) - 0.5) * TAU * r / 72.0 + traced(a, 2.0, draw)); }
    // L'étoile : ses six côtés, doublés, et les points où ils se croisent.
    if (r < 0.845) {
      let s = fract((a + turn_) * 6.0 + 0.5) - 0.5; let reach_ = clamp(draw * 2.2 - 0.6, 0.0, 1.0);
      for (var i = -1; i < 2; i++) { let w = (s + f32(i)) * TAU / 6.0; let u_ = r * cos(w); let y = r * sin(w); let far_ = max(abs(y) - 0.725 * reach_, 0.0); d = min(d, length(vec2f(max(abs(u_ - 0.420) - 0.0025, 0.0), far_))); d = min(d, length(vec2f(u_ - 0.392, max(far_, abs(y) - 0.665)))); }
    }
    // Au cœur : deux cercles pris l'un dans l'autre, un triangle et un grand signe.
    if (r < 0.375) {
      let c = rot(t * 0.10) * q; let on = step(0.5, draw) * 1.0; let o = min(abs(length(c - vec2f(0.075, 0.0)) - 0.165), abs(length(c + vec2f(0.075, 0.0)) - 0.165)); let h = fract(atan2(c.y, c.x) / TAU * 3.0 + 0.5) - 0.5; let tri = abs(r * cos(h * TAU / 3.0) - 0.180);
      d = min(d, min(o - 0.0015, tri) + 9.0 * (1.0 - on)); d = min(d, rune(rot(-t * 0.10) * q / 0.10, 137.0) * 0.10 - 0.002 + 9.0 * step(draw, 0.8));
    }
  }
  return vec2f(smoothstep(f + 0.0022, f * 0.15, d), exp(-max(d, 0.0) * 46.0) * 0.55 + exp(-max(d, 0.0) * 12.0) * 0.16 + 0.05 * draw);
}
// Bruit qui se referme après `n` cases : aucun raccord autour du cercle.
fn reel(x: f32, y: f32, n: f32) -> f32 {
  let i = floor(x); let j = floor(y); let g = vec2f(x - i, y - j); let s = g * g * (3.0 - 2.0 * g); let a = i - n * floor(i / n); let b = (a + 1.0) - n * floor((a + 1.0) / n);
  return mix(mix(hash(vec2f(a, j)), hash(vec2f(b, j)), s.x), mix(hash(vec2f(a, j + 1.0)), hash(vec2f(b, j + 1.0)), s.x), s.y);
}
// Voile de lumière qui monte d'un cercle : ses traînées, ses étincelles et ses éclairs.
fn curtain(ro: vec3f, rd: vec3f, r: f32, tall: f32, power: f32, bolts: f32, seed: f32) -> vec2f {
  let a = dot(rd.xz, rd.xz); let b = dot(ro.xz, rd.xz); let k = b * b - a * (dot(ro.xz, ro.xz) - r * r); if (k <= 0.0) { return vec2f(0.0); } var c = vec2f(0.0); let root = sqrt(k);
  for (var i = 0; i < 2; i++) {
    let s = (-b + select(-root, root, i == 1)) / a; let at = ro + rd * s; if (at.y < 0.0 || at.y > tall * 5.0) { continue; } let x = atan2(at.x, -at.z) / TAU + 0.5;
    let flow = reel(x * 40.0, at.y * 0.9 - u.time * 2.2 + seed, 40.0) * 0.6 + reel(x * 130.0, at.y * 1.6 - u.time * 4.6, 130.0) * 0.4; c.x += smoothstep(0.30, 0.85, flow) * exp(-at.y / tall) * power * (0.7 + 0.6 * exp(-at.y * 9.0));
    let g = vec2f(x * 60.0, at.y * 7.0 - u.time * (1.6 + seed * 0.2)); let id = floor(g); let h = hash2(vec2f(id.x - 60.0 * floor(id.x / 60.0), id.y + seed * 31.0));
    if (h.x > 0.72) { let e = (fract(g) - 0.5 - (vec2f(h.y, fract(h.x * 13.0)) - 0.5) * 0.6) * vec2f(TAU * r / 60.0, 1.0 / 7.0); let l = length(e * vec2f(1.0, 0.45)); c.y += (smoothstep(0.011, 0.002, l) + exp(-l * 60.0) * 0.30) * exp(-at.y / (tall * 1.8 + 0.4)) * power; }
    if (bolts > 0.01) { let n = 7.0; let z = floor(x * n); let tick = floor(u.time * 7.0 + z * 0.37); let o = hash2(vec2f(z + seed * 9.0, tick)); if (o.x > 0.55) { let off = abs(fract(x * n) - 0.5 + zigzag(at.y * 9.0, z + tick) * 0.7 + zigzag(at.y * 31.0, tick) * 0.18) * TAU * r / n; c.y += (smoothstep(0.017, 0.0, off) * 2.0 + exp(-off * 22.0) * 0.42) * bolts * smoothstep(0.5 + 1.8 * o.y, 0.0, at.y); } }
  }
  return c;
}
// Où tombe à l'écran un point de l'image, depuis le milieu.
fn seen_at(h: vec2f, zoom: f32, shift: vec2f) -> vec2f {
  let r = ratio(); let a = u.photo.x; var p = (h - 0.5) * vec2f(1.0, r / a); if (a > r || a < r * 0.62) { p = (h - 0.5) * vec2f(a / r, 1.0); } return (p - shift) * zoom * vec2f(r, 1.0);
}
fn effect(v: View) -> vec3f {
  let p = centre(v.uv); let stay = select(8.0, u.look.z / max(u.ahead.w, 0.001), u.ahead.w > 0.001);
  // Une image courte est invoquée plus vite.
  let a = u.look.z * clamp(7.0 / max(stay, 1.0), 1.0, 2.6);
  let draw = slip(0.15, 1.75, a); let power = slip(1.15, 2.55, a); let flash = exp(-pow((a - 2.75) / 0.26, 2.0)); let open = slip(2.45, 3.45, a); let lit = slip(2.95, 4.10, a); let calm = slip(3.3, 5.2, a);
  let ink = mix(gleam(u.accent.rgb), vec3f(1.0), 0.10); let hot = mix(ink, vec3f(0.88, 0.95, 1.0), 0.35 + 0.45 * power * (1.0 - calm)); let beam = mix(gleam(u.second.rgb), vec3f(0.80, 0.92, 1.0), 0.62);
  let pulse = 1.0 + (0.55 * u.bass + 0.25 * u.beat) * v.force * calm; let ro = vec3f(0.22 * sin(u.time * 0.13), 1.55, -4.2); let fw = normalize(vec3f(0.0, 0.95, 0.0) - ro); let ri = normalize(cross(vec3f(0.0, 1.0, 0.0), fw)); let up_ = cross(fw, ri); let rd = normalize(fw * LENS + ri * p.x - up_ * p.y);
  let s = -ro.y / min(rd.y, -0.001); let q = (ro + rd * s).xz; let r = length(q) / WIDE; let down = rd.y < -0.02;

  // L'image, à sa place, et la largeur sur laquelle le voile s'est ouvert.
  let zoom = 1.06 + 0.035 * slip(2.6, 12.0, a); let body = seen_at(heart(), zoom, v.shift * 0.4); let mid = select(0.0, body.x, u.subject.z > 0.5) * 0.8; let ragged = (fbm(vec2f(p.y * 5.0 + u.time * 1.9, 3.0 + sign(p.x - 0.01) * 4.0)) - 0.45) * 0.42 * sqrt(max(1.0 - open, 0.0)); let edge = abs(p.x - mid * (1.0 - open)) - open * (ratio() * 0.5 + abs(mid) + 0.12) + ragged + 0.05 * (1.0 - open); let fade = mix(0.17, 0.05, open); let mask = smoothstep(fade, -fade, edge) * step(2.45, a);
  var c = vec3f(0.0);
  if (mask < 1.0) {
    let glow = draw * 0.35 + power * 1.3 + flash; var l = far(v.uv) * 0.05;
    if (down && q.y < 7.0) {
      // Dalles, éclairées par le cercle.
      let slab = q / 0.82; let w = abs(fract(slab) - 0.5); let h = hash(floor(slab)); let foot = px() * s / LENS; let joint = smoothstep(0.500 - foot * 1.5 - 0.012, 0.500, max(w.x, w.y)); let grain = noise(q * 26.0) * 0.55 + noise(q * 71.0) * 0.45;
      l = vec3f(0.060, 0.066, 0.085) * (0.45 + 0.35 * h + 0.55 * grain) * (1.0 - 0.75 * joint); l = l * (0.55 + (ink * 1.6 + beam * power * 2.0) * glow * exp(-max(r - 0.9, 0.0) * 1.7) * 1.6) * exp(-max(s - 4.0, 0.0) * 0.16);
      // Le vent chasse la poussière hors du cercle.
      if (power > 0.01) { let x = atan2(q.x, -q.y) / TAU + 0.5; l += beam * smoothstep(0.55, 0.95, reel(x * 26.0, r * 3.2 - u.time * 2.6, 26.0) * 0.65 + reel(x * 80.0, r * 7.0 - u.time * 4.4, 80.0) * 0.35) * smoothstep(0.7, 1.1, r) * exp(-max(r - 1.0, 0.0) * 1.3) * power * 0.40; }
    } else {
      // Au fond, des piliers et leurs arcs.
      let d = (7.0 - ro.z) / max(rd.z, 0.05); let w = ro + rd * d; let x = (fract(w.x / 2.6 + 0.5) - 0.5) * 2.6; let pil = abs(abs(x) - 1.3); let arch = length(vec2f(x, max(w.y - 2.9, 0.0))) - 0.98; let wall = smoothstep(-0.02, 0.03, arch); let round_ = sqrt(max(1.0 - pow(min(pil / 0.32, 1.0), 2.0), 0.0));
      let light = exp(-length(vec2f(w.x * 0.32, (w.y - 0.6) * 0.45))) * glow; l = vec3f(0.050, 0.055, 0.075) * wall * (0.35 + round_ * 0.9) * (0.62 + 0.38 * fbm(w.xy * vec2f(9.0, 5.0))) * (0.55 + (ink * 1.3 + beam * power * 2.2) * light * 3.4) + beam * light * 0.018 * (1.0 - wall);
    }
    c = l;
  }
  if (mask > 0.0) {
    let at = place(v.uv, u.photo.x, zoom, v.shift * 0.4); let f = contour(at); let m = inside(f); var pic = at_now(at, v.uv); let back_ = mix(beam, vec3f(1.0), 0.45);
    if (lit < 1.0) {
      // D'abord une ombre dans la lumière ; sans sujet net, les clairs percent les premiers.
      let ghost = select(back_ * (0.62 + 0.5 * luma(pic)), mix(back_ * 1.05, pic * 0.05 + ink * 0.10 * exp(f.x * 26.0), m), u.subject.z > 0.5); pic = mix(ghost, pic, lit) + back_ * exp(-abs(f.x) * 30.0) * u.subject.z * (1.0 - lit) * 0.55;
    }
    // Le même cercle, dressé derrière le sujet.
    if (u.subject.z > 0.5 && m < 1.0 && lit > 0.0) {
      let o = p - body; let n = vec2f(o.x / 0.94, o.y) / 0.47; let z = sigil(n, px() / 0.47, 1.0, u.time * 1.5 + 40.0); let away = (1.0 - m) * smoothstep(0.0, 0.012, f.x) * lit;
      pic = pic * (1.0 - 0.38 * away * smoothstep(1.25, 0.70, length(n))) + (hot * z.x * 0.85 + ink * z.y * 0.55) * away * pulse;
    }
    c = mix(c, pic, mask);
  }
  // Le bord du voile rayonne des deux côtés.
  if (open < 1.0) { c += mix(beam, vec3f(1.0), 0.45) * exp(-abs(edge) * 11.0) * (1.0 - open) * step(2.45, a) * slip(2.45, 2.60, a) * 0.9; }
  // Le cercle au sol ; une fois l'image là, il reste à ses pieds.
  let there = mix(1.0, 0.52, calm);
  if (down && r < 2.2) {
    let foot = px() * s / LENS / WIDE * (0.6 + 0.35 / max(-rd.y, 0.12)); let z = sigil(q / WIDE, foot, draw, u.time * (1.0 + 2.0 * power * (1.0 - calm))); let wave_ = exp(-abs(r - since() * 0.9) * 16.0) * exp(-since() * 1.6) * calm;
    let say = 1.0 + 1.2 * loopband(atan2(q.y, q.x) / TAU) * v.force * calm; c = c * (1.0 - 0.42 * calm * smoothstep(1.15, 0.6, r)) + (hot * z.x * (0.95 + 0.75 * power) * say + ink * z.y * (0.75 + 0.9 * power)) * there * pulse + ink * wave_ * 0.7;
    c += beam * power * (1.0 - calm) * smoothstep(1.02, 0.80, r) * (0.10 + 0.55 * flash);
  }
  // Un second cercle tourne au-dessus.
  let over = slip(0.95, 1.95, a) * (1.0 - slip(3.0, 3.8, a)); if (over > 0.0 && rd.y > 0.02) { let k = (2.30 - ro.y) / rd.y; let o = (ro + rd * k).xz / 1.12; if (dot(o, o) < 3.0) { let z = sigil(o, px() * k / LENS / 1.12 * (0.6 + 0.30 / max(rd.y, 0.10)), over, -u.time * 2.2); c += (hot * z.x * 1.1 + ink * z.y * 0.8) * over; } }
  // La lumière monte des deux grands anneaux, puis du cœur.
  let rise = power * (1.0 - 0.90 * calm); if (rise > 0.01) { let bolts = slip(1.5, 2.2, a) * (1.0 - slip(3.2, 4.0, a)); let far_ = curtain(ro, rd, WIDE, 0.35 + 1.0 * power, rise, bolts, 1.0); let near = curtain(ro, rd, WIDE * 0.49, 0.5 + 1.9 * power, rise, 0.0, 4.0); c += beam * (far_.x * 0.42 + near.x * 0.50) + mix(ink, vec3f(1.0), 0.45) * (far_.y + near.y) * 0.85; }
  // Le cœur s'embrase juste avant l'apparition.
  let core = exp(-abs(p.x) * (9.0 - 6.5 * slip(2.2, 2.8, a))) * smoothstep(0.62, 0.0, p.y - 0.28) * slip(1.7, 2.75, a) * (1.0 - slip(2.75, 3.6, a)); c += mix(beam, vec3f(1.0), 0.5) * (core * 0.90 + flash * 0.34);
  // Fumée au ras du sol, le temps que tout retombe.
  let mist = slip(2.6, 3.2, a) * (1.0 - slip(4.4, 7.0, a)) * smoothstep(0.02, 0.45, p.y); if (mist > 0.01) { let n = fbm(vec2f(p.x * 2.2 - sign(p.x) * a * 0.10, p.y * 4.0 + u.time * 0.12)); c = mix(c, mix(beam, vec3f(0.85, 0.88, 0.95), 0.5) * (0.35 + 0.55 * n), smoothstep(0.35, 0.80, n) * mist * 0.72); }
  // L'écran d'avant s'assombrit et laisse place à la salle.
  if (u.look.w < 1.0 && u.drift.w > 5.5) { let e = slip(0.0, 1.0, u.look.w); c = mix(earlier(v.uv, 1.12), c, e); }
  return c / (1.0 + max(luma(c) - 0.85, 0.0) * 0.55);
}
