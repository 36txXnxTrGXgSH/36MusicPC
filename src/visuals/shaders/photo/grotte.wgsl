// « Grotte » : l'image est une peinture sur la roche, à l'ocre et au charbon. Une torche passe, sa flamme suit
// la musique ; les creux gardent leur ombre et les couleurs se réveillent sous elle.
fn rock(p: vec2f) -> f32 { return noise(p * 2.3 + 3.0) * 0.50 + noise(p * vec2f(6.0, 4.6) + 11.0) * 0.24 + noise(rot(0.6) * p * 15.0) * 0.085 + noise(rot(1.1) * p * 41.0) * 0.020; }
fn effect(v: View) -> vec3f {
  let f = v.force; let p = vec2f(v.uv.x - 0.5, 0.5 - v.uv.y) * vec2f(ratio(), 1.0); let wide = ratio() * 0.5; let dark = 1.0 - turn_off(); let walk = u.time * 0.26; let own = (heart() - 0.5) * vec2f(1.0, -1.0) * vec2f(min(u.photo.x, ratio()), 1.0);
  let torch = mix(stroll(walk, u.photo.w) * vec2f(wide * 0.82, 0.36), own, 0.35 + 0.30 * sin(u.time * 0.21)) + vec2f(0.0, 0.012 * sin(u.time * 3.1)); let q = p - torch; let d = length(q);
  let r0 = rock(p); let e = 0.004; let g = vec2f(rock(p + vec2f(e, 0.0)) - r0, rock(p + vec2f(0.0, e)) - r0) / e; let n = normalize(vec3f(-g * 0.62, 1.0)); let to = normalize(vec3f(-q, 0.20)); let near = max(dot(n, to), 0.0);
  // La flamme : jamais deux fois la même, plus forte sur les basses.
  let flame = 0.60 + 0.18 * noise(vec2f(u.time * 7.0, 1.0)) + 0.13 * noise(vec2f(u.time * 17.0, 5.0)) + (0.34 * u.bass + 0.16 * u.beat) * f; let reach_ = 0.36 + 0.15 * u.energy * f; let light = flame * (exp(-d * d / (reach_ * reach_)) * 1.25 + exp(-d * 2.2) * 0.32); let warm = mix(vec3f(1.0, 0.46, 0.14), vec3f(1.0, 0.82, 0.55), clamp(light * 0.9, 0.0, 1.0));
  let stone = mix(vec3f(0.42, 0.33, 0.26), vec3f(0.66, 0.55, 0.43), smoothstep(0.30, 0.70, r0)) * (0.40 + 0.32 * fbm(rot(0.9) * p * 9.0)); let crack = smoothstep(0.012, 0.0, abs(fbm(p * 1.7 + 40.0) - 0.47)) * 0.50;
  // La peinture : trois terres, le trait au charbon, usée sur les bosses.
  let c = scene_(v); let l = luma(c); let mean = mean_(); let at = place(v.uv, u.photo.x, v.zoom, v.shift); let line = smoothstep(0.045, 0.16, edges(at, 1.3)); let ochre = mix(mix(vec3f(0.20, 0.085, 0.050), vec3f(0.62, 0.20, 0.080), smoothstep(mean * 0.35, mean * 0.95, l)), mix(vec3f(0.86, 0.56, 0.20), vec3f(0.95, 0.86, 0.68), smoothstep(mean * 1.5, mean * 2.8 + 0.1, l)), smoothstep(mean * 0.9, mean * 1.6 + 0.04, l)); let tone = mix(ochre, c / max(l, 0.05) * luma(ochre), 0.34 + 0.22 * u.beat * f); let worn = smoothstep(0.24, 0.40, fbm(rot(0.6) * p * 19.0)); var wall = mix(stone, tone, 0.90 * worn); wall = mix(wall, vec3f(0.055, 0.040, 0.035), line * (0.55 + 0.45 * worn)); wall *= 1.0 - crack;
  var o = lit(wall, warm * light * (0.34 + 0.90 * near) * dark * 1.20) + wall * vec3f(0.028, 0.030, 0.045); 
  // Étincelles et halo de la torche.
  for (var i = 0; i < 7; i++) { let k = f32(i); let a = fract(u.time * (0.45 + 0.1 * k) + k * 0.37); let s = torch + vec2f(0.05 * sin(k * 3.0 + u.time * 2.0) * (0.4 + a), 0.05 + 0.30 * a); o += vec3f(1.0, 0.62, 0.22) * smoothstep(0.0034, 0.0008, length(p - s)) * (1.0 - a) * (0.4 + 0.9 * u.level1.z) * 1.3; }
  return o + warm * exp(-d * 8.0) * 0.085 * flame * dark;
}
