// Le mot se déchiffre : chaque lettre défile puis se fige ; toutes les quatre basses, tout se brouille.
fn decor(uv: vec2f) -> vec3f {
  // Colonnes de signes qui tombent au loin, tirées des lettres en réserve.
  let q = uv * vec2f(ratio(), 1.0) * 17.0; let col = floor(q.x); let speed = 1.2 + 2.6 * hash(vec2f(col, 1.0)); let y = q.y - u.time * speed * 0.5; let row = floor(y); let n = max(i32(w.size.y), 1); let j = count() + i32(hash(vec2f(col, row + floor(u.time * 1.5 + hash(vec2f(col, 4.0))))) * f32(n)) % n;
  let head = fract(q.y / 17.0 * 0.5 - u.time * speed * 0.0147 + hash(vec2f(col, 2.0))); let trail = pow(head, 4.0) * step(0.35, hash(vec2f(col, 3.0))); let e = 1.5 * 17.0 / u.size.y; var d = 9.0; if (trail > 0.01 && w.size.y > 0.5) { d = letter(j, (fract(vec2f(q.x, y)) - 0.5) * 1.25); }
  return tube_(uv) + one() * smoothstep(e, -e, d) * trail * (0.10 + 0.10 * kick(3.0)) * (1.0 - 0.6 * pool(uv));
}
fn ground() -> f32 { return 9.0; }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(5.0); let again = w.mode.w >= 4.0 && u32(w.mode.w) % 4u == 0u; let t = select(w.life.x, w.low.y, again); let since = select(t, min(w.life.x, 9.0), !again); var o = vec4f(0.0); var box_ = 0.0;
  for (var i = 0; i < count(); i++) {
    let g = w.glyphs[i].at; let q = abs(p - g.xy); if (q.x > max(g.z, 0.5) + 0.35 || q.y > 0.9) { continue; }
    let lock_ = 0.12 + 0.10 * f32(i) * 8.0 / max(w.size.x, 8.0) + 0.28 * hash(vec2f(f32(i), 3.0)); let done = since > lock_; let n = floor(u.time * 17.0 + f32(i) * 0.37);
    var d = letter(i, p - g.xy); if (!done) { d = swapped(p, i, hash(vec2f(n, f32(i)))); } let fresh = exp(-max(since - lock_, 0.0) * 6.0) * f32(done);
    let c = select(two() * 0.75, mix(one(), vec3f(1.0), 0.25 + 0.6 * fresh), done); let rows_ = select(0.55 + 0.45 * step(0.5, fract(p.y * 15.0)), 1.0, done); let core = 0.80 + 0.30 * smoothstep(0.0, -0.06, d);
    o = upon(vec4f(c * (ink(d) * core * rows_ * (0.90 + 0.4 * k) + exp(-max(d, 0.0) / 0.07) * (0.16 + 0.5 * k + 0.9 * fresh)), ink(d)), o);
    // Repères de visée aux coins de la case, tant que la lettre cherche ou vient de se figer.
    let e = q - vec2f(max(g.z - 0.06, 0.24), 0.46); let bracket = step(max(e.x, e.y), 0.012) * step(-0.006, max(e.x, e.y)) * step(-0.13, min(e.x, e.y)); box_ = max(box_, bracket * select(0.7, fresh, done));
  }
  let h = word(p).d; let bit = step(0.93, hash(floor(p * 9.0) + floor(u.time * 6.0))) * exp(-max(h, 0.0) / 0.25); return upon(o, dusk(h, 0.4, 0.5)) + light(one() * (bit * 0.22 * step(max(abs(fract(p.x * 9.0) - 0.5) - 0.16, abs(fract(p.y * 9.0) - 0.5) - 0.03), 0.0) + box_ * 0.75));
}
