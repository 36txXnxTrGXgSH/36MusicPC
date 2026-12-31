// Le mot coupé en plaques que la basse écarte l'une après l'autre ; elles se font de l'ombre.
fn cut(p: vec2f, n: f32) -> vec3f { let y = (p.y / w.size.w + 0.5) * n; let row = clamp(floor(y), 0.0, n - 1.0); let late = w.low.y - 0.028 * abs(row - 4.0); let k = exp(-max(late, 0.0) * 7.5) * step(0.0, late) * (0.4 + 0.6 * w.low.z) * w.mode.z; return vec3f(row, k, select(-1.0, 1.0, i32(row) % 2 == 0) * k * (0.10 + 0.48 * dice(row))); }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let n = 9.0; let s = cut(p, n); let row = s.x; let k = s.y; let f = fract((p.y / w.size.w + 0.5) * n); let h = word(vec2f(p.x - s.z, p.y)); let c = mix(one(), two(), (row + 0.5) / n); let e = px() / w.size.w * n; let open = 0.05 + 0.07 * min(k * 4.0, 1.0);
  let gap = smoothstep(0.0, e, f - open) * smoothstep(0.0, e, 1.0 - open - f); let inside_ = step(abs(p.y), w.size.w * 0.5 + 0.02); let trail = exp(-max(word(vec2f(p.x - s.z * 0.45, p.y)).d, 0.0) / 0.012) * min(k * 2.0, 1.0);
  // Une plaque sur deux est en retrait : celle du dessus lui fait de l'ombre.
  let low_ = f32(i32(row) % 2 == 1); let above = cut(p - vec2f(0.0, w.size.w / n), n); let cover = ink(within(vec2f(p.x - above.z - 0.02, p.y - 0.02), 0.2).d); let shade_ = 1.0 - low_ * 0.55 * cover * exp(-f * 3.2);
  var face = vec4f(0.0);
  if (h.d < px()) {
    let g = slope(h); let t = clamp(1.0 + h.d / 0.030, 0.0, 1.0); let edge = (smoothstep(open + 0.16, open, f) - smoothstep(1.0 - open - 0.16, 1.0 - open, f)); let m = normalize(vec3f(g.x * t * 1.2, g.y * t * 0.6 - edge * 0.9, 1.0)); let v = eye(p); let l = lamp();
    let col = mix(c, vec3f(1.0), 0.08 + 0.40 * k) * (0.50 + 0.62 * max(dot(m, l), 0.0)) * (1.0 - 0.16 * low_) + studio(reflect(-v, m)) * 0.16 + vec3f(1.0) * gloss(m, v, l, 0.24) * 0.65; face = paint(col * shade_, ink(h.d) * gap * inside_);
  }
  let drop = 0.55 * smoothstep(0.09, -0.04, within(vec2f(p.x - s.z - 0.03, p.y - 0.07), 0.2).d) * inside_; return upon(face, upon(vec4f(0.0, 0.0, 0.0, drop), dusk(h.d, 0.28, 0.35))) + light((c * trail * 0.35 + c * exp(-max(h.d, 0.0) / 0.10) * 0.45 * k) * inside_ * (1.0 - face.a));
}
