// « Lumière noire » : un mur de briques dans le noir. Une lampe ultraviolette passe : l'image y est peinte à
// l'encre fluorescente, et reste un moment allumée derrière elle, au son.
fn effect(v: View) -> vec3f {
  let f = v.force; let p = vec2f(v.uv.x - 0.5, 0.5 - v.uv.y) * vec2f(ratio(), 1.0); let wide = ratio() * 0.5; let dark = 1.0 - turn_off();
  // Le mur : briques, joints et grain.
  let g = p * vec2f(7.0, 17.0); let row = floor(g.y); let b = vec2f(g.x + 0.5 * (row % 2.0), g.y); let id = floor(b); let e = abs(fract(b) - 0.5); let foot = px() * 17.0; let joint = max(smoothstep(0.475 - foot * 0.4, 0.49, e.x), smoothstep(0.42 - foot, 0.46 + foot, e.y)); let grain = noise(p * 90.0) * 0.5 + noise(p * 230.0) * 0.5; let wall = (0.55 + 0.35 * hash(id + 3.0) + 0.35 * (grain - 0.5)) * (1.0 - 0.55 * joint);
  // L'encre : les contours et les couleurs de l'image, poussées à fond.
  let at = place(v.uv, u.photo.x, v.zoom, v.shift); let c = scene_(v); let l = luma(c); let mean = mean_(); let line = smoothstep(0.045, 0.17, edges(at, 0.9)); let top_ = max(max(c.r, c.g), c.b); let low_ = min(min(c.r, c.g), c.b); let sat = (top_ - low_) / max(top_, 0.04); var pure = (c - low_) / max(top_ - low_, 0.03);
  let x = v.uv.x * 0.6 + v.uv.y * 0.4; let wheel = hue(fract(0.83 + 0.55 * x + 0.02 * u.time)); pure = mix(wheel, pure, smoothstep(0.10, 0.35, sat)); pure = mix(pure, vec3f(luma(pure)), -0.25); let fluo = max(pure, vec3f(0.0)) * vec3f(1.0, 1.0, 1.15); let body = smoothstep(mean * 0.75, mean * 1.9 + 0.12, l); let stroke_ = clamp(line * 1.1 + body * 0.62 + inside(contour(at)) * 0.16, 0.0, 1.15) * (0.55 + 0.45 * smoothstep(0.25, 0.5, grain)) * (1.0 - 0.35 * joint);
  // Deux lampes : l'une balaie le mur, l'autre saute sur les coups. L'encre garde un peu de leur passage.
  let sweep = sin(u.time * 0.55 + 0.4 * u.level1.x); let a = vec2f(sweep * wide * 0.80, 0.10 * sin(u.time * 0.9)); let z = hop(2.0, 4.0) * vec2f(wide, 0.5) * 0.62; let r = 0.215 + 0.10 * u.level1.x * f; let da = length((p - a) * vec2f(1.0, 0.72)) - r; let dz = length(p - z) - (0.14 + 0.12 * u.beat * f);
  let trail = sweep_trail(p.x, wide); let uv_ = spot(da, 0.09).x + 0.85 * spot(dz, 0.07).x; let kept = trail * 0.62 * (0.7 + 0.5 * u.level1.y);
  // Sur un temps fort, tout le mur répond une fraction de seconde.
  let pulse = exp(-u.shape.w * 7.0) * (0.16 + 0.30 * u.bass) * f; let shine = clamp(uv_ + kept + pulse, 0.0, 1.35) * dark; let part = 0.55 + 0.80 * band(fract(x * 1.3)) * f; let spark = step(0.985, hash(floor(p * 150.0) + floor(u.time * 9.0))) * u.level1.z * 1.6;
  let violet = vec3f(0.24, 0.07, 0.62); var o = wall * (violet * (uv_ * 0.42 + pulse * 0.20) + vec3f(0.010, 0.010, 0.022)) * dark; o = mix(o, vec3f(0.0), clamp(stroke_, 0.0, 1.0) * 0.55 * min(shine, 1.0)); o += fluo * stroke_ * shine * (part + spark) * 1.15; o += fluo * shine * 0.055 * smoothstep(0.0, 0.4, l);
  return o + violet * (spot(da, 0.09).y + spot(dz, 0.07).y) * 0.55 * dark;
}
// Ce que la lampe vient de quitter : elle passe en sinus, on retrouve quand elle était là.
fn sweep_trail(x: f32, wide: f32) -> f32 { var o = 0.0; for (var i = 1; i < 9; i++) { let t = u.time - 0.16 * f32(i); let a = sin(t * 0.55) * wide * 0.80; o = max(o, smoothstep(0.26, 0.06, abs(x - a)) * pow(0.80, f32(i))); } return o; }
