fn effect(v: View) -> vec3f {
  let uv = v.uv; let at = v.at; let f = v.f; let m = v.m; let col = v.col; let force = v.force;
  let still = at_now(at, uv); let n = fbm(uv * vec2f(ratio(), 1.0) * 5.0 + vec2f(0.0, u.time * 0.35));
  let reach = 5.0 + 9.0 * (1.0 - u.bass); var c = still * 0.55;
  c += col * exp(-max(f.x + (n - 0.45) * 0.10, 0.0) * reach) * (0.45 + 0.9 * u.energy) * force;
  for (var i = 0; i < 3; i++) { let z = fract(u.subject.w * 0.333 + f32(i) / 3.0 + (1.0 - u.beat) * 0.333); c += col * exp(-abs(f.x - z * 0.42) * 130.0) * (1.0 - z) * 0.8 * force; }
  return mix(c, still * 1.05 + col * exp(f.x * 40.0) * 0.25, m);
}
