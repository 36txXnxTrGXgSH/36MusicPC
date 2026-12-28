// Éclats de verre : chacun penche avec sa bande, le plomb s'éclaire au temps fort.
fn spot(id: vec2f) -> vec2f { let h = hash2(id + u.photo.w * 9.0); let a = abs(fract(h + u.time * 0.04 * (0.4 + h)) * 2.0 - 1.0); return 0.1 + 0.8 * a * a * (3.0 - 2.0 * a); }
// Distance au plus près où peut se trouver le centre d'un éclat : il reste entre 0,1 et 0,9 de sa case.
fn least(g: vec2f, f: vec2f) -> f32 { return length(max(abs(g + 0.5 - f) - 0.4, vec2f(0.0))); }
fn effect(v: View) -> vec3f {
  let r = vec2f(ratio(), 1.0); let n = select(5.0, 7.0, u.shape.z > 0.7); let p = v.uv * r * n;
  let base = floor(p); let f = p - base; var mine = vec2f(0.0); var to = spot(base) - f; var near = length(to);
  for (var i = 0; i < 9; i++) {
    let g = vec2f(f32(i % 3) - 1.0, f32(i / 3) - 1.0); if (i == 4 || least(g, f) >= near) { continue; }
    let o = g + spot(base + g) - f; let d = length(o); if (d < near) { near = d; mine = g; to = o; }
  }
  var edge = 9.0;
  for (var i = 0; i < 9; i++) {
    // Le bord avec un éclat est au moins à la moitié de l'écart des distances.
    let g = mine + vec2f(f32(i % 3) - 1.0, f32(i / 3) - 1.0); if (i == 4 || least(g, f) - near >= 2.0 * edge) { continue; }
    let o = g + spot(base + g) - f; edge = min(edge, dot(0.5 * (o + to), normalize(o - to)));
  }
  let id = base + mine; let h = hash2(id * 3.0 + 2.0); let b = band(h.x * 0.85); let k = tint(h.y);
  let wide = (0.020 + 0.055 * u.beat * b) * v.force; let lean = (h - 0.5) * (0.4 + 1.4 * b) * v.force;
  // Un éclat sur sept laisse passer l'image suivante, le temps d'un battement.
  let peek = step(0.86, hash(id + u.subject.w * 0.37)) * smoothstep(0.0, 0.25, u.beat);
  let q = v.uv + (lean * 0.05 - to * 0.10 * b * v.force) / (r * n) * 3.0; var c = shot(v, q);
  if (peek > 0.0) { c = mix(c, coming(q, 1.1), peek); }
  let shine = dot(normalize(vec3f(lean + to * 0.25, 1.0)), normalize(vec3f(-0.4, -0.6, 0.8)));
  c = c * (0.62 + 0.42 * shine + 0.25 * b) + k * 0.10 * b; c += pow(max(shine, 0.0), 24.0) * 0.16;
  let glass = smoothstep(wide, wide + 0.012 + 1.5 * n / u.size.y, edge);
  let lead = u.back.rgb * 0.25 + k * (0.10 + 1.1 * u.beat * b);
  return mix(lead, c, glass) + k * exp(-max(edge - wide, 0.0) * 22.0) * (0.06 + 0.40 * u.beat * b);
}
