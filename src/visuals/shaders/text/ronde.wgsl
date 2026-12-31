// Le mot tourne autour d'un axe, comme un manège ; chaque basse le pousse d'un cran. Il se répète pour
// qu'il y ait toujours des lettres devant.
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let n = count(); if (n == 0) { return vec4f(0.0); } let turns = max((11 + n) / (n + 1), 1); let all_ = turns * (n + 1); let gap = TAU / f32(all_); let r = 0.86 / gap; let half_ = w.size.z * 0.5 + 0.25; let e = half_ / r * 0.70; let k = kick(4.0);
  let go = (steps(3.2) + u.time * 0.10) * 0.5 * gap; var best = -9.0; var o = vec4f(0.0); var halo = 0.0;
  for (var j = 0; j < all_; j++) {
    let i = j % (n + 1); if (i == n) { continue; } let a = (f32(j) - f32(n - 1) * 0.5) * gap - go; let z = cos(a); let s = e * (1.0 + 0.24 * z) * 1.02; let thin = max(abs(z), 0.06);
    let at = vec2f(sin(a) * r * s, z * 0.20 * e * min(r, 2.4) - 0.05 * k * (1.0 + z)); let g = w.glyphs[i].at; let q = (p - at) / s / vec2f(thin * sign(z + 0.0001), 1.0); if (abs(q.x) * thin > g.z + 0.30 || abs(q.y) > g.w + 0.30) { continue; }
    let d = letter(i, vec2f(q.x, q.y)) * s * mix(thin, 1.0, 0.35); let c = mix(two(), one(), smoothstep(-0.6, 0.8, z)) * (0.16 + 0.95 * smoothstep(-1.0, 0.9, z)); halo += exp(-max(d, 0.0) / (0.06 * s)) * smoothstep(-0.8, 1.0, z) * smoothstep(0.30, 0.10, max(d, 0.0) / s) * (0.12 + 0.7 * k);
    let m = ink(d); let body = paint(c * (0.72 + 0.55 * smoothstep(-0.06, 0.0, d)), m); if (z > best) { o = upon(body, o); if (m > 0.5) { best = z; } } else { o = upon(o, body); }
  }
  return upon(o, vec4f(0.0, 0.0, 0.0, 0.30 * exp(-max(length(p / vec2f(half_, 0.9)) - 0.9, 0.0) * 5.0))) + light(one() * halo * 0.55);
}
