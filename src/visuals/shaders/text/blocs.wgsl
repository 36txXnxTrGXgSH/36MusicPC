// Lettres bâties en cubes ; la basse soulève des colonnes de blocs qui retombent en place.
const CELL: f32 = 0.105;
fn full(c: vec2f) -> bool { return word((c + 0.5) * CELL).d < 0.012; }
fn lift(c: vec2f) -> f32 { let t = w.low.y - 0.10 * hash(vec2f(c.x, 5.0)); let j = max(sin(clamp(t * 6.5, 0.0, 3.14159)), 0.0); return j * step(0.42, dice(c.x * 3.0)) * 0.22 * w.low.z * w.mode.z; }
fn skin(c: vec2f, f: vec2f) -> vec3f { let g = hash(c * 5.0 + floor(f * 5.0) / 5.0 * 3.0); let y = (c.y * CELL) / max(w.size.w, 0.5) + 0.5; return mix(one(), two(), clamp(y + 0.25 * (hash(c) - 0.5), 0.0, 1.0)) * (0.72 + 0.30 * g); }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let side = CELL * 0.42; var o = vec4f(0.0); let k = kick(4.0);
  // Le cube de devant d'abord, puis le dessus et le côté de ses voisins.
  let x = floor(p.x / CELL); let up = lift(vec2f(x, 0.0)); let q = vec2f(p.x, p.y + up); let c = floor(q / CELL); let f = fract(q / CELL);
  if (full(c)) { let e = max(px() / CELL, 0.02); let edge = smoothstep(0.0, 0.10 + e, min(min(f.x, f.y), min(1.0 - f.x, 1.0 - f.y))); return paint(skin(c, f) * mix(0.62, 1.0, edge) * (0.90 + 0.30 * (0.5 - f.y)) + 0.25 * k * edge, 1.0); }
  for (var j = 1; j < 5; j++) {
    let s = f32(j) / 4.0 * side; let b = p + vec2f(-s, s); let bx = floor(b.x / CELL); let bq = vec2f(b.x, b.y + lift(vec2f(bx, 0.0))); let bc = floor(bq / CELL);
    if (full(bc)) { let g = fract(bq / CELL); let top = g.y < 0.30 + 0.0 * s; return paint(skin(bc, g) * select(0.42, 1.18, g.y < s / CELL + 0.12 && top), 1.0); }
  }
  let d = word(p - vec2f(0.05, 0.08)).d; return dusk(d, 0.10, 0.6) + light(one() * exp(-max(d, 0.0) / 0.2) * 0.25 * k);
}
