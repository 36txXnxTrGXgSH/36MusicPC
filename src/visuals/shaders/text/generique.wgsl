// Le mot défile en lignes vers le lointain, comme au début d'une aventure dans l'espace.
fn decor(uv: vec2f) -> vec3f { return stars(uv); }
fn ground() -> f32 { return 9.0; }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let q = (uv - 0.5) * vec2f(ratio(), 1.0); let top = -0.40; let y = q.y - top; if (y < 0.03) { return vec4f(0.0); }
  let z = 0.62 / y; let unit = w.size.w + 0.55; let wide = min(1.25, ratio() * 0.80) / max(w.size.z, 1.0); let e = min(wide, 0.34);
  let at = vec2f(q.x * z * 0.62 / e, z * 1.5 / e * 0.62 - (u.time * 0.10 + steps(5.0) * 0.16) / e * 1.6); let row = (fract(-at.y / unit) - 0.5) * unit;
  let d = word(vec2f(at.x, row)).d; let grain_ = z * 0.62 / e / u.size.y * vec2f(1.0, z * 2.0).y;
  let far_ = smoothstep(0.03, 0.30, y); let k = kick(3.0); let c = mix(vec3f(1.0, 0.82, 0.20), one(), 0.14) * (0.80 + 0.5 * k); let m = clamp(0.5 - d / max(grain_, 0.004), 0.0, 1.0);
  return paint(c, m * far_) + light(c * exp(-max(d, 0.0) / 0.10) * 0.30 * far_ * (0.25 + k)) + vec4f(0.0, 0.0, 0.0, 0.30 * far_ * (1.0 - m) * smoothstep(0.85, 0.35, abs(q.x) / (0.2 + y)));
}
