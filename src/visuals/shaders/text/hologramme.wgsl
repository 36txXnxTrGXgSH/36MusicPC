// Projection tremblante au-dessus d'un faisceau ; la basse la déchire en tranches.
fn decor(uv: vec2f) -> vec3f { return stars(uv) * 0.5 + room(uv) * 0.5; }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(6.5); let slice = floor(p.y * 16.0); let tear = (hash(vec2f(slice, hit())) - 0.5) * step(0.55, hash(vec2f(slice, hit() + 5.0))) * 0.38 * k; let yaw = cos(0.5 * sin(u.time * 0.7));
  let q = vec2f((p.x + tear) / yaw, p.y + 0.02 * sin(u.time * 2.0)); let h = word(q); let c = mix(one(), vec3f(0.35, 0.95, 1.0), 0.45); let far_ = word(q + vec2f(0.05, 0.0)).d;
  let scan = 0.55 + 0.45 * sin(p.y * 95.0 - u.time * 9.0); let sweep = exp(-abs(fract(p.y * 0.35 - u.time * 0.22) - 0.5) * 26.0); let blink = 0.82 + 0.18 * hash(vec2f(floor(u.time * 24.0), 1.0));
  let body = c * ink(h.d) * (0.22 + 0.30 * scan + 0.5 * sweep) + c * exp(-abs(h.d) / 0.014) * (0.8 + 0.6 * k) + two() * exp(-abs(far_) / 0.012) * 0.45 + c * exp(-max(h.d, 0.0) / 0.16) * (0.12 + 0.45 * k);
  let foot = w.size.w * 0.5 + 1.0; let y = clamp((foot - p.y) / (foot + w.size.w * 0.5), 0.0, 1.0); let cone = smoothstep(0.0, 0.25, 1.0 - abs(p.x) / (0.10 + y * w.size.z * 0.62)) * step(p.y, foot);
  return vec4f((body + c * cone * (0.05 + 0.10 * k) * (0.6 + 0.4 * scan)) * blink, 0.30 * ink(h.d) + 0.25 * exp(-max(h.d, 0.0) / 0.4));
}
