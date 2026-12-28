// L'image n'existe que dans les barres du spectre : la musique la dévoile.
fn effect(v: View) -> vec3f {
  let n = clamp(floor(u.size.x / 30.0), 20.0, 90.0); let id = floor(v.uv.x * n); let x = (id + 0.5) / n; let f = abs(x * 2.0 - 1.0) * 0.92;
  let b = band(f); let tall = min(0.022 + 0.52 * pow(b, 1.25) * min(v.force, 1.4), 0.5); let y = abs(v.uv.y - 0.5);
  let side = (0.5 - abs(fract(v.uv.x * n) - 0.5)) * u.size.x / n; let gap = mix(2.6, 1.0, u.energy);
  let inside_ = smoothstep(gap - 0.7, gap + 0.7, side); let d = y - tall; let k = tint(1.0 - f);
  // Chaque barre porte son morceau d'image, un peu soulevé par l'attaque.
  let c = shot(v, v.uv + vec2f(0.0, 0.020 * u.beat * b * sign(v.uv.y - 0.5))) * (0.92 + 0.35 * b);
  var o = far(v.uv) * 0.11 + shot(v, v.uv) * 0.05 + k * exp(-max(d, 0.0) * 16.0) * (0.05 + 0.30 * b * b);
  o = mix(o, c + k * exp(d * u.size.y * 0.10) * 0.55, covered(d) * inside_);
  let top = 0.030 + 0.52 * pow(peak(f), 1.25) * min(v.force, 1.4); let line = covered(abs(y - min(top, 0.495)) - 1.3 * px()) * inside_;
  return mix(o, mix(k, vec3f(1.0), 0.45), line * 0.85);
}
