// Lettres en feu : les flammes montent avec les basses, la braise se fissure et les escarbilles s'envolent.
fn decor(uv: vec2f) -> vec3f {
  // Le feu éclaire le bas du mur et la fumée au-dessus.
  let g = ground(); let q = (uv - w.place.xy) * vec2f(ratio(), 1.0); let near_ = exp(-dot(q, q) * 5.0); let warm = vec3f(1.0, 0.34, 0.06);
  if (uv.y > g || near_ < 0.03) { return room(uv) + warm * near_ * 0.06 * (0.5 + level() + kick(2.6)); } let smoke = fbm(vec2f(q.x * 2.2, q.y * 2.0 + u.time * 0.25)); return room(uv) + warm * near_ * (0.045 + 0.06 * kick(2.6) + 0.03 * level()) * smoothstep(0.25, 0.75, smoke);
}
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(2.6); let rise = 0.30 + 0.75 * k + 0.35 * level(); let t = u.time * 1.9; let h = word(p); var heat = 0.0;
  // Chaque point regarde les lettres sous lui : la flamme monte, s'effile et ondule. La braise la cache.
  if (h.d > -px() && abs(p.x) < w.size.z * 0.5 + 0.7 && p.y < w.size.w * 0.5 + 0.3 && p.y > -w.size.w * 0.5 - 1.5) {
    let n = fbm(vec2f(p.x * 3.2, p.y * 2.0 + t * 1.6)); let m = fbm(vec2f(p.x * 7.5 + 9.0, p.y * 4.2 + t * 2.6));
    for (var j = 1; j < 8; j++) { let s = (f32(j) + 0.9 * (m - 0.5)) / 7.0; if (heat >= 1.0 - s * 0.85) { break; } let q = p + vec2f((n - 0.5) * 0.75 * s + (m - 0.5) * 0.20, s * rise); heat = max(heat, (1.0 - s * 0.85) * smoothstep(0.17 + 0.10 * s, -0.09, within(q, 0.17 + 0.04 * s).d + 0.06 * s)); }
    heat *= 0.45 + 1.1 * m;
  }
  heat = max(heat, exp(-max(h.d, 0.0) / 0.06) * 0.75); let hot = clamp(heat * (1.0 + 0.5 * k), 0.0, 1.4); let tone = mix(vec3f(1.0, 0.30, 0.03), one(), 0.10);
  let flame = tone * smoothstep(0.10, 0.55, hot) + vec3f(1.0, 0.75, 0.25) * smoothstep(0.45, 0.95, hot) * 0.8 + vec3f(0.5) * smoothstep(0.95, 1.35, hot); var coal = vec4f(0.0);
  if (h.d < px()) {
    // Braise : une croûte bombée, fendue de lave, qui rougit quand la basse souffle dessus.
    let a = fbm(p * 5.0 + vec2f(0.0, t * 0.05)); let vein = abs(fbm(p * 6.5 + a * 1.4 + 11.0) - 0.48); let crack = exp(-vein / (0.022 + 0.030 * k)); let n = normalize(bevel(h, 0.07) + vec3f(a - 0.5, noise(p * 14.0) - 0.5, 0.0) * 0.9);
    let crust = vec3f(0.060, 0.020, 0.014) + vec3f(1.0, 0.42, 0.10) * max(-n.y, 0.0) * 0.30 * (0.5 + k) + vec3f(1.0, 0.7, 0.4) * gloss(n, eye(p), vec3f(0.0, -0.8, 0.6), 0.4) * 0.12; let lava = mix(vec3f(1.0, 0.26, 0.03), vec3f(1.0, 0.86, 0.45), crack) * (0.9 + 0.8 * k);
    coal = vec4f(mix(crust, lava, clamp(crack + 0.55 * k * smoothstep(0.35, 0.6, a) + exp(h.d / 0.016) * 0.75, 0.0, 1.0)), 1.0) * ink(h.d);
  }
  // Couleurs inversées : la lettre reste pleine, la flamme n'est plus qu'un voile.
  if (inverted()) { return upon(paint(vec3f(1.0), ink(h.d)), vec4f(vec3f(0.0), 0.75 * smoothstep(0.20, 0.8, hot))); }
  // Escarbilles, sur deux plans.
  var spark = 0.0; for (var l = 0; l < 2; l++) { let z = 1.0 + 0.8 * f32(l); let q = vec2f(p.x * 5.0 * z, p.y * 3.0 * z + t * (1.5 + f32(l))); let id = floor(q); spark += smoothstep(0.10, 0.0, length((fract(q) - 0.5 - 0.35 * vec2f(sin(t + id.x), 0.0)) * vec2f(1.0, 0.7))) * step(0.90, hash(id + 17.0 * f32(l))) / z; }
  return upon(coal, vec4f(flame, smoothstep(0.2, 0.8, hot) * 0.75)) + light(tone * (exp(-max(h.d, 0.0) / 0.5) * 0.16 * (0.4 + k)) + vec3f(1.0, 0.62, 0.22) * spark * exp(-max(h.d, 0.0) / 0.7) * 1.1 * (1.0 - coal.a));
}
