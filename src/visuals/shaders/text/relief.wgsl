// Lettres massives qui se balancent ; la basse pousse leur épaisseur vers l'avant.
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(4.0); let a = 0.7 * sin(u.time * 0.8); let deep = 0.16 + 0.24 * k; let v = normalize(vec2f(sin(a), 0.62)); let f = p + v * deep * 0.5;
  let front = word(f).d; var s = 0.0; var d = front; var got = false;
  // La tranche se trouve en remontant vers la face, à grands pas loin des lettres.
  for (var j = 0; j < 14 && s < deep; j++) { d = word(f - v * s).d; if (d < px()) { got = true; break; } s += max(d, 0.004); }
  let c = mix(one(), two(), smoothstep(-0.5, 0.5, p.y)); let bevel = smoothstep(-0.055, -0.01, front); let lamp = 0.5 + 0.5 * sin(p.x * 1.3 - p.y * 2.0 + u.time * 1.1);
  let face = c * (0.62 + 0.30 * lamp) + vec3f(1.0) * (bevel * (0.22 + 0.4 * k) * lamp + 0.55 * exp(-abs(p.x * 0.6 - p.y - 3.5 + 7.0 * fract(u.time * 0.12 + steps(4.0) * 0.125)) * 6.0));
  let side = c * mix(0.42, 0.10, s / deep) * (0.7 + 0.5 * k); var o = dusk(word(p - v * deep * 0.9).d, 0.22, 0.55);
  if (got) { o = upon(paint(side, 1.0), o); } return upon(paint(face, ink(front)), o) + light(c * exp(-max(front, 0.0) / 0.12) * 0.35 * k);
}
