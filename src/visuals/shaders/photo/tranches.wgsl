// « Tranches » : l'image est taillée en lames épaisses. Sur les passages du morceau elles s'écartent, chacune
// nette avec sa tranche et son ombre, restent un moment ouvertes, puis se remettent en place.
fn effect(v: View) -> vec3f {
  let tall = hash(vec2f(u.photo.w, 3.0)) < 0.6; let wide = select(1.0, ratio(), tall); let long_ = select(ratio(), 1.0, tall); let n = select(8.0, 13.0, tall); let p = select(v.uv.yx, v.uv, tall); let f = min(v.force, 1.3);
  // Ouverture : à l'arrivée de l'image, puis sur chaque passage. Les lames partent l'une après l'autre.
  let raw = floor(p.x * n); var c = blurry(v.uv, 4.5) * 0.16; var best = vec3f(0.0); var done = false; var shade = 0.0;
  // La lame d'à côté peut déborder d'un cheveu et jeter son ombre : on regarde aussi la précédente.
  for (var i = 0; i < 2 && !done; i++) {
    let id = raw - f32(i); if (id < 0.0) { continue; } let x = (id + 0.5) / n; let h = hash2(vec2f(id, u.eye.x)); let late = 0.030 * abs(id - floor(n * 0.5)); let t = since() - late; let first = u.eye.w < 0.5; let age = u.look.z - late; let b = band(abs(x * 2.0 - 1.0) * 0.9);
    let apart = select(back_out(clamp(t / 0.34, 0.0, 1.0)) * (1.0 - slip(1.55, 2.25, t)), 1.0 - slip(1.10, 1.90, age), first); let side = select(-1.0, 1.0, i32(id) % 2 == 0);
    // Au repos, un simple joint et un léger souffle ; ouvertes, un vrai vide et un grand décalage.
    let slide = side * (0.006 + 0.012 * b * f + (0.085 + 0.095 * h.x) * apart * f); let gap = 0.018 + 0.200 * apart * min(f, 1.0); let y = p.y + slide; let lift = apart * (0.35 + 0.65 * h.y);
    let grow = 1.0 + 0.035 * lift; let at = vec2f((p.x - x) / grow + x, (y - 0.5) / grow + 0.5); let s = (at.x - x) * n; let half_ = 0.5 - gap * 0.5; let px_ = n / (select(u.size.y, u.size.x, tall)); let e = abs(s) - half_; let end_ = (abs(at.y - 0.5) - 0.5) * long_ * u.size.y / select(ratio(), 1.0, tall);
    if (e < px_ && end_ < 1.0) {
      let q = select(vec2f(at.y, at.x), vec2f(at.x, at.y), tall); var pic = shot(v, q); let r = (s + half_) / (2.0 * half_);
      // La lame prend la lumière : arête claire à gauche, chant sombre à droite.
      let rim = 0.010 + 0.040 * apart; pic *= 1.0 + 0.10 * b * f - 0.10 * apart * r; pic = mix(pic, pic * 0.30, smoothstep(1.0 - rim * 1.3, 1.0 - rim * 1.3 + 0.012, r) * min(apart * 3.0 + 0.35, 1.0)); pic += mix(tint(x), vec3f(1.0), 0.65) * smoothstep(rim, 0.0, r) * (0.10 + 0.55 * apart) ; let sweep = (at.y + at.x * 0.4 - fract(t * 0.55) * 2.0 + 0.3); pic += vec3f(1.0, 0.97, 0.90) * exp(-sweep * sweep * 90.0) * 0.16 * apart * step(0.0, t);
      c = mix(c, pic * (1.0 - shade), smoothstep(px_, -px_, e)); done = true;
    } else { let d = (p.x - x) * n - half_ * grow; let drop_ = smoothstep(0.32, 0.0, d) * step(0.0, d) * (0.25 + 0.55 * lift); shade = max(shade, drop_ * 0.75); c *= 1.0 - drop_ * 0.6; let glow = exp(-abs(d) * 9.0) * apart * (0.05 + 0.22 * b * f); c += tint(x) * glow; }
  }
  return c;
}
fn back_out(x: f32) -> f32 { let k = x - 1.0; return 1.0 + 2.4 * k * k * k + 1.4 * k * k; }
