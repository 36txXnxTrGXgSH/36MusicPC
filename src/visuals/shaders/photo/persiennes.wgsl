// « Persiennes » : une pièce sombre, le soleil passe entre les lames. Elles s'ouvrent sur les basses, la
// lumière glisse sur l'image et la poussière danse dedans.
fn effect(v: View) -> vec3f {
  let f = v.force; let p = vec2f(v.uv.x - 0.5, 0.5 - v.uv.y) * vec2f(ratio(), 1.0); let dark = 1.0 - turn_off(); let c = scene_(v); let turn_ = 0.30 + 0.10 * sin(u.time * 0.11); let q = rot(turn_) * (p + vec2f(0.05 * sin(u.time * 0.17), 0.0));
  // La fenêtre projetée : ses deux battants, coupés par les lames.
  let n = 15.0; let y = q.y * n + 0.35 * u.time * 0.25; let id = floor(y); let b = band(fract(abs(id) * 0.137 + 0.07)); let open = clamp(0.20 + 0.42 * u.level1.x * f + 0.30 * b * f + 0.25 * exp(-u.shape.w * 5.0) * f, 0.10, 0.92); let blur_ = 0.10 + 0.10 * smoothstep(-0.6, 0.8, q.x); let slat = smoothstep(open * 0.5 + blur_, open * 0.5 - blur_, abs(fract(y) - 0.5)) * mix(1.0, 0.72, smoothstep(0.5, 0.9, open)); let pane = smoothstep(0.03, 0.0, box(q - vec2f(-0.02, 0.0), vec2f(ratio() * 0.44, 0.52), 0.01)); let post = 1.0 - 0.88 * smoothstep(0.030, 0.012, abs(q.x + 0.02));
  let cord = 1.0 - 0.55 * (smoothstep(0.006, 0.002, abs(q.x - ratio() * 0.25)) + smoothstep(0.006, 0.002, abs(q.x + ratio() * 0.29))); let sun = mix(vec3f(1.0, 0.74, 0.42), vec3f(1.0, 0.95, 0.84), smoothstep(0.2, 0.9, u.energy)); let s = slat * pane * post * cord; let tree = 0.80 + 0.30 * noise(q * 3.0 + vec2f(u.time * 0.15, sin(u.time * 0.4) * 0.3)); let light = sun * s * (1.05 + 0.30 * u.beat * f) * tree;
  // Rayons dans l'air, vus en biais, avec leur poussière.
  let ray = rot(0.62) * p; let slits = 0.5 + 0.5 * cos((ray.y * n * 0.8 + u.time * 0.09) * TAU); let fog = smoothstep(0.45, 1.0, slits) * smoothstep(-ratio() * 0.6, ratio() * 0.5, p.x + p.y) * (0.6 + 0.6 * noise(ray * vec2f(2.0, 9.0) + u.time * 0.1)); let dust = motes(p, 15.0) * (0.25 + fog) * (0.35 + 0.9 * u.level1.z);
  return lit(c, (light * 1.15 + vec3f(0.10, 0.12, 0.17) * (0.6 + 0.4 * open)) * dark) + sun * (fog * 0.075 + dust * 0.45) * dark;
}
