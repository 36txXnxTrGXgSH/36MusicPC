fn effect(v: View) -> vec3f {
  let uv = v.uv; let at = v.at; let f = v.f; let m = v.m; let col = v.col; let force = v.force;
  // Spectre dressé sur la silhouette ; le sujet passe devant.
  let still = at_now(at, uv); var c = still * (0.52 - 0.10 * u.bass);
  let n = clamp(floor(u.photo.z / at.k / 0.013), 60.0, 420.0); let b = bars(f.x, turn(f), n, 0.24 * force, 0.004);
  let line = exp(-abs(f.x - 0.003) * 420.0);
  c = mix(c, mix(col, vec3f(1.0), 0.35), b.x * 0.92);
  c += col * (exp(-max(f.x, 0.0) * 11.0) * (0.22 + 0.55 * u.bass) + line * 0.8);
  return mix(c, still * (1.0 + 0.12 * u.beat), m);
}
