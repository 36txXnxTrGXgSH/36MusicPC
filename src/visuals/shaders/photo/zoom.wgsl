// Montage nerveux : sur une frappe, coupe nette en gros plan avec un flou de vitesse, recul rapide,
// puis lent retour à l'image entière.
fn effect(v: View) -> vec3f {
  let t = since(); let f = v.force; let n = u.eye.x; let first = u.eye.w < 0.5; let h = hash2(vec2f(n, 11.0)); let g = hash2(vec2f(n, 23.0)); let soon = slip(0.14, 0.0, until());
  // Un coup sur deux vise le sujet ; un sur quatre plonge vers lui au lieu de reculer.
  let mid = mix(heart(), vec2f(0.22 + 0.56 * h.x, 0.24 + 0.50 * h.y), select(0.75, 0.10, i32(n) % 2 == 0)); let dive = i32(n) % 4 == 3; let hard = 0.7 + 0.3 * max(u.ahead.y, u.ahead.z);
  let tight = mix(1.0, mix(2.7, 2.0, g.x), hard * min(f, 1.25)); let slow = min(t / 3.2, 1.0);
  var near = mix(mix(tight, 1.0 + (tight - 1.0) * 0.42, slip(0.10, 0.42, t)), 1.02, slip(0.40, 3.4, t)); if (dive) { near = 1.0 + (tight - 1.0) * (0.62 * slip(0.0, 0.30, t) + 0.38 * slow); } if (first) { near = 1.02 + 0.05 * slow; }
  near *= 1.0 + 0.030 * u.beat * f + 0.10 * soon * f; let focus = mix(vec2f(0.5), mid, clamp((near - 1.0) / max(tight - 1.0, 0.01) * 1.6, 0.0, 1.0));
  let shake = vec2f(sin(t * 88.0), cos(t * 71.0)) * 0.012 * exp(-t * 9.0) * f; let roll = (g.y - 0.5) * 0.14 * exp(-t * 3.2) * f; let room = 0.5 / near; let c0 = clamp(focus, vec2f(room), vec2f(1.0 - room));
  let q = rot(roll) * centre(v.uv) / vec2f(ratio(), 1.0) / near + c0 + shake / near;
  // Flou de vitesse en diagonale à la coupe, et juste avant la suivante.
  let way = normalize(vec2f(select(-1.0, 1.0, h.x > 0.5), (h.y - 0.5) * 1.3)); let long = select(0.24 * exp(-t * 15.0) * f, 0.0, first) + 0.10 * soon * f; var c = vec3f(0.0);
  if (long > 0.003) {
    let grain = hash(v.uv0 * u.size * 0.5 + 3.0) - 0.5; for (var i = 0; i < 10; i++) { c += shot(v, q + way * long / near * ((f32(i) + 0.5 + grain) / 10.0 - 0.5)); } c /= 10.0;
  } else { c = shot(v, q); if (u.side.w > 0.5) { let s = (0.0008 + 0.006 * u.beat * u.onset.z) * f; c = vec3f(shot(v, q + vec2f(s, 0.0)).r, c.g, shot(v, q - vec2f(s, 0.0)).b); } }
  // Lueur brève à la coupe, tenue par la clarté de l'image : pas d'écran blanc.
  let mean = mean_(); let burst = select(exp(-t * 13.0), 0.0, first) * hard * f; let k = c * (1.0 + 0.42 * burst) + tint(0.7) * burst * 0.16 * (1.0 - mean);
  let bar = 0.055 * exp(-t * 2.2) * f * step(0.5, u.eye.w); return k * smoothstep(-px(), px(), 0.5 - bar - abs(v.uv.y - 0.5)) * (1.0 - 0.35 * soon);
}
