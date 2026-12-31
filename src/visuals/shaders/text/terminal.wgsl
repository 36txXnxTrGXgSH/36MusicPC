// Écran à phosphore : le mot se tape lettre à lettre, puis tressaute à la basse.
fn decor(uv: vec2f) -> vec3f {
  let q = uv * vec2f(ratio() * 60.0, 34.0); let row = floor(q.y + steps(9.0)); let long = 6.0 + 26.0 * hash(vec2f(row, 2.0)); let gap = step(0.18, hash(vec2f(floor(q.x), row + 9.0))); let f = fract(vec2f(q.x, q.y + steps(9.0)));
  let mark_ = step(q.x, long) * gap * step(0.15, f.x) * step(0.30, f.y) * step(f.y, 0.72); return tube_(uv) * 1.4 + one() * mark_ * 0.055;
}
fn ground() -> f32 { return 9.0; }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(6.0); let typed = min(w.life.x * 14.0, w.size.x); let line = floor(p.y * 30.0); let jump = (hash(vec2f(line, hit())) - 0.5) * step(0.82, hash(vec2f(line, hit() + 2.0))) * 0.34 * k; let q = p + vec2f(jump, 0.0); let h = word(q); let on_ = step(f32(h.i), typed - 1.0);
  let c = mix(one(), vec3f(0.35, 1.0, 0.45), 0.35); let scan = 0.70 + 0.30 * sin(p.y * 170.0); let last = w.glyphs[clamp(i32(typed) - 1, 0, 39)].at; let at = q - vec2f(last.x + last.z + 0.20, last.y + 0.0);
  let cursor = step(max(abs(at.x) - 0.20, abs(at.y) - 0.34), 0.0) * step(0.5, fract(u.time * 1.6 + 0.25)); let d = mix(5.0, h.d, on_); let body = ink(d);
  return vec4f(c * (body * scan * (0.95 + 0.7 * k) + cursor * 0.85 * scan + exp(-max(d, 0.0) / 0.05) * 0.35 + exp(-max(d, 0.0) / 0.30) * (0.10 + 0.35 * k)), max(body * 0.8, 0.45 * exp(-max(h.d, 0.0) / 0.35)));
}
