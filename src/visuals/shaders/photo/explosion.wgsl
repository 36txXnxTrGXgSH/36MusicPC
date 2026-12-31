// « Explosion dessinée » : un point s'allume, l'éclair envahit l'écran, vacille, puis la fumée se dissipe
// lentement sur la nouvelle image. De petits éclats la suivent, au rythme du morceau.
fn effect(v: View) -> vec3f {
  let big = u.eye.w < 0.5; let t = since(); let n = u.eye.x; let f = min(v.force, 1.3); let h = hash2(vec2f(n, 5.0)); let p = vec2f(v.uv.x - 0.5, 0.5 - v.uv.y) * vec2f(ratio(), 1.0); let own = u.look.w < 1.0 && u.drift.w > 5.5;
  // Élan de cinq images, éclair de trois, vacillement de six, puis des secondes de fumée.
  let a0 = select(0.0, 5.0 / CEL, big); let s = t - a0; let frame_ = floor(s * CEL); let from_ = select(vec2f((h.x - 0.5) * ratio() * 0.72, (h.y - 0.45) * 0.62), vec2f(0.0, -0.04), big); let size = select(0.30, 1.0, big);
  let uv = v.uv + jolt(max(s, 0.0), 4.5) * step(0.0, s) * 0.055 * size * f / vec2f(ratio(), 1.0); var c = vec3f(0.0); let new_ = !own || s > 2.0 / CEL; if (new_) { c = shot(v, uv); } else { c = earlier(v.uv, 1.12); }
  let q = p - from_; let l = length(q); let core = mix(vec3f(1.0, 0.84, 0.36), tint(0.9), 0.10); let hot = mix(vec3f(1.0, 0.40, 0.08), tint(0.8), 0.14); let mean = textureSampleLevel(now, smp, vec2f(0.5), 16.0).rgb;
  if (s < 0.0) { let k = t / a0; c *= 1.0 - 0.60 * k; c = mix(c, vec3f(0.01), needles(q, 70.0, 1.10 - 0.70 * k, floor(t * CEL)) * k * 0.9); let r = 0.004 + 0.022 * k * k; return c + core * (smoothstep(r * 1.4, r * 0.7, l) + exp(-l * mix(60.0, 16.0, k)) * 0.7 * k); }
  // Une image noire et claire, au plus fort.
  if (frame_ == 1.0 && big) { let lum = two_tone(luma(shot(v, uv)), clamp(mean_() * 1.2, 0.05, 0.8)); return mix(vec3f(0.03, 0.02, 0.04), mix(core, vec3f(1.0), 0.35) * 0.88, clamp(max(needles(q, 110.0, 0.16, n), ink(l - 0.18, px())) + 0.35 * lum, 0.0, 1.0)); }
  // Le milieu s'ouvre le premier : l'image paraît là où l'on regarde.
  return blast(c, p, from_, size, s, n, mix(vec3f(0.30, 0.27, 0.29), mean, 0.35), core, hot, select(12, 30, big));
}
