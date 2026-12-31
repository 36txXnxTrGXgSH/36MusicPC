// Tableau de gare : à chaque basse, des volets tournent et passent par d'autres lettres.
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  var o = vec4f(0.0); let k = kick(4.0);
  for (var i = 0; i < count(); i++) {
    let g = w.glyphs[i].at; let q = p - vec2f(g.x, 0.0); let row = select(0.0, round(g.y / 0.95 * 2.0) * 0.475, w.life.w > 1.5); let half_ = vec2f(max(g.z - 0.10, 0.27), 0.46); let c = abs(q - vec2f(0.0, row)) - half_ + 0.06;
    let b = length(max(c, vec2f(0.0))) + min(max(c.x, c.y), 0.0) - 0.06; if (b > 0.25) { continue; }
    // Un volet sur deux se retourne, l'un après l'autre.
    let go = step(0.45, dice(f32(i) * 3.0)); let t = clamp((w.low.y - 0.035 * f32(i)) / 0.42, 0.0, 1.0); let turning = go * step(t, 0.999); let beat = t * 4.0; let turn_ = fract(beat); let y = q.y - row;
    let flap = abs(cos(turn_ * 3.14159)); var v = p; if (turning > 0.5) { let upper = turn_ < 0.5; if ((upper && y < 0.0) || (!upper && y > 0.0)) { v.y = row + y / max(flap, 0.08); } }
    var d = letter(i, v - g.xy); if (turning > 0.5) { d = swapped(vec2f(v.x, v.y - row + g.y), i, hash(vec2f(f32(i), hit() * 5.0 + floor(beat + 0.5)))); }
    let shade_ = (0.80 + 0.20 * step(0.0, y)) * mix(1.0, 0.45 + 0.55 * flap, turning); let seam = smoothstep(0.004, 0.012, abs(y)); let plate = mix(vec3f(0.055, 0.058, 0.070), vec3f(0.12, 0.125, 0.145), 0.5 - y) * shade_ * (1.0 + 0.8 * smoothstep(-0.03, 0.0, b));
    let c2 = mix(mix(vec3f(1.0, 0.93, 0.75), one(), 0.35), two(), turning * 0.5) * shade_ * (0.85 + 0.4 * k); let body = mix(plate, c2, ink(d)) * mix(0.25, 1.0, seam); o = upon(upon(paint(body, ink(b)), dusk(b, 0.06, 0.55)), o);
  }
  return o;
}
