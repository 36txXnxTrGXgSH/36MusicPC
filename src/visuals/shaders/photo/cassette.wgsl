// Vieille bande vidéo : la barre de défaut qui descend laisse passer l'image suivante.
fn effect(v: View) -> vec3f {
  let uv = v.uv; let t = u.time; let row = floor(uv.y * 240.0); let j = (hash(vec2f(row, floor(t * 24.0))) - 0.5) * 0.0025;
  let y = fract(uv.y - t * 0.09); let wide = 0.035 + 0.09 * u.level1.x * v.force; let roll = exp(-abs(y - 0.5) * 60.0); let inside_ = smoothstep(wide, wide - 0.012, abs(y - 0.5));
  // Bas de l'image : la tête de lecture décroche.
  let foot = smoothstep(0.955, 1.0, uv.y); let tear = (foot * 0.10 + roll * 0.020) * (noise(vec2f(uv.y * 90.0, t * 20.0)) - 0.35) + inside_ * 0.012 * sin(uv.y * 150.0 + t * 30.0);
  let q = uv + vec2f(j + tear + 0.004 * u.beat * sin(uv.y * 40.0 + t * 9.0), 0.0); let s = 0.0030 + 0.0045 * u.onset.z * v.force;
  var c: vec3f; if (inside_ > 0.5) { let m = coming(q, 1.06); c = vec3f(m.r, m.g * 0.96, m.b * 1.05) * 1.05; }
  else { let a = shot(v, q + vec2f(s, 0.0)); let b = shot(v, q - vec2f(s, 0.0)); c = vec3f(a.r, (a.g + b.g) * 0.5, b.b); }
  let g = dot(c, vec3f(0.3, 0.59, 0.11)); c = mix(vec3f(g), c, 0.82) * vec3f(1.04, 0.98, 1.02) + vec3f(0.035, 0.02, 0.05);
  c *= 0.90 + 0.10 * sin(uv.y * u.size.y * 1.05); let grain = hash(v.uv0 * u.size * 0.5 + floor(t * 24.0) * 3.0) - 0.5;
  let snow = step(0.985 - 0.02 * u.level1.z, hash(vec2f(floor(uv.x * 160.0) + floor(t * 24.0) * 5.0, row))) * max(inside_, foot);
  return c + grain * (0.07 + 0.10 * inside_) + roll * 0.05 + snow * 0.35;
}
