// Chaque tuile suit sa bande : calme, elle est entière ; forte, elle rétrécit et tourne.
fn effect(v: View) -> vec3f {
  let r = vec2f(ratio(), 1.0); let p = v.uv * r; let two = floor(u.subject.w * 0.5);
  var n = select(6.0, 8.0, u.shape.z > 0.7); var id = floor(p * n);
  // Les aigus recoupent des tuiles en quatre, tous les deux temps.
  if (hash(id * 1.7 + two) < 0.06 + 0.30 * u.level1.z) { n *= 2.0; id = floor(p * n); }
  let mid = (id + 0.5) / n; let h = hash(id + n + u.photo.w * 3.0); let b = band(h * 0.9);
  let ring = u.beat * exp(-abs(length(mid - r * 0.5) - u.shape.w * 1.7) * 7.0);
  let small = clamp((0.02 + 0.34 * b * b * b + 0.30 * ring) * v.force, 0.0, 0.55); let size = 1.0 - small;
  let q = rot((h - 0.5) * 1.5 * small) * (p - mid) * n; let d = box(q, vec2f(0.5 * size), 0.07) / n;
  let c = shot(v, (mid + q / (n * size)) / r) * (0.92 + 0.30 * b + 0.35 * ring);
  let k = tint(h); let rim = exp(-abs(d) * n * 26.0) * smoothstep(0.06, 0.34, small);
  let under = far(v.uv) * 0.22 + k * 0.10 * b;
  return mix(under, c, covered(d)) + k * rim * (0.10 + 0.75 * b * b);
}
