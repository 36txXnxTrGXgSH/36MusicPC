// Le mot remplit l'image en rangées qui filent en sens contraire ; une seule est pleine. Encre
// d'imprimerie sur papier : grain, manques et léger décalage des couleurs.
fn decor(uv: vec2f) -> vec3f { return paper(uv) * 0.30; }
fn ground() -> f32 { return 9.0; }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(3.5); let q = rot(-0.10) * ((uv - 0.5) * vec2f(ratio(), 1.0)); let n = 5.0; let tall = 1.18 / n;
  // La rangée du milieu s'ouvre à la basse et serre les autres.
  let y0 = q.y / tall; let y = y0 / (1.0 + 0.28 * k * exp(-y0 * y0 * 0.6)); let row = floor(y + 0.5); let f = y + 0.5 - row - 0.5; let e = tall / (w.size.w + 0.16); let side = select(-1.0, 1.0, i32(abs(row)) % 2 == 0);
  let unit = w.size.z + 0.45; let x = q.x / e + side * (steps(5.0) * 0.9 + u.time * 0.35) + row * 1.7; let at = vec2f((fract(x / unit) - 0.5) * unit, f * (w.size.w + 0.16)); let d = word(at).d; let grain_ = 1.0 / (u.size.y * e);
  let main_ = f32(row == 0.0); let ink_ = 0.84 + 0.16 * smoothstep(0.30, 0.45, fbm(q * 34.0)); let full_ = clamp(0.5 - d / grain_, 0.0, 1.0); let line = clamp(0.5 - (abs(d) - 0.014) / grain_, 0.0, 1.0); let c = mix(two(), one(), main_);
  // Bandeau plein sous la rangée du milieu, ombre dure et second passage décalé.
  let band_ = main_ * smoothstep(0.5, 0.5 - 0.02, abs(f)); let drop = clamp(0.5 - within(at - vec2f(0.045, 0.055), 0.2).d / grain_, 0.0, 1.0) * main_; let near_ = exp(-abs(row) * 0.35);
  var o = vec4f(0.0, 0.0, 0.0, 0.30 * (1.0 - main_ * full_)); o = upon(paint(two() * 0.16 * ink_, 0.80 * band_), o); o = upon(paint(two() * (0.75 + 0.4 * k), drop), o); o = upon(paint(c * (0.80 + 0.40 * k) * ink_ * mix(near_, 1.0, main_), mix(line * 0.85, full_, main_)), o);
  return o + light(c * main_ * exp(-max(d, 0.0) / 0.12) * 0.30 * k);
}
