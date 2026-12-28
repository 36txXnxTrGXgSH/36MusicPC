// L'image vue à travers la buée : `clear` la part essuyée, `rim` l'eau repoussée sur les bords.
fn swell() -> f32 { let e = relay(); return 4.0 * e * (1.0 - e); }
fn behind(uv: vec2f, w: Wet, fog: f32, clear: f32, rim: f32, p: vec2f) -> vec3f {
  let blur = clamp(fog, 0.0, 1.0) * (1.0 - clear) * (1.0 - w.cover); let big = log2(f32(textureDimensions(now).y) / 1080.0 + 0.001); let level = max(blur * 4.6 + big, 0.0) * step(0.02, blur);
  let q = uv + (w.off * w.cover + (hash2(p * 700.0) - 0.5) * 0.010 * blur) / vec2f(ratio(), 1.0); let e = relay(); var c = whole(now, u.photo.x, q, level); if (e < 1.0) { c = mix(whole(before, u.photo.y, q, level), c, e); }
  let glow_ = tint(uv.x) * (0.05 + 0.22 * band(abs(uv.x * 2.0 - 1.0) * 0.8) * u.look.y) * smoothstep(0.1, 1.1, uv.y); let steam = vec3f(0.53, 0.57, 0.61) * (0.72 + 0.38 * mean_()) + glow_; c = mix(c, steam + c * 0.55, blur * 0.62);
  c *= 1.0 + (dew(p) - 0.12) * 0.17 * blur; c += vec3f(0.85, 0.92, 1.0) * rim * 0.16 * (0.7 + 0.6 * u.beat); return c + w.shine * vec3f(0.9, 0.95, 1.0) * 0.42 * (0.6 + 0.7 * u.level1.z);
}
