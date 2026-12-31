// Le mot se déchiffre : chaque lettre défile puis se fige ; toutes les quatre basses, tout se brouille.
fn decor(uv: vec2f) -> vec3f { return tube_(uv) + stars(uv) * 0.25; }
fn ground() -> f32 { return 9.0; }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(5.0); let again = w.mode.w >= 4.0 && u32(w.mode.w) % 4u == 0u; let t = select(w.life.x, w.low.y, again); let since = select(t, min(w.life.x, 9.0), !again); var o = vec4f(0.0);
  for (var i = 0; i < count(); i++) {
    let g = w.glyphs[i].at; let q = abs(p - g.xy); if (q.x > max(g.z, 0.5) + 0.35 || q.y > 0.9) { continue; }
    let lock_ = 0.12 + 0.10 * f32(i) * 8.0 / max(w.size.x, 8.0) + 0.28 * hash(vec2f(f32(i), 3.0)); let done = since > lock_; let n = floor(u.time * 17.0 + f32(i) * 0.37);
    var d = letter(i, p - g.xy); if (!done) { d = swapped(p, i, hash(vec2f(n, f32(i)))); } let fresh = exp(-max(since - lock_, 0.0) * 6.0) * f32(done);
    let c = select(two() * 0.75, mix(one(), vec3f(1.0), 0.25 + 0.6 * fresh), done); o = upon(vec4f(c * (ink(d) * (0.85 + 0.4 * k) + exp(-max(d, 0.0) / 0.07) * (0.18 + 0.5 * k + 0.9 * fresh)), ink(d)), o);
  }
  let h = word(p).d; let bit = step(0.93, hash(floor(p * 9.0) + floor(u.time * 6.0))) * exp(-max(h, 0.0) / 0.25); return upon(o, dusk(h, 0.4, 0.5)) + light(one() * bit * 0.22 * smoothstep(0.5, 0.2, max(abs(fract(p.x * 9.0) - 0.5), abs(fract(p.y * 9.0) - 0.5))));
}
