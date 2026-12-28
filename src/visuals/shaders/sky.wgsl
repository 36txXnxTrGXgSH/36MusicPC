// Le ciel des animations : l'heure, les nuages, la pluie et la foudre, décidés par le programme.
fn high() -> f32 { return -cos(u.sky.x * TAU); }
fn day() -> f32 { return smoothstep(-0.22, 0.28, high()); }
// Lueur du matin et du soir ; un ciel couvert l'éteint.
fn dusk() -> f32 { let h = high() - 0.04; return exp(-h * h * 8.0) * (1.0 - 0.80 * u.sky.y); }
fn bolt_age() -> f32 { return fract(u.sky.w) * 64.0; }
fn flash() -> f32 { let t = bolt_age(); if (t > 0.7) { return 0.0; } return exp(-t * 7.0) * select(1.0, 0.35, t > 0.08 && t < 0.13); }
fn sunlight() -> vec3f { let warm = exp(-max(high(), 0.0) * 3.4); return mix(vec3f(1.0, 0.95, 0.86), vec3f(1.0, 0.56, 0.28), warm) * smoothstep(-0.10, 0.22, high()) * (1.0 - 0.88 * u.sky.y); }
// Lumière diffuse : bleutée la nuit, claire le jour, grise sous les nuages.
fn ambient() -> vec3f { let d = day(); var c = mix(vec3f(0.092, 0.118, 0.215), vec3f(0.42, 0.50, 0.60), d); c = mix(c, vec3f(0.40, 0.27, 0.30), 0.45 * dusk()); return c * (1.0 - 0.30 * u.sky.y * d) + vec3f(0.50, 0.56, 0.78) * flash() * 0.9; }
// Couleur du ciel à une hauteur (0 à l'horizon), `side` vers le soleil de 0 à 1.
fn air(y: f32, side: f32) -> vec3f {
  let k = pow(clamp(1.0 - y, 0.0, 1.0), 2.2); let d = day(); let s = dusk(); var c = mix(mix(vec3f(0.013, 0.024, 0.075), vec3f(0.070, 0.092, 0.200), k), mix(vec3f(0.12, 0.35, 0.78), vec3f(0.60, 0.81, 0.96), k), d);
  let morning = step(u.sky.x, 0.5); let low = mix(vec3f(0.98, 0.45, 0.20), vec3f(1.0, 0.62, 0.42), morning); let mid = mix(vec3f(0.55, 0.24, 0.42), vec3f(0.66, 0.48, 0.62), morning);
  c = mix(c, mix(mix(c, mid, 0.55), low, k * k * (0.45 + 0.55 * side)), s * smoothstep(1.25, 0.1, y)); let g = dot(c, vec3f(0.3, 0.59, 0.11)); return mix(c, vec3f(0.90, 0.97, 1.06) * (g * 0.62 + 0.012), u.sky.y * 0.92);
}
// Place du soleil et de la lune : ils traversent l'écran de gauche à droite. `wide` : demi-largeur.
fn sun_at(wide: f32) -> vec2f { return vec2f((u.sky.x - 0.5) * 3.2 * wide, high() * 0.56 + 0.03); }
fn moon_at(wide: f32) -> vec2f { let h = fract(u.sky.x + 0.5) - 0.5; return vec2f(h * 2.6 * wide, -high() * 0.42 + 0.03); }
// Un éclair : une ligne brisée et une branche, du nuage à l'horizon.
fn bolt(d: vec2f, wide: f32) -> f32 {
  let t = bolt_age(); if (t > 0.55 || d.y < 0.0) { return 0.0; } let n = floor(u.sky.w); let h = hash2(vec2f(n, 3.0)); let x = (h.x - 0.5) * 1.7 * wide; let a = x + 0.16 * zigzag(d.y * 6.0, n) + 0.05 * zigzag(d.y * 23.0, n + 1.0); var e = abs(d.x - a);
  let y = 0.30 + 0.25 * h.y; if (d.y < y) { e = min(e, abs(d.x - a - (y - d.y) * (h.x - 0.35) * 1.5 - 0.06 * zigzag(d.y * 19.0, n + 2.0)) * 1.7); } return (smoothstep(0.0042, 0.0008, e) + 0.35 * exp(-e * 55.0) + 0.10 * exp(-e * 9.0)) * flash();
}
// Tout le ciel. `d` : horizontale et hauteur au-dessus de l'horizon ; `run` : défilement des nuages.
fn heaven(d: vec2f, wide: f32, run: f32) -> vec3f {
  let y = max(d.y, 0.0); let sun = sun_at(wide); let to_sun = length(d - sun); let side = exp(-abs(d.x - sun.x) * 1.1 / max(wide, 0.3)); var c = air(y, side); let night = 1.0 - day(); let clear_ = 1.0 - u.sky.y;
  if (night > 0.05 && clear_ > 0.05) { let q = d * 46.0 + vec2f(run * 0.15, 0.0); let id = floor(q); let h = hash2(id); if (h.x > 0.80) { let o = (hash2(id + 5.0) - 0.5) * 0.6; c += vec3f(0.80, 0.88, 1.0) * smoothstep(0.02 + 0.09 * h.y, 0.0, length(fract(q) - 0.5 - o)) * (0.45 + 0.55 * sin(u.time * (1.0 + 2.0 * h.y) + h.x * 90.0)) * (0.35 + 0.75 * band(h.y)) * night * night * clear_ * smoothstep(0.02, 0.35, y); } }
  let light = sunlight(); c = mix(c, mix(vec3f(1.12, 1.04, 0.74), vec3f(1.15, 0.58, 0.26), exp(-max(high(), 0.0) * 3.4)), smoothstep(0.041, 0.036, to_sun) * clear_ * smoothstep(-0.10, 0.05, high())); c += (light * (0.30 * exp(-to_sun * 5.0) + 0.16 * exp(-to_sun * 1.6))) * (1.0 + 0.08 * u.beat) * clear_;
  let moon = moon_at(wide); let m = d - moon; let l = length(m); if (l < 0.6) { let bite = length(m - vec2f(0.020, 0.012)); let face_ = smoothstep(0.044, 0.041, l) * smoothstep(0.030, 0.040, bite + 0.004); c += vec3f(0.95, 0.93, 0.84) * (face_ * (0.80 + 0.2 * noise(m * 70.0)) + 0.13 * exp(-l * 9.0)) * night * (1.0 - 0.85 * u.sky.y); }
  // Nuages en deux couches : ils s'épaississent et s'assombrissent avant la pluie.
  let q = vec2f(d.x, 0.0) / (0.42 + y) * 1.05 + vec2f(run * 0.35 + u.time * 0.014, y * 3.4); let thick = fbm(q * 1.35 + 5.0); let cover = mix(0.66, 0.30, u.sky.y); let k = smoothstep(cover, cover + 0.22, thick) * smoothstep(0.0, 0.10, y + 0.02 + 0.10 * u.sky.y);
  if (k > 0.0) { let lit = clamp(0.62 + (thick - noise(q * 2.7 + normalize(sun - d + 0.001) * 0.22 + 5.0)) * 0.9, 0.0, 1.3); let g = mix(vec3f(0.045, 0.054, 0.090), vec3f(0.93, 0.95, 0.99), day()); let body = mix(g, vec3f(0.42, 0.46, 0.53) * (0.10 + 0.90 * day()), u.sky.y * (0.55 + 0.45 * u.sky.z)); c = mix(c, body * (0.62 + 0.46 * lit) + light * 0.35 * lit * dusk() + air(0.0, side) * dusk() * 0.35, k * 0.94); }
  let wide_bolt = bolt(d, wide); return c + vec3f(0.80, 0.86, 1.0) * wide_bolt * 1.3 + vec3f(0.42, 0.48, 0.70) * flash() * (0.22 + 0.45 * k * exp(-abs(d.x - (hash2(vec2f(floor(u.sky.w), 3.0)).x - 0.5) * 1.7 * wide) * 1.4));
}
// Arc-en-ciel, quand la pluie cesse en plein jour.
fn rainbow(d: vec2f) -> vec3f { let k = u.land.w * (1.0 - u.sky.z) * day() * smoothstep(0.95, 0.55, u.sky.y) * smoothstep(0.02, 0.35, u.land.w); if (k < 0.01) { return vec3f(0.0); } let r = (length(d - vec2f(-0.35, -0.35)) - 0.92) / 0.10; if (r < 0.0 || r > 1.0) { return vec3f(0.0); } return hue(0.80 * (1.0 - r)) * sin(r * 3.1416) * 0.26 * k; }
// La pluie éclaircit ce qu'elle traverse, sans jamais ternir une image claire.
fn rained(c: vec3f, p: vec2f) -> vec3f { let k = min(rainfall(p), 0.55); return c + vec3f(0.62, 0.70, 0.82) * k * (0.30 + 0.55 * day() + 0.9 * flash()) * (1.0 - clamp(dot(c, vec3f(0.3, 0.59, 0.11)), 0.0, 0.92)); }
// Rideau de pluie devant la scène : trois profondeurs, penchées par le vent.
fn rainfall(p: vec2f) -> f32 {
  if (u.sky.z < 0.02) { return 0.0; } var a = 0.0;
  for (var i = 0; i < 3; i++) { let k = f32(i); let z = 1.0 + 0.75 * k; let q = vec2f(p.x + p.y * (0.10 + 0.05 * u.level1.x), p.y) * vec2f(30.0, 1.9) * z + vec2f(k * 17.0, -u.time * (5.2 + 1.3 * k)); let id = floor(q.x); let h = hash(vec2f(id, k)); let y = q.y + h * 13.0; let hh = hash(vec2f(id, floor(y) + k * 9.0)); if (hh < 1.0 - 0.75 * u.sky.z) { continue; } let f = fract(y); a += smoothstep(0.5, 0.36, abs(fract(q.x) - 0.5) * (1.9 + z)) * smoothstep(0.0, 0.35, f) * smoothstep(0.62, 0.40, f) * (0.34 / z); }
  return a * u.sky.z;
}
