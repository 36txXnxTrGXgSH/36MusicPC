// Le mot défile en lignes vers le lointain, comme au début d'une aventure dans l'espace.
fn decor(uv: vec2f) -> vec3f {
  // Une nébuleuse lointaine derrière les étoiles.
  let q = (uv - vec2f(0.5, 0.22)) * vec2f(ratio(), 1.0); let n = fbm(q * 2.4 + 3.0) * fbm(q * 5.0 + vec2f(u.time * 0.01, 9.0)); return stars(uv) + mix(two(), one(), fbm(q * 1.6)) * n * exp(-dot(q, q) * 3.2) * (0.26 + 0.14 * kick(2.0));
}
fn ground() -> f32 { return 9.0; }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let q = (uv - 0.5) * vec2f(ratio(), 1.0); let top = -0.40; let y = q.y - top; if (y < 0.03) { return vec4f(0.0); }
  let z = 0.62 / y; let unit = w.size.w + 0.55; let wide = min(1.25, ratio() * 0.80) / max(w.size.z, 1.0); let e = min(wide, 0.34);
  let at = vec2f(q.x * z * 0.62 / e, z * 1.5 / e * 0.62 - (u.time * 0.10 + steps(5.0) * 0.16) / e * 1.6); let row = (fract(-at.y / unit) - 0.5) * unit;
  let h = word(vec2f(at.x, row)); let d = h.d; let grain_ = max(z * 0.62 / e / u.size.y * vec2f(1.0, z * 2.0).y, 0.004); let far_ = smoothstep(0.03, 0.30, y); let k = kick(3.0);
  let c = mix(vec3f(1.0, 0.80, 0.18), one(), 0.14) * (0.80 + 0.5 * k); let m = clamp(0.5 - d / grain_, 0.0, 1.0); let rim = clamp(1.0 - abs(d + 0.020) / max(grain_, 0.010), 0.0, 1.0); let thick = clamp(0.5 - word(vec2f(at.x, row + 0.055)).d / grain_, 0.0, 1.0) * (1.0 - m);
  let face = c * (0.78 + 0.22 * smoothstep(-0.5, 0.5, row)) + vec3f(1.0, 0.95, 0.75) * rim * 0.30;
  return paint(face, m * far_) + paint(c * 0.30, thick * far_) + light(c * exp(-max(d, 0.0) / 0.10) * 0.30 * far_ * (0.25 + k)) + vec4f(0.0, 0.0, 0.0, 0.30 * far_ * (1.0 - max(m, thick)) * smoothstep(0.85, 0.35, abs(q.x) / (0.2 + y)));
}
