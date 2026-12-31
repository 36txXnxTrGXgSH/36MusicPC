// Écran à phosphore : le mot se tape lettre à lettre, puis tressaute à la basse.
fn decor(uv0: vec2f) -> vec3f {
  // Verre bombé : les lignes se courbent, un reflet de fenêtre reste posé dessus.
  let c0 = uv0 - 0.5; let uv = uv0 + c0 * dot(c0, c0) * 0.10; let q = uv * vec2f(ratio() * 60.0, 34.0); let row = floor(q.y + steps(9.0)); let long = 6.0 + 26.0 * hash(vec2f(row, 2.0)); let gap = step(0.18, hash(vec2f(floor(q.x), row + 9.0))); let f = fract(vec2f(q.x, q.y + steps(9.0)));
  let mark_ = step(q.x, long) * gap * step(0.15, f.x) * step(0.30, f.y) * step(f.y, 0.72); let g = rot(-0.16) * (c0 * vec2f(ratio(), 1.0) - vec2f(-0.46, -0.24)); let pane = smoothstep(0.012, 0.0, max(abs(g.x) - 0.17, abs(g.y) - 0.10)) * smoothstep(0.0, 0.006, abs(g.x)) * smoothstep(0.0, 0.006, abs(g.y));
  return tube_(uv) * 1.4 + one() * mark_ * 0.055 + vec3f(0.55, 0.70, 0.80) * pane * 0.022;
}
fn ground() -> f32 { return 9.0; }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(6.0); let typed = min(w.life.x * 14.0, w.size.x); let line = floor(p.y * 30.0); let jump = (hash(vec2f(line, hit())) - 0.5) * step(0.82, hash(vec2f(line, hit() + 2.0))) * 0.34 * k; let q = p + vec2f(jump, 0.0); let h = word(q); let on_ = step(f32(h.i), typed - 1.0);
  let c = mix(one(), vec3f(0.35, 1.0, 0.45), 0.35); let pitch = max(0.034, 3.2 * px()); let scan = 0.62 + 0.38 * cos(p.y / pitch * TAU); let last = w.glyphs[clamp(i32(typed) - 1, 0, 39)].at; let at = q - vec2f(last.x + last.z + 0.13, last.y);
  // La lettre qui vient d'être tapée brille encore ; le phosphore bave vers la droite.
  let fresh = exp(-max(typed - 1.0 - f32(h.i), 0.0) * 0.9) * step(typed, w.size.x - 0.01); let cursor = step(max(abs(at.x) - 0.17, abs(at.y) - 0.34), 0.0) * step(0.5, fract(u.time * 1.6 + 0.25)); let d = mix(5.0, h.d, on_); let body = ink(d);
  let core = smoothstep(0.0, -0.05, d); let smear = exp(-max(mix(5.0, within(q - vec2f(0.045, 0.0), 0.2).d, on_), 0.0) / 0.020) * (1.0 - body); let hotter = mix(c, vec3f(1.0), 0.45 * core + 0.4 * fresh);
  return vec4f(hotter * body * scan * (1.0 + 0.7 * k + 0.6 * fresh) + c * (cursor * 0.95 * scan + smear * 0.16 + exp(-max(d, 0.0) / 0.05) * 0.30 + exp(-max(d, 0.0) / 0.30) * (0.10 + 0.35 * k)), max(body * 0.8, 0.45 * exp(-max(h.d, 0.0) / 0.35)));
}
