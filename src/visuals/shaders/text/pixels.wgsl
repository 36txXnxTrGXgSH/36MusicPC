// Jeu d'arcade à gros pixels : les lettres sautent l'une après l'autre à chaque basse. Trois tons par
// couleur, comme les vieux jeux : reflet en haut à gauche, ombre en bas à droite.
fn decor(uv: vec2f) -> vec3f { return tube_(uv) + stars(floor(uv * vec2f(ratio(), 1.0) * 90.0) / 90.0 / vec2f(ratio(), 1.0)) * 0.8; }
fn ground() -> f32 { return 9.0; }
const CELL: f32 = 0.0667;
fn pose(i: i32) -> vec4f { let t = w.low.y - 0.045 * f32(i); let j = max(sin(clamp(t * 7.5, 0.0, 3.14159)), 0.0) * (0.10 + 0.20 * w.low.z) * w.mode.z; return vec4f(0.0, -round(j / CELL) * CELL, 0.0, 1.0); }
fn on(p: vec2f) -> f32 { return within(p, 0.40).d; }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let c = floor(p / CELL); let q = (c + 0.5) * CELL; let d = word(q).d; let k = kick(4.0); let f = fract(p / CELL) - 0.5; let e = px() / CELL; let grid = smoothstep(0.5, 0.5 - 2.0 * e, max(abs(f.x), abs(f.y)));
  let y = clamp(q.y / max(w.size.w, 0.5) + 0.5, 0.0, 1.0); let band_ = floor(y * 5.0 + 0.5) / 5.0; let front = mix(mix(vec3f(1.0), one(), min(band_ * 1.8, 1.0)), two(), max(band_ * 1.6 - 0.6, 0.0));
  let flash_ = step(0.55, k) * step(0.5, fract(c.x * 0.5 + c.y * 0.5));
  if (d < 0.0) {
    // Une diagonale de lumière balaie les pixels par pas.
    let high = step(0.0, on(q - CELL * vec2f(0.0, 1.0))) + step(0.0, on(q - CELL * vec2f(1.0, 0.0))); let low_ = step(0.0, on(q + CELL * vec2f(0.0, 1.0))) + step(0.0, on(q + CELL * vec2f(1.0, 0.0)));
    let sweep = step(abs(c.x + c.y - floor(-20.0 + 90.0 * fract(u.time * 0.16 + steps(4.0) * 0.125))), 1.0); let bump = 1.0 + 0.10 * (0.5 - max(f.x, f.y)); var col = front;
    if (low_ > 0.5) { col = front * vec3f(0.48, 0.40, 0.58); } if (high > 0.5) { col = mix(front, vec3f(1.0), 0.72); } return paint(mix(col, vec3f(1.0), max(flash_ * 0.8, sweep * 0.65)) * bump * mix(0.80, 1.0, grid), 1.0);
  }
  // Contour sombre d'un pixel, puis ombre portée en deux marches.
  if (d < CELL * 1.05) { return paint(vec3f(0.03, 0.02, 0.07), 1.0); } if (on(q - CELL * vec2f(1.0, 2.0)) < CELL * 0.5) { return paint(two() * 0.34, 1.0); } if (on(q - CELL * vec2f(2.0, 3.0)) < CELL * 0.5) { return paint(two() * 0.13, 0.92); }
  return light(one() * exp(-d / 0.14) * 0.25 * k);
}
