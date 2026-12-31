// « Nuit d'orage » : pluie et nuit noire. Un éclair montre l'image un instant, puis elle s'efface de la
// mémoire de l'œil, en couleurs passées.
fn effect(v: View) -> vec3f {
  let f = v.force; let p = vec2f(v.uv.x - 0.5, 0.5 - v.uv.y) * vec2f(ratio(), 1.0); let t = since(); let n = u.eye.x; let c = scene_(v); let l = luma(c); let h = hash2(vec2f(n, 5.0)); let hard = 0.65 + 0.35 * max(u.ahead.y, u.ahead.z);
  // Deux ou trois décharges très proches comptent pour un seul éclair ; puis la rémanence.
  let first = exp(-t * 9.0); let again = 0.65 * exp(-abs(t - 0.17) * 16.0) * step(0.10, t); let bright = clamp(first + again, 0.0, 1.0) * hard; let after_ = exp(-t * 0.85) * smoothstep(0.0, 0.25, t);
  let x = (h.x - 0.5) * ratio() * 0.75; let y = 0.5 - p.y; let bend_ = x + 0.17 * zigzag(p.y * 5.0, n) + 0.055 * zigzag(p.y * 21.0, n + 1.0) + 0.015 * zigzag(p.y * 67.0, n + 2.0); let e = abs(p.x - bend_); let reach_ = 0.72 + 0.35 * h.y; let main_ = step(y, reach_); var bolt = (smoothstep(0.0058, 0.0012, e) * 1.4 + 0.42 * exp(-e * 38.0) + 0.14 * exp(-e * 7.0)) * main_;
  for (var i = 0; i < 3; i++) { let j = f32(i); let g = hash2(vec2f(n, j + 20.0)); let y0 = 0.12 + 0.45 * g.x; let side = select(-1.0, 1.0, g.y > 0.5); let z = y - y0; if (z > 0.0 && z < 0.34) { let b = x + 0.17 * zigzag((0.5 - y0) * 5.0, n) + side * z * (0.5 + 0.6 * g.y) + 0.05 * zigzag(z * 17.0, n + j * 5.0); let o = abs(p.x - b); bolt += (smoothstep(0.0032, 0.0006, o) + 0.22 * exp(-o * 60.0)) * (1.0 - z / 0.34); } }
  let blue = vec3f(0.74, 0.84, 1.0); let side_ = 0.55 + 0.75 * exp(-abs(p.x - x) * 1.3); let first_ = u.eye.w < 0.5; let start = select(1.0, slip(0.0, 0.1, t), first_);
  var o = lit(mix(c, vec3f(l), 0.35), blue * bright * 1.75 * side_ * start) + mix(vec3f(l), c, 0.65) * vec3f(0.52, 0.62, 0.98) * (after_ * 0.58 + 0.085 + 0.05 * u.beat * f);
  // L'œil garde les clairs plus longtemps que les sombres.
  o += tint(0.7) * smoothstep(0.35, 0.8, l) * after_ * 0.20; let sky = fbm(p * vec2f(1.6, 3.2) + vec2f(u.time * 0.05, n)); o += blue * smoothstep(0.25, 0.75, p.y + 0.35 * sky) * bright * 0.26 * sky; o += blue * bolt * (bright * 1.2 + 0.30 * exp(-t * 3.2)) * step(0.001, bright);
  // La pluie, et la vitre : des gouttes qui filent sur les basses.
  var rain = 0.0; for (var i = 0; i < 3; i++) { let k = f32(i); let z = 1.0 + 0.8 * k; let q = vec2f(p.x - p.y * 0.12, p.y) * vec2f(34.0, 1.7) * z + vec2f(k * 17.0, u.time * (4.6 + 1.3 * k)); let id = floor(q.x); let a = hash(vec2f(id, k)); let yy = q.y + a * 13.0; if (hash(vec2f(id, floor(yy) + k * 9.0)) < 0.62 - 0.30 * u.level1.x) { continue; } let g = fract(yy); rain += smoothstep(0.5, 0.36, abs(fract(q.x) - 0.5) * (1.9 + z)) * smoothstep(0.0, 0.4, g) * smoothstep(0.7, 0.45, g) * 0.34 / z; }
  return o * (1.0 - turn_off()) + blue * rain * (0.14 + 0.85 * bright + 0.12 * after_);
}
