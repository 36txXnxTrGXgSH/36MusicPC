// Enseigne de bar : lettres dépareillées qui sautent et se rallument une à une, cadre d'ampoules.
fn decor(uv: vec2f) -> vec3f { return wall(uv); }
fn pose(i: i32) -> vec4f {
  let mine = f32(i32(hit()) % max(count(), 1) == i); let k = kick(5.5); let h = hash(vec2f(f32(i), 4.0)) - 0.5;
  return vec4f(0.0, 0.05 * h - 0.16 * mine * k, 0.10 * h + 0.16 * mine * k * h, 0.94 + 0.10 * hash(vec2f(f32(i), 7.0)) + 0.10 * mine * k);
}
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(3.0); let h = word(p); let id = f32(h.i); let loud = smoothstep(0.55, 0.9, w.low.z);
  // Après une basse, chaque lettre se rallume à son tour, d'un blanc chaud.
  let late = 0.05 + 0.32 * dice(id); let on = smoothstep(late, late + 0.03, w.low.y) + loud * exp(-w.low.y * 6.0);
  let c = mix(vec3f(1.0, 0.80, 0.52), bright_(hit()), clamp(k * 1.3, 0.0, 1.0)); let half_ = vec2f(w.size.z, w.size.w) * 0.5 + vec2f(0.42, 0.34);
  let b = abs(p) - half_ + 0.22; let frame = length(max(b, vec2f(0.0))) + min(max(b.x, b.y), 0.0) - 0.22;
  // Ampoules qui courent autour du cadre.
  let a = select(p.x + select(0.0, 100.0, p.y > 0.0), p.y + 50.0, b.x > b.y); let bulb = fract(a / 0.20); let run = step(0.5, fract((floor(a / 0.20) + hit()) * 0.5));
  let dot_ = length(vec2f((bulb - 0.5) * 0.20, frame)); let glow = exp(-dot_ / 0.035) * (0.25 + 0.95 * run) + ink(dot_ - 0.030) * (0.3 + 0.7 * run);
  let box_ = paint(vec3f(0.025, 0.02, 0.03), 0.55 * ink(frame + 0.03)); let power = min(on, 1.4) * (0.85 + 0.6 * k); let ad = abs(h.d); let glass = smoothstep(0.044, 0.021, ad);
  var wide = 0.0; for (var j = 0; j < 5 * i32(w.life.w); j++) { let i = column(j / 5, p.x) + j % 5 - 2; if (i < 0 || i >= count()) { continue; } let l = 0.05 + 0.32 * dice(f32(i)); wide = max(wide, near(p, i, 0.16) * (smoothstep(l, l + 0.03, w.low.y) + loud * exp(-w.low.y * 6.0))); }
  let tube = vec4f(c * (glass * 0.9 + 0.55 * exp(-ad / 0.068)) * power + vec3f(0.85) * smoothstep(0.026, 0.005, ad) * min(power, 1.0) + c * wide * 0.22 * (0.8 + k), glass * min(power * 1.4, 1.0));
  return upon(tube, upon(dead(h.d, 0.020), upon(box_, dusk(frame, 0.35, 0.35)))) + light(vec3f(1.0, 0.72, 0.36) * glow);
}
