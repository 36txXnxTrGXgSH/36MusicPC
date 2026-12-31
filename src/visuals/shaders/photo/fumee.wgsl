// « Fumée au ralenti » : un coup part, et la fumée se déploie lentement, dessinée volute par volute, derrière
// et devant le sujet. L'image change sous son voile.
fn effect(v: View) -> vec3f {
  let own = u.look.w < 1.0 && u.drift.w > 5.5; let since_ = since(); let t = posed(2.0, since_); let n = u.eye.x; let f = min(v.force, 1.3); let h = hash2(vec2f(n, 5.0)); let veil = select(0.0, 1.0, own || u.eye.w < 0.5);
  let new_ = !own || u.look.w * 2.6 > 0.62; let near = 1.0 + 0.05 * (1.0 - exp(-since_ * 0.5)); let uv = (v.uv - 0.5) / near + 0.5 + jolt(since_, 7.0) * 0.022 * f / vec2f(ratio(), 1.0);
  var c = vec3f(0.0); var m = 0.0; if (new_) { c = shot(v, uv); m = inside(contour(place(uv, u.photo.x, v.zoom, v.shift))); } else { c = earlier(uv, 1.12); }
  let p = vec2f(v.uv.x - 0.5, 0.5 - v.uv.y) * vec2f(ratio(), 1.0); let side = select(-1.0, 1.0, h.x > 0.5); let from_ = vec2f(side * ratio() * (0.20 + 0.18 * h.y), -0.44); let mean = textureSampleLevel(now, smp, vec2f(0.5), 16.0).rgb;
  let fire = exp(-since_ * 1.6); let glow = mix(vec3f(1.0, 0.42, 0.14), tint(0.85), 0.45) * (0.25 + 1.1 * fire); let k = tones(mix(vec3f(0.50, 0.50, 0.55), mean * 1.2 + 0.05, 0.45), glow); let light = normalize(from_ - vec2f(0.0, 0.20) + 0.001);
  // Le coup : une étoile brève, et des étincelles qui filent.
  c += glow * exp(-length(p - from_) * 2.6) * 0.75 * fire;
  // Le voile s'ouvre vite, puis presque plus rien ne bouge : c'est là que l'on regarde.
  let burst = 1.0 - exp(-t * 2.4); let drift = t * 0.045; let reach_ = mix(0.62, 1.25, veil) * ratio() * 0.62 * f; var back = vec4f(0.0); var front = vec4f(0.0);
  for (var i = 25; i >= 0 && front.a < 0.995; i--) {
    let j = f32(i); let g = hash2(vec2f(j, n + 60.0)); let w = hash2(vec2f(j, n + 90.0)); let fan = (g.x - 0.5) * 2.7 - side * 0.38; let far_ = reach_ * (0.12 + 0.88 * pow((j + 0.5) / 26.0, 0.75)); let curl = 0.05 * sin(t * 0.8 + j * 1.7);
    let at = from_ + vec2f(sin(fan) + curl, cos(fan) * 0.72) * far_ * burst + vec2f(side * -0.03, 0.10) * drift * (6.0 + 5.0 * w.x); let r = (0.085 + 0.115 * w.y) * mix(1.0, 1.35, veil) * (0.30 + 0.70 * burst) * (1.0 + 0.10 * t); let gone = slip(1.9, 5.2, t + 1.1 * w.x + 0.5 * veil * (1.0 - j / 26.0));
    // Deux volutes sur trois passent derrière le sujet.
    if (i % 3 == 0) { front = lobe(front, p, at + vec2f(0.0, -0.05), r * 0.92, j + n, light, clamp(gone * 1.25, 0.0, 1.0), k); } else { back = lobe(back, p, at, r, j + n, light, gone, k); }
  }
  let there = m * select(1.0, 0.0, !new_); let veiled = 0.96 - 0.10 * (1.0 - fire); let seen = veiled * (1.0 - 0.97 * there * smoothstep(0.25, 0.9, since_ * select(1.0, 0.7, own))); c = c * (1.0 - back.a * seen) + back.rgb * seen; c = c * (1.0 - front.a) + front.rgb;
  let a = (p - from_) * rot(n); let star = 1.0 / (1.0 + 60.0 * abs(a.x)) + 1.0 / (1.0 + 60.0 * abs(a.y)); c += mix(glow, vec3f(1.0, 0.95, 0.85), 0.6) * star * exp(-length(a) * 5.0) * exp(-since_ * 14.0) * 1.1 * f;
  if (since_ < 1.3) { let q = p - from_; let l = length(q); let b = (atan2(q.y, q.x) / TAU + 0.5) * 46.0; let e = hash2(vec2f(floor(b), n + 7.0)); let head = (0.25 + 0.95 * e.x) * (1.0 - exp(-since_ * 3.4)); let o = abs(fract(b) - 0.5) * TAU * l / 46.0; c += vec3f(1.0, 0.72, 0.32) * smoothstep(0.0032, 0.0008, o) * smoothstep(head - 0.09 * exp(-since_ * 2.0), head, l) * step(l, head) * step(0.55, e.y) * exp(-since_ * 2.4) * 1.5; }
  return c;
}
