// Un seul tube par lettre, qui grésille, cerné d'un second plus fin ; des doubles décalés s'écartent à
// chaque basse. Le verre jette son ombre sur le mur.
fn decor(uv: vec2f) -> vec3f { return wall(uv); }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(5.0); let h = word(p); let id = f32(h.i);
  // Une lettre sur quatre cherche son contact ; ce n'est jamais la même.
  let weak = step(0.74, dice(id)); let buzz = step(0.45, hash(vec2f(floor(u.time * 19.0), id * 3.0)));
  let on = mix(1.0, 0.12 + 0.6 * buzz, weak * (1.0 - 0.7 * k)); let part = 1.0 - weak * smoothstep(0.1, 0.35, abs(h.q.y - (dice(id + 40.0) - 0.5) * 0.7));
  let c = mix(one(), two(), 0.5 + 0.5 * sin(p.x * 0.8 + p.y * 1.3 + hit() * 1.9)); let s = (0.03 + 0.13 * k) * vec2f(1.0, 0.25);
  let a = abs(word(p + s).d); let b = abs(word(p - s).d); let g1 = hue(0.74); let g2 = hue(0.60);
  let ghost = (g1 * (exp(-a / 0.012) + 0.18 * exp(-a / 0.09)) + g2 * (exp(-b / 0.012) + 0.18 * exp(-b / 0.09))) * (0.12 + 0.95 * k);
  let power = 0.62 + 1.1 * k; let mid = max(h.d + 0.028, 0.0); let lit = tube(mid, 0.020, c, power * on * mix(1.0, part, weak)) + light(halo(mid, c, power * 0.85));
  let ring = tube(h.d - 0.100, 0.0085, two(), 0.50 + 0.7 * k); let cast_ = 0.42 * smoothstep(0.05, -0.01, within(p - vec2f(0.045, 0.065), 0.1).d);
  let glint = vec3f(0.55) * smoothstep(0.006, 0.0, abs(h.d + 0.026)) * smoothstep(-0.1, -0.9, slope(h).y) * (1.0 - on);
  return upon(lit, upon(ring, upon(dead(mid, 0.017), upon(vec4f(0.0, 0.0, 0.0, cast_), dusk(h.d, 0.45, 0.45))))) + light(ghost + glint);
}
