// Lettres bâties en cubes ; la basse soulève des colonnes de blocs qui retombent en place.
const CELL: f32 = 0.105;
fn full(c: vec2f) -> bool { return within((c + 0.5) * CELL, 0.2).d < 0.012; }
fn lift(c: vec2f) -> f32 { let t = w.low.y - 0.10 * hash(vec2f(c.x, 5.0)); let j = max(sin(clamp(t * 6.5, 0.0, 3.14159)), 0.0); return j * step(0.42, dice(c.x * 3.0)) * 0.22 * w.low.z * w.mode.z; }
fn skin(c: vec2f, f: vec2f) -> vec3f { let g = hash(c * 5.0 + floor(f * 6.0) * 0.61); let y = (c.y * CELL) / max(w.size.w, 0.5) + 0.5; return mix(one(), two(), clamp(y + 0.25 * (hash(c) - 0.5), 0.0, 1.0)) * (0.66 + 0.26 * g + 0.10 * hash(c + 9.0)); }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let side = CELL * 0.46; let k = kick(4.0);
  // Le cube de devant d'abord, puis le dessus et le côté de ses voisins.
  let x = floor(p.x / CELL); let up = lift(vec2f(x, 0.0)); let q = vec2f(p.x, p.y + up); let c = floor(q / CELL); let f = fract(q / CELL);
  if (full(c)) {
    // Arêtes claires en haut à gauche, creux sombre là où un voisin touche.
    let e = max(px() / CELL, 0.03); let edge = smoothstep(0.0, 0.06 + e, min(min(f.x, f.y), min(1.0 - f.x, 1.0 - f.y))); let hi = smoothstep(0.16, 0.06, min(f.x, f.y)) * step(max(f.x, f.y), 0.94); let lo = smoothstep(0.84, 0.95, max(f.x, f.y));
    let sweep = exp(-abs(c.x * 0.6 + c.y + 6.0 - 46.0 * fract(u.time * 0.09 + steps(4.0) * 0.125)) * 0.9); return paint(skin(c, f) * mix(0.45, 1.0, edge) * (0.92 + 0.38 * hi - 0.26 * lo + 0.22 * (0.5 - f.y)) + (0.25 * k + 0.30 * sweep) * edge, 1.0);
  }
  for (var j = 1; j < 6; j++) {
    let s = f32(j) / 5.0 * side; let b = p + vec2f(-s, s); let bx = floor(b.x / CELL); let bq = vec2f(b.x, b.y + lift(vec2f(bx, 0.0))); let bc = floor(bq / CELL);
    if (full(bc)) {
      let g = fract(bq / CELL); let deep = 1.0 - 0.45 * s / side;
      if (g.y < s / CELL + 0.10 && g.y < 0.52) { let tuft = 0.90 + 0.35 * hash(bc * 3.0 + floor(vec2f(g.x * 6.0, s / side * 4.0))); return paint(mix(skin(bc, g), vec3f(1.0), 0.14) * 1.30 * tuft * mix(0.78, 1.0, deep), 1.0); }
      return paint(skin(bc, g) * 0.40 * deep, 1.0);
    }
  }
  let d = word(p - vec2f(0.07, 0.11)).d; return vec4f(0.0, 0.0, 0.0, 0.62 * smoothstep(0.09, -0.05, d)) + light(one() * exp(-max(d, 0.0) / 0.2) * 0.25 * k);
}
