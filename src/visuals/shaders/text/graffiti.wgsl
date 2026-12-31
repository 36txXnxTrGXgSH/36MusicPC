// Bombe de peinture : dégradé piqué, bloc en profondeur, double contour et coulures qui s'allongent à
// chaque basse.
fn decor(uv: vec2f) -> vec3f { return wall(uv) * 1.25; }
fn pose(i: i32) -> vec4f { let h = fate(f32(i)) - 0.5; return vec4f(0.0, 0.08 * h, 0.12 * h, 1.05 + 0.08 * h); }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(4.0); let h = word(p); if (h.d > 0.70) { return vec4f(0.0); } let speck = hash(floor(p * 210.0)); let spray = noise(p * 8.0) - 0.5; var o = paint(mix(two(), one(), 0.25) * 0.8, 0.62 * smoothstep(0.36 + 0.10 * k, 0.0, h.d + 0.16 * spray) * step(0.25 + 0.6 * smoothstep(0.0, 0.36, h.d), speck));
  // Le bloc : la lettre glissée vers le bas, d'une couleur sombre.
  var deep = h.d; for (var j = 1; j < 5 && h.d > -0.01 && h.d < 0.30; j++) { deep = min(deep, within(p - vec2f(-0.030, 0.036) * f32(j), 0.3).d); }
  o = upon(paint(vec3f(0.97), ink(min(deep, h.d) - 0.110)), o); o = upon(paint(vec3f(0.03, 0.02, 0.05), ink(deep - 0.070)), o); o = upon(paint(two() * (0.20 + 0.10 * speck), ink(deep - 0.022)), o); o = upon(paint(vec3f(0.03, 0.02, 0.05), ink(h.d - 0.042)), o); let y = clamp(p.y / max(w.size.w, 0.5) + 0.5 + 0.35 * spray, 0.0, 1.0);
  var c = mix(mix(one(), vec3f(1.0), 0.30 * (1.0 - y)), two(), smoothstep(0.30, 0.85, y)) * (0.86 + 0.18 * speck);
  // Bulles et nuages de peinture claire dans le bas des lettres.
  let bub = p * vec2f(5.0, 5.0); let id = floor(bub); let o_ = length(fract(bub) - 0.5 - 0.3 * (vec2f(hash(id), hash(id + 4.0)) - 0.5)); let ring_ = smoothstep(0.02, 0.0, abs(o_ - 0.10 - 0.14 * hash(id + 8.0)) - 0.022) * step(0.62, hash(id + 2.0)) * smoothstep(0.35, 0.70, y); c = mix(c, mix(one(), vec3f(1.0), 0.6), ring_ * 0.75);
  if (h.d < 0.0) { let g = slope(h); c += vec3f(0.95) * smoothstep(0.012, 0.004, abs(h.d + 0.045 - 0.012 * spray)) * smoothstep(0.25, 0.85, -g.y - 0.35 * g.x); } o = upon(paint(c + 0.22 * k, ink(h.d)), o);
  // Coulure : une colonne étroite, si la lettre est juste au-dessus.
  let col = floor(p.x * 4.2); let x = (col + 0.25 + 0.5 * fate(col)) / 4.2; let long = (0.12 + 0.55 * fate(col + 50.0)) * (1.0 - exp(-w.life.x * 0.5 - 0.10 * w.mode.w)); let thin = 0.016 + 0.010 * fate(col + 9.0);
  if (abs(p.x - x) < 0.06 && h.d > 0.0 && h.d < long && fate(col + 20.0) > 0.35) {
    var s = 0.0; var got = false; for (var j = 0; j < 8 && s < long; j++) { let d = within(vec2f(x, p.y - s), 0.40).d; if (d < 0.01) { got = true; break; } s += max(d * 0.8, 0.02); }
    if (got) { let tip = smoothstep(long, long - 0.05, s); let drop = thin * (0.6 + 0.4 * tip + 0.7 * exp(-pow((s - long + 0.06) / 0.035, 2.0))); let across = (p.x - x) / drop; o = upon(paint(mix(two(), one(), 0.3) * (0.70 + 0.30 * sqrt(max(1.0 - across * across, 0.0))) + 0.5 * exp(-pow((across + 0.35) * 5.0, 2.0)), ink(abs(p.x - x) - drop) * tip), o); }
  }
  return o;
}
