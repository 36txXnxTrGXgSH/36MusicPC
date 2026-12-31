// Jeu d'arcade à gros pixels : les lettres sautent l'une après l'autre à chaque basse.
fn decor(uv: vec2f) -> vec3f { return tube_(uv) + stars(floor(uv * vec2f(ratio(), 1.0) * 90.0) / 90.0 / vec2f(ratio(), 1.0)) * 0.8; }
fn ground() -> f32 { return 9.0; }
const CELL: f32 = 0.0667;
fn pose(i: i32) -> vec4f { let t = w.low.y - 0.045 * f32(i); let j = max(sin(clamp(t * 7.5, 0.0, 3.14159)), 0.0) * (0.10 + 0.20 * w.low.z) * w.mode.z; return vec4f(0.0, -round(j / CELL) * CELL, 0.0, 1.0); }
fn on(p: vec2f) -> f32 { return word(p).d; }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let c = floor(p / CELL); let q = (c + 0.5) * CELL; let d = on(q); let k = kick(4.0); let f = fract(p / CELL) - 0.5; let e = px() / CELL; let grid = smoothstep(0.5, 0.5 - 2.0 * e, max(abs(f.x), abs(f.y)));
  let y = clamp(q.y / max(w.size.w, 0.5) + 0.5, 0.0, 1.0); let band_ = floor(y * 5.0 + 0.5) / 5.0; let front = mix(mix(vec3f(1.0), one(), min(band_ * 1.8, 1.0)), two(), max(band_ * 1.6 - 0.6, 0.0));
  let shine = step(on(q - CELL * vec2f(0.0, 1.0)), 0.0); let flash_ = step(0.55, k) * step(0.5, fract(c.x * 0.5 + c.y * 0.5));
  if (d < 0.0) { return paint(mix(mix(vec3f(1.0), front, 0.35 + 0.65 * shine), vec3f(1.0), flash_ * 0.8) * mix(0.80, 1.0, grid), 1.0); }
  // Contour sombre d'un pixel, puis ombre portée.
  if (d < CELL * 1.05) { return paint(vec3f(0.03, 0.02, 0.07), 1.0); } if (on(q - CELL * vec2f(2.0, 2.0)) < CELL * 0.5) { return paint(two() * 0.28, 0.95); }
  return light(one() * exp(-d / 0.14) * 0.25 * k);
}
