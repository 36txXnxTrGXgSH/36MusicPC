// Signal cassé : couleurs séparées et blocs qui sautent à chaque basse.
fn decor(uv: vec2f) -> vec3f { return tube_(uv) * 1.2; }
fn ground() -> f32 { return 9.0; }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(5.0); let t = floor(u.time * 20.0); let b = floor(vec2f(p.x * 1.6, p.y * 9.0)); let on_ = step(1.0 - 0.45 * k, hash(b + vec2f(t, hit()))); let jump = vec2f((hash(b + t + 4.0) - 0.5) * 0.7, 0.0) * on_ * k; let line = (noise(vec2f(p.y * 24.0, t)) - 0.5) * 0.10 * k; let q = p + jump + vec2f(line, 0.0); let s = vec2f(0.014 + 0.085 * k, 0.02 * k);
  let r = ink(word(q - s).d); let g = word(q); let m = ink(g.d); let l = ink(word(q + s).d); let a = one(); let c = two();
  // Trois tirages décalés : ils ne font du blanc que là où ils se couvrent.
  let sum = a * r + c * l + max(vec3f(1.0) - a - c, vec3f(0.35)) * m; let bar = on_ * step(0.75, hash(b + t)) * step(abs(p.y), w.size.w * 0.55) * step(abs(p.x), w.size.z * 0.55); let scan = 0.88 + 0.12 * sin(p.y * 120.0);
  return upon(vec4f(min(sum, vec3f(1.0)) * scan, max(m, max(r, l))), dusk(g.d, 0.3, 0.5)) + light(mix(a, c, hash(b)) * bar * 0.45 + a * exp(-max(g.d, 0.0) / 0.12) * 0.30 * k);
}
