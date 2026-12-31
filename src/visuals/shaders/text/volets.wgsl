// Tableau de gare : à chaque basse, des volets tournent et passent par d'autres lettres.
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(4.0); let l = lamp(); let v = eye(p); var o = vec4f(0.0);
  // Le caisson derrière les volets : tôle brossée, bord arrondi.
  let q0 = abs(p) - vec2f(w.size.z * 0.5 + 0.20, w.size.w * 0.5 + 0.16) + 0.10; let case_ = length(max(q0, vec2f(0.0))) + min(max(q0.x, q0.y), 0.0) - 0.10; var under = dusk(case_, 0.12, 0.60);
  if (case_ < px()) {
    let t = clamp(1.0 + case_ / 0.035, 0.0, 1.0); let side = normalize(select(vec2f(sign(p.x), 0.0), vec2f(0.0, sign(p.y)), q0.y > q0.x) + 0.0001); let n = normalize(vec3f(side * t * 1.6 + vec2f(0.0, 0.10 * (noise(vec2f(p.x * 3.0, p.y * 160.0)) - 0.5)), 1.0));
    under = upon(paint((vec3f(0.050, 0.053, 0.062) + studio(reflect(-v, n)) * 0.10 + vec3f(1.0) * gloss(n, v, l, 0.35) * 0.20) * mix(0.45, 1.0, smoothstep(-0.10, -0.03, case_)), ink(case_)), under);
  }
  for (var i = 0; i < count(); i++) {
    let g = w.glyphs[i].at; let q = p - vec2f(g.x, 0.0); let row = select(0.0, round(g.y / 0.95 * 2.0) * 0.475, w.life.w > 1.5); let half_ = vec2f(max(g.z - 0.10, 0.27), 0.46); let c = abs(q - vec2f(0.0, row)) - half_ + 0.06;
    let b = length(max(c, vec2f(0.0))) + min(max(c.x, c.y), 0.0) - 0.06; if (b > 0.25) { continue; }
    // Un volet sur deux se retourne, l'un après l'autre.
    let go = step(0.45, dice(f32(i) * 3.0)); let t = clamp((w.low.y - 0.035 * f32(i)) / 0.42, 0.0, 1.0); let turning = go * step(t, 0.999); let beat = t * 4.0; let turn_ = fract(beat); let y = q.y - row;
    let flap = abs(cos(turn_ * 3.14159)); var v2 = p; if (turning > 0.5) { let upper = turn_ < 0.5; if ((upper && y < 0.0) || (!upper && y > 0.0)) { v2.y = row + y / max(flap, 0.08); } }
    var d = letter(i, v2 - g.xy); if (turning > 0.5) { d = swapped(vec2f(v2.x, v2.y - row + g.y), i, hash(vec2f(f32(i), hit() * 5.0 + floor(beat + 0.5)))); }
    // Chaque demi-volet est un peu bombé : la lumière glisse dessus ; la charnière est dans l'ombre.
    let bow = y / 0.46; let n = normalize(vec3f(q.x * 0.10, bow * 0.32 + (0.5 - flap * 0.5) * turning * sign(y) * 1.6, 1.0)); let lit = 0.55 + 0.55 * max(dot(n, l), 0.0); let hinge = 1.0 - 0.60 * exp(-abs(y) / 0.030); let seam = smoothstep(0.003, 0.010, abs(y));
    let shade_ = lit * hinge * mix(1.0, 0.45 + 0.55 * flap, turning); let plate = mix(vec3f(0.050, 0.053, 0.064), vec3f(0.115, 0.120, 0.140), 0.5 - bow * 0.5) * (1.0 + 0.9 * smoothstep(-0.022, 0.0, b)) + vec3f(0.55, 0.60, 0.70) * gloss(n, v, l, 0.45) * 0.16;
    let c2 = mix(mix(vec3f(1.0, 0.93, 0.75), one(), 0.35), two(), turning * 0.5) * (0.95 + 0.4 * k); var body = mix(plate * shade_, c2 * shade_ * 1.12, ink(d)) * mix(0.18, 1.0, seam);
    // Axes de métal de chaque côté.
    let pin = max(abs(abs(q.x) - half_.x + 0.018) - 0.018, abs(y) - 0.050); body = mix(body, vec3f(0.42, 0.44, 0.48) * (0.45 + 0.8 * smoothstep(0.05, -0.05, y)), ink(pin)); o = upon(upon(paint(body, ink(b)), vec4f(0.0, 0.0, 0.0, 0.70 * exp(-max(b, 0.0) / 0.030))), o);
  }
  return upon(o, under);
}
