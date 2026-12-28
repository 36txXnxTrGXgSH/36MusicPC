// Des bandes glissent chacune selon sa fréquence ; ce qui dépasse montre l'image suivante.
fn effect(v: View) -> vec3f {
  let tall = hash(vec2f(u.photo.w, 3.0)) < 0.5; let p = select(v.uv.yx, v.uv, tall);
  let n = floor(select(11.0, select(18.0, 26.0, tall), u.shape.z > 0.7)); let id = floor(p.x * n); let s = fract(p.x * n);
  let x = (id + 0.5) / n; let b = band(abs(x * 2.0 - 1.0) * 0.9); let side = select(-1.0, 1.0, i32(id) % 2 == 0);
  let slide = (side * (0.015 + 0.17 * b * b) + 0.030 * sin(x * 8.0 + u.time * 1.2) * (0.3 + u.level1.y)) * v.force;
  let y = p.y + slide; let q = select(vec2f(y, p.x), vec2f(p.x, y), tall);
  let out_ = max(-y, y - 1.0); let k = tint(x);
  var c: vec3f;
  if (out_ > 0.0) { c = coming(select(vec2f(fract(y + 1.0), p.x), vec2f(p.x, fract(y + 1.0)), tall), 1.0) * 0.9; } else { c = shot(v, q); }
  // Bord éclairé d'un côté, ombré de l'autre : les bandes paraissent posées à des hauteurs différentes.
  let wide = select(u.size.y, u.size.x, tall) / n; let high = smoothstep(0.0, 0.5, b) * v.force;
  c *= 0.84 + 0.30 * b + 0.10 * (1.0 - s); c *= 1.0 - 0.55 * high * exp(-(1.0 - s) * wide * 0.16);
  c += k * high * exp(-s * wide * 0.45) * 0.55;
  return c + mix(k, vec3f(1.0), 0.4) * exp(-abs(out_) * u.size.y * 0.35) * 0.7;
}
