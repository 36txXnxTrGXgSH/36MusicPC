// Signal cassé : couleurs séparées, blocs qui sautent et neige à chaque basse.
fn decor(uv: vec2f) -> vec3f {
  // Barres de mire très sombres, et une bande de parasites qui descend.
  let band_ = floor(uv.x * 7.0); let mire = vec3f(f32(i32(band_) % 2 == 0), f32(band_ < 4.0), f32(i32(band_ / 2.0) % 2 == 0)); let y = fract(uv.y - u.time * 0.13); let roll = smoothstep(0.10, 0.0, abs(y - 0.5)); let snow = hash(floor(uv * vec2f(ratio(), 1.0) * 220.0) + floor(u.time * 24.0));
  return tube_(uv) * 1.2 + mix(one(), mire, 0.5) * 0.020 * (0.6 + kick(4.0)) + vec3f(1.0) * snow * (roll * 0.055 + 0.010 + 0.05 * kick(6.0));
}
fn ground() -> f32 { return 9.0; }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(5.0); let t = floor(u.time * 20.0); let b = floor(vec2f(p.x * 1.6, p.y * 9.0)); let on_ = step(1.0 - 0.45 * k, hash(b + vec2f(t, hit()))); let jump = vec2f((hash(b + t + 4.0) - 0.5) * 0.7, 0.0) * on_ * k; let line = (noise(vec2f(p.y * 24.0, t)) - 0.5) * 0.10 * k;
  // Accroc permanent mais discret : une ligne fine décroche de temps en temps, même entre deux basses.
  let slip = step(0.86, hash(vec2f(floor(p.y * 26.0), floor(u.time * 7.0)))) * 0.05 * (0.4 + k); let q = p + jump + vec2f(line + slip, 0.0); let s = vec2f(0.016 + 0.085 * k, 0.02 * k);
  let r = ink(word(q - s).d); let g = word(q); let m = ink(g.d); let l = ink(word(q + s).d); let a = one(); let c = two();
  // Trois tirages décalés : ils ne font du blanc que là où ils se couvrent.
  let sum = a * r + c * l + max(vec3f(1.0) - a - c, vec3f(0.35)) * m; let bar = on_ * step(0.75, hash(b + t)) * step(abs(p.y), w.size.w * 0.55) * step(abs(p.x), w.size.z * 0.55); let scan = 0.86 + 0.14 * cos(p.y / max(0.040, 3.0 * px()) * TAU); let grit = 0.90 + 0.18 * hash(floor(p * 90.0) + t);
  let cover = max(m, max(r, l)); let drop = 0.5 * smoothstep(0.05, -0.03, within(q - vec2f(0.03, 0.06), 0.2).d); return upon(vec4f(min(sum, vec3f(1.0)) * scan * grit, cover), upon(vec4f(0.0, 0.0, 0.0, drop), dusk(g.d, 0.3, 0.5))) + light(mix(a, c, hash(b)) * bar * 0.45 + a * exp(-max(g.d, 0.0) / 0.12) * 0.30 * k);
}
