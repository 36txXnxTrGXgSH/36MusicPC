// Projection tremblante au-dessus d'un faisceau ; la basse la déchire en tranches.
fn decor(uv: vec2f) -> vec3f { return stars(uv) * 0.5 + room(uv) * 0.5; }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(6.5); let slice = floor(p.y * 16.0); let tear = (hash(vec2f(slice, hit())) - 0.5) * step(0.55, hash(vec2f(slice, hit() + 5.0))) * 0.38 * k; let sway = sin(u.time * 0.7); let yaw = cos(0.5 * sway);
  let q = vec2f((p.x + tear) / yaw, p.y + 0.02 * sin(u.time * 2.0)); let h = word(q); let c = mix(one(), vec3f(0.35, 0.95, 1.0), 0.45);
  // Épaisseur : trois tranches de lumière derrière la première, du côté où il tourne.
  var far_ = 0.0; for (var j = 1; j < 4; j++) { far_ += exp(-abs(within(q + vec2f(0.032 * f32(j) * sway, -0.012 * f32(j)), 0.12).d) / 0.011) * (1.0 - 0.24 * f32(j)); }
  let scan = 0.55 + 0.45 * sin(p.y * 95.0 - u.time * 9.0); let sweep = exp(-abs(fract(p.y * 0.35 - u.time * 0.22) - 0.5) * 26.0); let blink = 0.82 + 0.18 * hash(vec2f(floor(u.time * 24.0), 1.0)); let snow = 0.75 + 0.5 * hash(floor(q * 110.0) + floor(u.time * 18.0));
  let mesh = smoothstep(0.42, 0.5, max(abs(fract(q.x * 11.0) - 0.5), abs(fract(q.y * 11.0) - 0.5))); let split_ = 0.010 + 0.03 * k; let red = exp(-abs(within(q + vec2f(split_, 0.0), 0.12).d) / 0.009);
  let body = c * ink(h.d) * (0.16 + 0.26 * scan * snow + 0.5 * sweep + 0.12 * mesh) + c * exp(-abs(h.d) / 0.011) * (0.8 + 0.6 * k) + two() * far_ * 0.26 + vec3f(1.0, 0.25, 0.35) * red * 0.22 + c * exp(-max(h.d, 0.0) / 0.16) * (0.12 + 0.45 * k);
  // Le faisceau, ses rais, la poussière et le socle d'où il sort.
  let foot = w.size.w * 0.5 + 1.0; let y = clamp((foot - p.y) / (foot + w.size.w * 0.5), 0.0, 1.0); let span = 0.10 + y * w.size.z * 0.62; let cone = smoothstep(0.0, 0.25, 1.0 - abs(p.x) / span) * step(p.y, foot);
  let rays = 0.45 + 0.75 * noise(vec2f(p.x / span * 9.0 + u.time * 0.25, 3.0)); let disk = length((p - vec2f(0.0, foot)) / vec2f(0.55, 0.075)); let base_ = c * (exp(-abs(disk - 1.0) * 9.0) * 0.8 + exp(-disk * disk) * 0.8) * (0.55 + 0.7 * k);
  return vec4f((body + c * cone * (0.05 + 0.10 * k) * (0.6 + 0.4 * scan) * rays * (1.0 + 0.8 * exp(-y * 5.0)) + base_) * blink, 0.34 * ink(h.d) + 0.25 * exp(-max(h.d, 0.0) / 0.4));
}
