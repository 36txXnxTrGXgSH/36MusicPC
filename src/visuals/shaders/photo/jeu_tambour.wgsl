// « Tambour » : les notes du morceau roulent vers la cible ; l'image du moment trône au-dessus et
// celles du dossier sautent de chaque côté, à gauche sur les rouges, à droite sur les bleues. Derrière, le
// pays défile sans fin.
const RED = vec3f(0.95, 0.30, 0.22); const BLUE = vec3f(0.28, 0.66, 0.92); const ROW = 0.255; const TALL = 0.105;
fn disc(e: vec2f, r: f32, col: vec3f, c: vec3f, glow: f32) -> vec3f {
  let l = length(e); let s = px(); if (l > r + s) { return c; }
  var o = mix(c, vec3f(0.03), smoothstep(r + s, r - s, l)); o = mix(o, vec3f(0.97, 0.95, 0.90), smoothstep(r * 0.93 + s, r * 0.93 - s, l)); let body = col * (1.10 - 0.45 * (e.y / r * 0.5 + 0.5)) + vec3f(0.30) * exp(-length(e + vec2f(r * 0.28, r * 0.36)) / r * 5.0); return mix(o, body * (1.0 + 0.4 * glow), smoothstep(r * 0.76 + s, r * 0.76 - s, l));
}
fn effect(v: View) -> vec3f {
  let f = v.force; let p = centre(v.uv); let r = ratio(); let left = -r * 0.5; let goal = left + 0.40 * min(r / 1.6, 1.0); let speed = (r * 0.5 - goal) / 2.1; var red = 0.0; var blue = 0.0; var roll = 0.0;
  for (var i = 0; i < 16; i++) { let n = gem(i); if (n.x > 0.0) { break; } let k = i32(n.y) % 64; let e = exp(n.x * 9.0); let long = floor(n.y / 64.0) * 0.02; if (long > 0.0 && -n.x < long) { roll = 1.0; } if (k % 2 == 0) { red = max(red, e); } else { blue = max(blue, e); } }
  var c = vista(vec2f(p.x, 0.145 - p.y), r * 0.5, u.time * 0.075, 1.0) * (0.86 + 0.10 * u.level1.x); let sun = p - vec2f(0.0, -0.10); let a = atan2(sun.y, sun.x) / TAU; c += tint(0.6) * 0.055 * step(0.5, fract(a * 16.0 + u.time * 0.025)) * exp(-length(sun) * 1.4) * (0.3 + 0.7 * u.beat) * step(p.y, 0.145); c = rained(c, p);
  // Danseurs : deux rangées d'images qui sautent avec leurs notes.
  let half_ = vec2f(clamp(aspect(), 0.75, 1.9), 1.0) * 0.268 * min(1.0, 1.72 / max(aspect(), 1.0)); let mid = vec2f(0.0, -0.170 - 0.010 * u.up.x * f); let side = select(-1.0, 1.0, p.x > 0.0); let hop = select(red, blue, side > 0.0); let size = 0.235;
  for (var i = 2; i >= 0; i--) {
    let k = f32(i); let jump = 4.0 * hop * (1.0 - hop) * (0.055 + 0.02 * k) * f; let at = vec2f(side * (half_.x + 0.035 + size * (0.42 + k * 0.80)), -0.030 - 0.055 * k * 0.4 - jump); if (at.x * side > r * 0.5 + size * 0.5) { continue; }
    let lean = side * (0.07 + 0.05 * k) + 0.10 * side * (hop - 0.3) * hop; var q = rot(lean) * (p - at) / (1.0 + 0.10 * hop);
    // À l'arrivée d'une image, les cartes se retournent l'une après l'autre.
    let e_ = select(1.0, slip(0.16 * k, 0.16 * k + 0.55, u.look.w), u.look.w < 1.0 && u.drift.w > 5.5); q.x /= max(abs(cos(e_ * 3.14159)), 0.03); let d = box(q, vec2f(size * 0.5), 0.012); let h = fract(k * 0.3125 + side * 0.22 + 0.5 + (u.photo.w - select(0.0, 1.0, e_ < 0.5)) * 0.0625 + 1.0);
    c *= 1.0 - 0.45 * exp(-max(box(q - vec2f(0.0, 0.010), vec2f(size * 0.5), 0.012), 0.0) * 34.0); if (d < px()) { let pic = tile(floor(h * 16.0), q / (size * 0.955) + 0.5, size); c = mix(c, mix(pic * (0.78 + 0.35 * hop), vec3f(0.96, 0.94, 0.89), smoothstep(-0.0075 - px(), -0.0075 + px(), d)), covered(d)); }
  }
  let o = p - mid; let d = box(o, half_ * (1.0 + 0.020 * u.beat * f), 0.012); c *= 1.0 - 0.55 * exp(-max(box(o - vec2f(0.0, 0.012), half_, 0.012), 0.0) * 24.0);
  c = mix(c, crop(o / half_ * 0.5, half_.x / half_.y, vec2f(0.5), 1.0, half_.y * 2.0), covered(d)); c += mix(tint(v.uv.x), vec3f(1.0), 0.35) * exp(-abs(d) * u.size.y * 0.28) * (0.45 + 0.8 * u.beat);
  // La bande où roulent les notes.
  let y = p.y - ROW; let in_ = abs(y) - TALL; let deep = smoothstep(px(), -px(), in_);
  if (in_ < 0.03) {
    var b = vec3f(0.075, 0.070, 0.085) + 0.05 * exp(-abs(y) * 26.0); let beat_ = 60.0 / u.go.z; let ahead = (p.x - goal) / speed; let bar = abs(fract((ahead + u.shape.w) / beat_ + 0.5) - 0.5) * beat_ * speed; b += vec3f(0.22) * smoothstep(0.0022, 0.0006, bar) * step(0.0, ahead);
    b += (RED * red + BLUE * blue) * exp(-abs(p.x - goal) * 3.4) * 0.55 * f; c = mix(c, b, deep * 0.94); c = mix(c, vec3f(0.02), smoothstep(0.010, 0.006, abs(in_)));
    // Cible, puis éclats.
    let g = p - vec2f(goal, ROW); let l = length(g); c = mix(c, vec3f(0.42), smoothstep(0.0035 + px(), 0.0035, abs(l - 0.066)) * 0.9); c = mix(c, vec3f(0.30), smoothstep(0.0025 + px(), 0.0025, abs(l - 0.092)) * 0.7);
    if (in_ < 0.0) {
      for (var i = 15; i >= 0; i--) {
        let n = gem(i); if (n.x > 2.4) { continue; } let k = i32(n.y) % 64; let long = floor(n.y / 64.0) * 0.02; let col = select(BLUE, RED, k % 2 == 0); let big = select(0.054, 0.080, k >= 2); let x0 = goal + n.x * speed;
        if (long > 0.0 && n.x + long > 0.0) {
          // Roulement : une longue barre jaune.
          let from_ = max(x0, goal); let to = goal + (n.x + long) * speed; let q = vec2f(p.x - clamp(p.x, from_, to), y); let gold = vec3f(1.0, 0.78, 0.16); let e = length(q); c = mix(c, vec3f(0.97, 0.95, 0.90), smoothstep(big + px(), big - px(), e)); c = mix(c, gold * (1.0 - 1.8 * y), smoothstep(big * 0.82 + px(), big * 0.82 - px(), e)); if (n.x > 0.0) { c = disc(p - vec2f(x0, ROW), big, gold, c, u.beat); }
        } else if (n.x > 0.0) { c = disc(p - vec2f(x0, ROW), big, col, c, u.beat); }
      }
    }
    for (var i = 0; i < 16; i++) { let n = gem(i); if (n.x > 0.0) { break; } let t = -n.x; let col = select(BLUE, RED, i32(n.y) % 2 == 0); c += mix(col, vec3f(1.0, 0.9, 0.6), 0.4) * (exp(-abs(l - 0.066 - t * 0.42) * 85.0) * exp(-t * 7.0) + exp(-l * 17.0) * exp(-t * 12.0)) * f; }
  }
  // Notes envolées après la frappe.
  for (var i = 0; i < 16; i++) { let n = gem(i); if (n.x > 0.0) { break; } if (floor(n.y / 64.0) > 0.0 || n.x < -0.55) { continue; } let t = -n.x; let k = i32(n.y) % 64; c = disc(p - vec2f(goal + t * 1.9, ROW - t * 1.75 + t * t * 2.1), select(0.054, 0.080, k >= 2) * (1.0 - t * 0.9), select(BLUE, RED, k % 2 == 0), c, 1.0); }
  // Le tambour, à gauche : peau rouge au centre, bord bleu.
  let g = p - vec2f(left + 0.145 * min(r / 1.6, 1.0), ROW); let l = length(g); let big = 0.118 * (1.0 + 0.045 * max(red, max(blue, roll * u.beat)) * f);
  c *= 1.0 - 0.5 * exp(-max(l - big, 0.0) * 40.0) * step(big, l); if (l < big + px()) {
    let skin = vec3f(0.95, 0.91, 0.82) * (1.0 - 0.9 * g.y); var t = mix(vec3f(0.33, 0.13, 0.08), skin, smoothstep(big * 0.90 + px(), big * 0.90 - px(), l)); t = mix(t, mix(t, BLUE, 0.88), blue * smoothstep(big * 0.66, big * 0.68, l) * smoothstep(big * 0.91, big * 0.89, l)); t = mix(t, mix(t, RED, 0.88), red * smoothstep(big * 0.64, big * 0.62, l)); t *= 1.0 - 0.28 * smoothstep(0.0030, 0.0010, abs(l - big * 0.65)); c = mix(c, t, smoothstep(big + px(), big - px(), l));
  }
  return c;
}
