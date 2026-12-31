// Lettres massives en résine laquée qui se balancent ; la basse pousse leur épaisseur vers l'avant.
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(4.0); let a = 0.7 * sin(u.time * 0.8); let deep = 0.16 + 0.24 * k; let v = normalize(vec2f(sin(a), 0.62)); let f = p + v * deep * 0.5;
  let h = word(f); let front = h.d; var s = 0.0; var side_ = h; var got = false;
  // La tranche se trouve en remontant vers la face, à grands pas loin des lettres.
  for (var j = 0; j < 14 && s < deep; j++) { side_ = word(f - v * s); if (side_.d < px()) { got = true; break; } s += max(side_.d, 0.004); }
  let c = mix(one(), two(), smoothstep(-0.5, 0.5, p.y)); let cast_ = word(p - v * (deep * 0.5 + 0.10) - vec2f(0.02, 0.05)).d; var o = vec4f(0.0, 0.0, 0.0, max(0.62 * smoothstep(0.16, -0.06, cast_), 0.35 * exp(-max(front, 0.0) / 0.22)));
  let l = lamp(); let e = eye(p);
  if (got) {
    // Tranche : éclairée selon sa direction, plus sombre au contact du fond.
    let g = slope(side_); let n = normalize(vec3f(g, 0.12)); let lit = max(dot(n, l), 0.0); let near_ = 1.0 - s / deep;
    let col = c * (0.17 + 0.32 * lit + 0.10 * max(g.y, 0.0)) * mix(0.35, 1.0, near_) + studio(reflect(-e, n)) * 0.16 + two() * 0.10 * max(-g.x, 0.0); o = upon(paint(col * (0.8 + 0.5 * k), 1.0), o);
  }
  if (front < px()) {
    let n = bevel(h, 0.060); let lit = 0.45 + 0.65 * max(dot(n, l), 0.0); let fres = 0.04 + 0.5 * pow(1.0 - max(dot(n, e), 0.0), 4.0); let shine = studio(reflect(-e, n));
    let sweep = 0.40 * exp(-abs(p.x * 0.6 - p.y - 3.5 + 7.0 * fract(u.time * 0.12 + steps(4.0) * 0.125)) * 5.0);
    o = upon(paint(c * lit + shine * (0.09 + fres) + vec3f(1.0) * (gloss(n, e, l, 0.22) * 0.9 + sweep * 0.5) + c * 0.25 * k, ink(front)), o);
  }
  return o + light(c * exp(-max(front, 0.0) / 0.12) * 0.35 * k * (1.0 - o.a));
}
