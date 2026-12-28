// Un couloir tapissé de vos images ; chaque temps fort y envoie une onde de lumière.
fn effect(v: View) -> vec3f {
  let sway = vec2f(sin(u.time * 0.31), cos(u.time * 0.23)) * 0.09; let p = rot(0.16 * sin(u.time * 0.13)) * ((v.uv - 0.5) * vec2f(ratio(), 1.0) - sway);
  let wide = clamp(ratio(), 0.7, 1.7); let a = vec2f(abs(p.x) / wide, abs(p.y)); let m = max(max(a.x, a.y), 0.004);
  let z = 0.5 / m; let wall = a.x > a.y; let away = z + u.go.x * 0.32; let along = floor(away * 0.8);
  // Deux images par paroi, décalées d'un rang à l'autre.
  let s = select(p.x / wide, p.y, wall) / m; let n = select(3.0, 2.0, wall); let t = (s * 0.5 + 0.5) * n; let col = min(floor(t), n - 1.0);
  let side = select(select(0.0, 1.0, p.y > 0.0), select(2.0, 3.0, p.x > 0.0), wall); let h = hash(vec2f(along * 4.0 + side, col + 1.0));
  let q = vec2f(fract(away * 0.8), t - col); let foot = max(z * z * 1.6, z * n * 0.5) * px();
  let turned = select(vec2f(q.y, select(q.x, 1.0 - q.x, p.y > 0.0)), vec2f(select(1.0 - q.x, q.x, p.x > 0.0), q.y), wall);
  let e = abs(q - 0.5); let d = max(e.x, e.y) - 0.465; let b = band(h * 0.85); let k = tint(h);
  let pic = tile(floor(h * 16.0), (turned - 0.5) / 0.93 + 0.5, 1.6 * px() / foot);
  let ring_ = exp(-abs(z - u.shape.w * 15.0 - 0.5) * 1.1) * u.beat; let fog = exp(-max(z - 0.5, 0.0) * 0.24);
  let lights = 0.42 + 0.75 * b * v.force + 1.2 * ring_; let edge = smoothstep(foot * 1.3, -foot * 1.3, d);
  let c = mix(k * (0.05 + 0.9 * ring_ + 0.35 * b * u.level1.z), pic * min(lights, 1.4), edge);
  return c * fog + mix(k, u.accent.rgb, 0.7) * exp(-m * 11.0) * (0.25 + 0.9 * u.bass) * (0.6 + 0.4 * v.force);
}
