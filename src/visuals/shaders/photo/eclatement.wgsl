// L'image éclate en tuiles à chaque temps fort et laisse voir la suivante derrière.
fn effect(v: View) -> vec3f {
  let r = vec2f(ratio(), 1.0); let p = v.uv * r; let n = select(5.0, 7.0, u.shape.z > 0.7);
  let mid = r * (0.5 + 0.16 * (vec2f(hash(vec2f(u.subject.w, 1.0)), hash(vec2f(u.subject.w, 2.0))) - 0.5));
  let open = min((0.10 * u.level1.x + 0.80 * u.beat) * v.force, 1.1);
  let id0 = floor(p * n); var best = 9.0; var at = p; var luck_ = 0.0; var turn_ = 0.0;
  for (var i = 0; i < 9; i++) {
    let id = id0 + vec2f(f32(i % 3) - 1.0, f32(i / 3) - 1.0); let c = (id + 0.5) / n;
    let h = hash(id + u.photo.w * 5.0); let away = c - mid; let l = length(away);
    let push = away / (l + 0.06) * (0.18 + 0.62 * h) * open * max(1.25 - l * 0.7, 0.2) / n; let a = (h - 0.5) * open * 1.2;
    let q = rot(-a) * (p - c - push) * n; let d = box(q, vec2f(0.5 - 0.03 * open), 0.04 * open);
    if (d < best) { best = d; at = c + q / n; luck_ = h; turn_ = a; }
  }
  let b = band(luck_ * 0.8); let light = 1.0 + 0.30 * turn_ + 0.18 * b * open;
  let gap = max(best, 0.0); let k = tint(luck_);
  let under = coming(v.uv, 1.10) * (0.75 - 0.5 * exp(-gap * 6.0)) + k * exp(-gap * 9.0) * 0.45 * open;
  let c = shot(v, at / r) * light + k * exp(best * 24.0) * 0.45 * open;
  return mix(c, under, (1.0 - covered(best / n)) * smoothstep(0.0, 0.05, open));
}
