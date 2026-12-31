// Des lettres de verre soufflé se remplissent au niveau des basses ; la surface clapote à chaque frappe
// et l'image du fond se tord à travers.
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(3.0); let h = word(p); let half_ = w.size.w * 0.5; let slosh = sin(p.x * 2.3 + u.time * 2.1) * 0.025 + sin(p.x * 5.1 - u.time * 3.3) * 0.014 + sin(p.x * 3.4 - w.low.y * 11.0) * 0.10 * k; let top = mix(half_ * 0.62, -half_ * 0.80, clamp(level() * 0.85 + 0.22 * k, 0.0, 1.0)) + slosh;
  let out_ = upon(dusk(h.d - 0.02, 0.05, 0.35), dusk(h.d, 0.25, 0.30)); let c0 = mix(one(), two(), clamp((p.y - top) / w.size.w, 0.0, 1.0)); let halo_ = light(c0 * exp(-max(h.d, 0.0) / 0.14) * (0.08 + 0.40 * k)); if (h.d > 0.03) { return out_ + halo_; }
  // Un boudin de verre : plat au milieu, très penché au bord, donc très déformant.
  let n = bevel(h, 0.125); let v = eye(p); let bend = n.xy * (1.0 - n.z) * 0.30 + n.xy * 0.045; let seen = behind(uv - bend * w.place.z / vec2f(ratio(), 1.0)); let fres = 0.05 + 0.95 * pow(1.0 - max(dot(n, v), 0.0), 3.0); let shine = studio(reflect(-v, n));
  let y = p.y - top - n.y * 0.06; let wet = smoothstep(-px(), px(), y); let deep = clamp(y / w.size.w, 0.0, 1.0); let c = mix(one(), two(), deep);
  let b = vec2f(p.x * 6.0, p.y * 6.0 + u.time * (0.9 + 0.8 * k)); let id = floor(b); let r = 0.10 + 0.18 * hash(id); let o_ = length(fract(b) - 0.5 - 0.2 * (hash(id + 5.0) - 0.5)); let bubble = step(0.62, hash(id + 2.0)) * (smoothstep(r, r - 0.05, o_) - 0.75 * smoothstep(r - 0.05, r - 0.12, o_));
  // Le liquide laisse passer le fond, teinté ; son bas concentre la lumière.
  let caustic = pow(max(n.y, 0.0), 2.0) * 0.9 + 0.25 * noise(vec2f(p.x * 7.0 + u.time, p.y * 5.0 - u.time * 0.6)); let through = seen.rgb * (c * 0.75 + 0.15); let water = mix(c * 0.52, through * 1.3 + c * 0.26, 0.55 * seen.a) + c * (caustic + 0.35 * exp(-max(y, 0.0) / 0.05)) + vec3f(1.0) * (bubble * 0.40 + 0.75 * exp(-abs(y) / 0.010));
  let empty = seen.rgb * vec3f(0.86, 0.92, 0.95) + vec3f(0.012); let glassy = mix(0.42, 1.0, seen.a); let inner = ink(h.d); let hi = shine * (0.16 + fres) + vec3f(1.0) * gloss(n, v, lamp(), 0.14) * 1.1 + mix(vec3f(0.85, 0.93, 1.0), c, 0.3) * smoothstep(-0.026, 0.0, h.d) * (0.30 + 0.35 * k);
  let body = mix(vec4f(empty, 1.0) * glassy, vec4f(water, 1.0) * mix(0.90, 1.0, seen.a), wet); return upon(body * inner, out_) + light(hi * inner) + halo_ * (1.0 - inner);
}
