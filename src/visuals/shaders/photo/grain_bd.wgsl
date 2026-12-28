// Planche imprimée : aplats, trame de points et trait d'encre. Une frappe fait gonfler les points.
fn screen_(p: vec2f, angle: f32, cell: f32) -> vec3f {
  // Centre de la case de trame la plus proche, et distance à lui, en cases.
  let m = rot(angle); let q = p * m / cell; let id = floor(q) + 0.5; return vec3f(m * (id * cell), length(q - id));
}
// Une planche s'imprime claire : les ombres remontent avant la trame.
fn lift(c: vec3f, k: f32) -> vec3f { return clamp(pow(max(c, vec3f(0.0)), vec3f(k)) * 1.12 - 0.03, vec3f(0.0), vec3f(1.0)); }
fn effect(v: View) -> vec3f {
  let f = v.force; let p = centre(v.uv); let t = since(); let cell = 0.0090; let soft = px() / cell * 0.9 + 0.03;
  let mid = (heart() - 0.5) * vec2f(min(u.photo.x, ratio()), 1.0); let l = length(p - mid); let ripple = exp(-pow((l - t * 1.1) * 9.0, 2.0)) * exp(-t * 1.6);
  let gain = 1.0 + (0.16 * u.beat + 0.55 * ripple + 0.10 * u.level1.x) * f; let k = clamp(log(0.46) / log(clamp(mean_(), 0.02, 0.9)), 0.42, 0.90); let nudge = vec2f(0.0020, -0.0012) * (1.0 + 1.6 * u.beat * f);
  // Trois encres, chacune avec sa trame ; la couleur se lit au centre de chaque point.
  var paper = vec3f(0.955, 0.925, 0.850) - 0.035 * noise(p * 260.0); let unit = 1.0 / vec2f(ratio(), 1.0); var c = paper; let angles = array<f32, 3>(0.262, 1.309, 0.0);
  for (var i = 0; i < 3; i++) {
    let shift = nudge * (f32(i) - 1.0); let s = screen_(p + shift, angles[i], cell); let here = lift(shot(v, (s.xy - shift) * unit + 0.5), k); let ink = clamp(1.0 - here[i], 0.0, 1.0);
    let dose = smoothstep(0.06, 0.94, ink); let r = sqrt(dose) * 0.74 * gain; let dot_ = smoothstep(r + soft, r - soft, s.z);
    // Encres jamais tout à fait pures : elles laissent passer un peu des deux autres.
    var film_ = vec3f(1.0); film_[i] = 0.09; film_[(i + 1) % 3] = 0.90; film_[(i + 2) % 3] = 0.94; c *= mix(vec3f(1.0), film_, dot_);
  }
  let clean = lift(shot(v, v.uv), k); let g = luma(clean); let flat_ = clean * (floor(g * 5.0 + 0.5) / 5.0 + 0.04) / max(g, 0.05); c = mix(c, min(flat_, vec3f(1.0)) * paper, 0.42);
  // Noirs pleins, puis hachures dans les ombres.
  let hatch = smoothstep(0.24, 0.36, abs(fract((p.x + p.y) / (cell * 0.95)) - 0.5) + g * 0.55); c *= mix(0.30, 1.0, mix(1.0, hatch, smoothstep(0.30, 0.12, g)));
  let line = smoothstep(0.055, 0.135 - 0.03 * u.beat, edges(v.at, 0.35 + 0.5 * u.beat * f)); c = mix(c, vec3f(0.045, 0.035, 0.07), line * 0.94);
  // Rayons d'encre derrière le sujet quand la musique frappe.
  let a = atan2(p.y - mid.y, p.x - mid.x) / TAU; let ray = step(0.5, fract(a * 26.0 + 0.02 * u.time)) * smoothstep(0.42, 0.95, l) * (1.0 - v.m); c = mix(c, c * mix(tint(0.8), vec3f(1.0), 0.25), ray * (0.18 + 0.55 * exp(-t * 2.5)) * f);
  return c * (0.95 + 0.07 * u.beat);
}
