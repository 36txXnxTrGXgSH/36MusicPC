// Des lettres de verre se remplissent au niveau des basses ; la surface clapote à chaque frappe.
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(3.0); let h = word(p); let half_ = w.size.w * 0.5; let slosh = sin(p.x * 2.3 + u.time * 2.1) * 0.025 + sin(p.x * 5.1 - u.time * 3.3) * 0.014 + sin(p.x * 3.4 - w.low.y * 11.0) * 0.10 * k; let top = mix(half_ * 0.62, -half_ * 0.80, clamp(level() * 0.85 + 0.22 * k, 0.0, 1.0)) + slosh; let y = p.y - top;
  let wet = smoothstep(-px(), px(), y); let deep = clamp(y / w.size.w, 0.0, 1.0); let g = clamp(-h.d / 0.10, 0.0, 1.0); let c = mix(one(), two(), deep);
  let b = vec2f(p.x * 6.0, p.y * 6.0 + u.time * (0.9 + 0.8 * k)); let id = floor(b); let r = 0.10 + 0.18 * hash(id); let o_ = length(fract(b) - 0.5 - 0.2 * (hash(id + 5.0) - 0.5)); let bubble = step(0.62, hash(id + 2.0)) * (smoothstep(r, r - 0.05, o_) - 0.75 * smoothstep(r - 0.05, r - 0.12, o_));
  let water = c * (0.55 + 0.45 * g + 0.35 * exp(-y / 0.05)) + vec3f(1.0) * (bubble * 0.45 + 0.7 * exp(-abs(y) / 0.012)); let glass = mix(vec3f(0.85, 0.93, 1.0), c, 0.3); let inner = ink(h.d); let shine = smoothstep(0.35, 0.6, g) * smoothstep(0.85, 0.6, g) * step(p.y * 0.4 + h.q.x, -0.02);
  var o = vec4f(water, 1.0) * inner * wet * 0.93; o = upon(o, vec4f(glass * 0.07, 0.38) * inner); o += light(vec3f(1.0) * shine * inner * 0.10); return upon(upon(paint(glass * (0.75 + 0.4 * k), stroke(h.d - 0.012, 0.016)), o), dusk(h.d, 0.25, 0.4)) + light(c * exp(-max(h.d, 0.0) / 0.14) * (0.10 + 0.40 * k));
}
