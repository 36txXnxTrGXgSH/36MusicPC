// « Fenêtre du train » : la photo est le paysage, vu de la banquette ; un tunnel amène la suivante.
// `raw` défait la courbe de lumière appliquée à la fin : la photo garde ses vraies couleurs.
fn raw(c: vec3f) -> vec3f { return -log(1.0 - min(c, vec3f(0.988))) / (1.3 * 1.65); }
fn sight(t: texture_2d<f32>, a: f32, q: vec2f, slide_: f32, shape: f32) -> vec3f {
  // Photo large : le train la longe lentement. Photo en hauteur : entière, entre deux bords flous.
  if (a > shape * 0.62) { let span = min(shape / a, 1.0) * 0.94; let mid = clamp(0.5 + slide_ * (1.0 - span), 0.0, 1.0); return cut_(t, a, q, shape, vec2f(mid, heart().y), 0.94, pane_().y * 2.0); }
  let x = q.x * shape / a; let c = textureSampleLevel(t, smp, vec2f(x, q.y) * 0.98 + 0.5, lod(vec2f(textureDimensions(t)), 0.98 / (pane_().y * 2.0))).rgb; return mix(c, soft(t, a, q * vec2f(1.0, 0.9) + 0.5, 5.0) * 0.55, smoothstep(0.500, 0.512, abs(x)));
}
fn effect(v: View) -> vec3f {
  let p = vec2f(v.uv0.x - 0.5, 0.5 - v.uv0.y) * vec2f(ratio(), 1.0); let half_ = pane_(); let e = p + jolt() * 0.6 - PANE; let t = select(9.0, u.look.w, u.look.w < 1.0 && u.drift.w > 5.5); let dim = select(0.0, smoothstep(0.02, 0.22, t) * smoothstep(0.98, 0.78, t), t < 1.0); let night = max(1.0 - day(), dim); let mood = mix(textureSampleLevel(before, smp, vec2f(0.5), 16.0).rgb, textureSampleLevel(now, smp, vec2f(0.5), 16.0).rgb, relay()); var c = vec3f(0.0);
  if (box(e, half_, 0.05) < 0.004) {
    let w = drops(p); let q = vec2f((e.x + w.x) / half_.x, -(e.y + w.y) / half_.y) * 0.5; let shape = half_.x / half_.y; let pan = 0.32 * sin(u.time * 0.05 + 1.0); let front = q.x + 0.5; var pic: vec3f;
    // Le tunnel entre et sort par la droite, avec ses lampes.
    let enter = 1.35 - t / 0.30 * 1.6; let leave = 1.35 - (t - 0.68) / 0.30 * 1.6; let inside_ = t < 1.0 && front > enter && front < leave; if (inside_) { let x = q.x * 6.0 + u.time * 9.0; let l = fract(x / 5.0) - 0.5; let v2 = band(hash(vec2f(floor(x / 5.0), 2.0))); let lamp = mix(vec3f(1.0, 0.68, 0.34), tint(v2), 0.3) * (0.5 + 0.9 * v2); let g = vec2f(x * 1.2, q.y * 16.0); pic = vec3f(0.030, 0.028, 0.032) * (0.7 + 0.6 * noise(g)) + lamp * exp(-length(vec2f(l * 1.4, (q.y + 0.18) * 2.0)) * 5.0) * 0.55 + lamp * 1.2 * smoothstep(0.02, 0.0, box(vec2f(l, q.y + 0.18), vec2f(0.10, 0.012), 0.01)); } else if (t < 1.0 && front <= enter) { pic = sight(before, u.photo.y, q, pan, shape); } else { pic = sight(now, u.photo.x, q, pan, shape); } if (t < 1.0) { let rim = min(abs(front - enter), abs(front - leave)); pic = mix(vec3f(0.30, 0.28, 0.27) * (0.4 + mood), pic, smoothstep(0.012, 0.035, rim)); }
    // Poteaux et fils qui passent, reflets de vitesse.
    if (!inside_) { let gap = 6.5; let g = (fract((u.go.x + q.x * 4.0) / gap) - 0.5) * gap / 4.0; pic = mix(pic, vec3f(0.05), smoothstep(0.022, 0.004, abs(g)) * 0.50); let sag = 0.10 * g * g; let wire = min(abs(q.y + 0.405 - sag), abs(q.y + 0.440 - sag * 1.1)); pic = mix(pic, vec3f(0.04), 0.55 * smoothstep(0.0036, 0.0014, wire)); }
    c = raw(clamp(pic + w.z * 0.10, vec3f(0.0), vec3f(1.0)));
  }
  let sun = (mood * 0.9 + 0.22) * (1.0 - 0.85 * dim) * mix(0.42, 1.0, day()); return film(carriage(p, c, sun, night) * 1.65);
}
