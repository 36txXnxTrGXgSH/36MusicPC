// Lettres en feu : les flammes montent avec les basses.
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(2.6); let rise = 0.30 + 0.75 * k + 0.35 * level(); let t = u.time * 1.9; let h = word(p); var heat = 0.0;
  // Chaque point regarde les lettres sous lui : la flamme monte, s'effile et ondule.
  if (abs(p.x) < w.size.z * 0.5 + 0.7 && p.y < w.size.w * 0.5 + 0.3 && p.y > -w.size.w * 0.5 - 1.5) {
    let n = fbm(vec2f(p.x * 3.2, p.y * 2.0 + t * 1.6)); let m = fbm(vec2f(p.x * 7.5 + 9.0, p.y * 4.2 + t * 2.6));
    for (var j = 1; j < 8; j++) { let s = f32(j) / 7.0; let q = p + vec2f((n - 0.5) * 0.75 * s + (m - 0.5) * 0.20, s * rise); heat = max(heat, (1.0 - s * 0.85) * smoothstep(0.17 + 0.10 * s, -0.09, within(q, 0.17 + 0.04 * s).d + 0.06 * s)); }
    heat *= 0.45 + 1.1 * m;
  }
  heat = max(heat, exp(-max(h.d, 0.0) / 0.06) * 0.75); let hot = clamp(heat * (1.0 + 0.5 * k), 0.0, 1.4); let tone = mix(vec3f(1.0, 0.30, 0.03), one(), 0.10);
  let flame = tone * smoothstep(0.10, 0.55, hot) + vec3f(1.0, 0.75, 0.25) * smoothstep(0.45, 0.95, hot) * 0.8 + vec3f(0.5) * smoothstep(0.95, 1.35, hot); var crust = 0.0; if (h.d < px()) { crust = smoothstep(0.42, 0.56, fbm(p * 7.0 + vec2f(0.0, t * 0.15))); }
  let coal = mix(vec3f(1.0, 0.78, 0.35) * (0.8 + 0.6 * k), vec3f(0.14, 0.03, 0.02), crust * smoothstep(0.0, -0.06, h.d) * (1.0 - 0.6 * k));
  // Escarbilles.
  let q = vec2f(p.x * 5.0, p.y * 3.0 + t * 1.5); let id = floor(q); let spark = smoothstep(0.10, 0.0, length(fract(q) - 0.5 - 0.35 * vec2f(sin(t + id.x), 0.0))) * step(0.90, hash(id)) * exp(-max(h.d, 0.0) / 0.7);
  return upon(vec4f(coal, 1.0) * ink(h.d), vec4f(flame, smoothstep(0.2, 0.8, hot) * 0.75)) + light(tone * (exp(-max(h.d, 0.0) / 0.5) * 0.16 * (0.4 + k) + spark * 0.9));
}
