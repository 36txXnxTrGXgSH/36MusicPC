// Le même miroir, essuyé de temps en temps : en entier, d'un grand geste ou d'un rond au milieu. La
// buée revient ensuite par plaques.
fn effect(v: View) -> vec3f {
  let r = ratio(); let p = v.uv * vec2f(r, 1.0); let t = since(); let turn = u.eye.x; var w = Wet(vec2f(0.0), 0.0, 0.0, 0.0); beads(p, 24.0, 0.30, 1.0, &w); if (w.cover <= 0.0) { beads(p, 60.0, 0.42, 2.0, &w); } runs(p, 7.0, 4.0, 0.55, &w);
  let mid = vec2f(r * 0.5, 0.5); let m = wiped(p, t, turn, mid); if (i32(turn) % 3 == 2) { let x = (p.x - mid.x) * 0.78; if (abs(x) < 0.32) { drip(p, 0.5 + sqrt(0.1156 - x * x), t - 2.0, turn, &w); } }
  return behind(v.uv, w, veil(p), max(m.clear, w.trail * 0.85), m.rim, p);
}
