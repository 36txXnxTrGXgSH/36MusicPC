// Bombe de peinture : dégradé piqué, double contour et coulures qui s'allongent à chaque basse.
fn decor(uv: vec2f) -> vec3f { return wall(uv) * 1.25; }
fn pose(i: i32) -> vec4f { let h = fate(f32(i)) - 0.5; return vec4f(0.0, 0.08 * h, 0.12 * h, 1.05 + 0.08 * h); }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(4.0); let h = word(p); let speck = hash(floor(p * 210.0)); let spray = noise(p * 8.0) - 0.5; var o = paint(two() * 0.8, 0.55 * smoothstep(0.30 + 0.10 * k, 0.0, h.d + 0.16 * spray) * step(0.25 + 0.6 * smoothstep(0.0, 0.32, h.d), speck));
  o = upon(paint(vec3f(0.97), ink(h.d - 0.115)), o); o = upon(paint(vec3f(0.03, 0.02, 0.05), ink(h.d - 0.075)), o); let y = clamp(p.y / max(w.size.w, 0.5) + 0.5 + 0.35 * spray, 0.0, 1.0);
  var c = mix(mix(one(), vec3f(1.0), 0.25 * (1.0 - y)), two(), smoothstep(0.30, 0.85, y)) * (0.88 + 0.16 * speck); c += vec3f(0.9) * exp(-abs(h.d + 0.055 - 0.02 * spray) / 0.010) * smoothstep(0.1, -0.35, h.q.y) * 0.8; o = upon(paint(c + 0.22 * k, ink(h.d)), o);
  // Coulure : une colonne étroite, si la lettre est juste au-dessus.
  let col = floor(p.x * 4.2); let x = (col + 0.25 + 0.5 * fate(col)) / 4.2; let long = (0.12 + 0.55 * fate(col + 50.0)) * (1.0 - exp(-w.life.x * 0.5 - 0.10 * w.mode.w)); let thin = 0.016 + 0.010 * fate(col + 9.0);
  if (abs(p.x - x) < 0.06 && h.d > 0.0 && fate(col + 20.0) > 0.35) {
    var s = 0.0; var got = false; for (var j = 0; j < 8 && s < long; j++) { let d = word(vec2f(x, p.y - s)).d; if (d < 0.01) { got = true; break; } s += max(d * 0.8, 0.02); }
    if (got) { let tip = smoothstep(long, long - 0.05, s); o = upon(paint(mix(two(), one(), 0.3) * 0.9, ink(abs(p.x - x) - thin * (0.6 + 0.4 * tip)) * tip), o); }
  }
  return o;
}
