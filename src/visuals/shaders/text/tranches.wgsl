// Le mot coupé en bandes que la basse écarte l'une après l'autre, comme un égaliseur couché.
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let n = 9.0; let y = (p.y / w.size.w + 0.5) * n; let row = clamp(floor(y), 0.0, n - 1.0); let f = fract(y); let late = w.low.y - 0.028 * abs(row - 4.0); let k = exp(-max(late, 0.0) * 7.5) * step(0.0, late) * (0.4 + 0.6 * w.low.z) * w.mode.z; let side = select(-1.0, 1.0, i32(row) % 2 == 0);
  let move_ = side * k * (0.10 + 0.48 * dice(row)); let h = word(vec2f(p.x - move_, p.y)); let c = mix(one(), two(), (row + 0.5) / n); let e = px() / w.size.w * n; let gap = smoothstep(0.0, e, f - 0.06 * min(k * 4.0, 1.0)) * smoothstep(0.0, e, 1.0 - 0.06 * min(k * 4.0, 1.0) - f);
  let trail = exp(-max(word(vec2f(p.x - move_ * 0.45, p.y)).d, 0.0) / 0.012) * min(k * 2.0, 1.0); let inside_ = step(abs(p.y), w.size.w * 0.5 + 0.02); let face = mix(c, vec3f(1.0), 0.20 + 0.45 * k);
  return upon(paint(face, ink(h.d) * gap * inside_), dusk(h.d, 0.28, 0.45)) + light((c * trail * 0.35 + c * exp(-max(h.d, 0.0) / 0.10) * 0.45 * k) * inside_);
}
