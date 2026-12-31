// Le mot, gravé dans une glace claire, s'étire en rideaux de lumière comme une aurore au-dessus d'un lac.
fn decor(uv: vec2f) -> vec3f {
  let g = ground(); let c = stars(uv); if (uv.y > g) { return u.back.rgb * 0.05 + mix(two(), hue(0.40), 0.5) * 0.05 * exp(-(uv.y - g) * 9.0) * (0.5 + noise(vec2f(uv.x * 12.0, uv.y * 90.0 - u.time * 1.5))); }
  if (uv.y < g - 0.09) { return c; }
  // Crête lointaine, un peu de brume à son pied.
  let hill = g - 0.030 - 0.055 * fbm(vec2f(uv.x * ratio() * 2.3, 4.0)); let m = smoothstep(hill, hill + 0.003, uv.y); return mix(c, vec3f(0.008, 0.012, 0.022) + two() * 0.030 * smoothstep(hill, g, uv.y), m);
}
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  // Sur plusieurs lignes, les lettres sont plus petites : six rideaux y sont aussi serrés que neuf.
  let n = select(9, 6, w.life.w > 1.5); let k = kick(1.7); let h = word(p); let tall = 0.25 + 2.1 * k; var curtain = vec3f(0.0); let shake = hash(uv * u.size + u.time);
  if (abs(p.y) < w.size.w * 0.5 + tall + 0.1 && abs(p.x) < w.size.z * 0.5 + 0.4) {
    for (var j = 0; j < n; j++) {
      let s = (f32(j) + shake) / f32(n) * tall; if (abs(p.y + s) > w.size.w * 0.5 + 0.1) { continue; } let sway = vec2f(0.10 * s * sin(p.x * 2.6 + u.time * 1.3 + s * 2.0), 0.0); let fade = exp(-s / tall * 2.6);
      let up = soft_(within(p + sway + vec2f(0.0, s), 0.03).d, 0.05); let c = mix(two(), one(), fract(p.x * 0.17 + 0.5 + s * 0.15));
      curtain += mix(c, hue(0.38 + 0.12 * sin(p.x * 0.9 + u.time * 0.4) + 0.30 * s / tall), 0.55) * up * fade;
    }
  }
  let folds = 0.55 + 0.45 * sin(p.x * 23.0 + 3.0 * noise(vec2f(p.x * 3.0, u.time * 0.7))); let c = mix(one(), vec3f(1.0), 0.30); var ice = vec4f(0.0);
  if (h.d < px()) {
    let n = bevel(h, 0.06); let v = eye(p); let r = reflect(-v, n); let aurora_ = mix(hue(0.40), one(), 0.4) * smoothstep(0.2, -0.8, r.y) * (0.35 + 0.8 * k) * (0.6 + 0.8 * noise(vec2f(p.x * 2.0 + r.x * 2.0, u.time * 0.4)));
    ice = vec4f(aurora_ + c * (0.10 + 0.20 * smoothstep(-0.03, 0.0, h.d)) + vec3f(1.0) * gloss(n, v, lamp(), 0.25) * 0.35, 0.62) * ink(h.d);
  }
  return upon(tube(h.d, 0.011, c, 0.85 - 0.30 * k), upon(ice, dusk(h.d, 0.6, 0.42))) + light(halo(h.d, c, 0.7) + curtain / f32(n) * folds * (0.9 + 2.6 * k));
}
