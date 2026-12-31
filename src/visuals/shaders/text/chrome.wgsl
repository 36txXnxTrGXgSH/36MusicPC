// Chrome des années 80 : le ciel et l'horizon se reflètent dans les lettres, la ligne bouge à la basse.
fn decor(uv: vec2f) -> vec3f {
  let g = ground(); let q = (uv - vec2f(0.5, g - 0.16)) * vec2f(ratio(), 1.0); var sky_ = mix(vec3f(0.03, 0.01, 0.10), mix(two(), vec3f(1.0, 0.2, 0.6), 0.5) * 0.35, smoothstep(0.1, g, uv.y));
  if (uv.y < g) {
    // Soleil couchant tranché de bandes, derrière une crête.
    let r = length(q); let bar = smoothstep(0.0, 0.004, abs(fract(q.y * 26.0 + u.time * 0.10) - 0.5) / 26.0 - 0.017 * smoothstep(-0.10, 0.20, q.y)); let sun = mix(vec3f(1.0, 0.75, 0.25), mix(two(), vec3f(1.0, 0.15, 0.55), 0.5), smoothstep(-0.22, 0.16, q.y));
    sky_ += stars(uv) * 0.6 * smoothstep(0.232, 0.236, r) + sun * (smoothstep(0.235, 0.232, r) * mix(1.0, bar, step(-0.06, q.y)) * 0.62 + 0.20 * exp(-max(r - 0.23, 0.0) * 7.0) * (0.7 + 0.8 * kick(3.0)));
    let hill = g - 0.015 - 0.10 * fbm(vec2f(uv.x * ratio() * 3.0, 9.0)) * smoothstep(0.12, 0.60, abs(q.x)); return mix(sky_, vec3f(0.020, 0.008, 0.050) + two() * 0.05 * smoothstep(hill, g, uv.y), smoothstep(hill, hill + 0.002, uv.y));
  }
  let z = 0.16 / (uv.y - g + 0.02); let x = (uv.x - 0.5) * ratio() * z * 3.0; let y = z * 3.0 + u.time * 0.4 + steps(6.0) * 0.5;
  let e = 0.03 + 0.05 * z; let l = smoothstep(e, 0.0, abs(fract(x) - 0.5)) + smoothstep(e, 0.0, abs(fract(y) - 0.5));
  return sky_ * 0.15 + mix(one(), two(), 0.5) * l * exp(-z * 0.35) * (0.35 + 0.9 * kick(3.0));
}
// Ce que le métal voit : bleu nuit, ciel clair, horizon net, sol chaud.
fn mirror_(y: f32, x: f32, line: f32) -> vec3f {
  let t = y + 0.018 * sin(x * 4.0 + u.time * 0.7) + 0.012 * sin(x * 9.0 - 1.0); let up = mix(vec3f(0.03, 0.08, 0.36), vec3f(0.92, 0.98, 1.0), pow(smoothstep(line - 0.62, line, t), 1.5)); let down = mix(vec3f(0.07, 0.02, 0.05), vec3f(1.0, 0.74, 0.42), smoothstep(line, line + 0.55, t));
  return mix(mix(up, one(), 0.14), mix(down, two(), 0.18), smoothstep(line, line + 0.012, t));
}
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(4.0); let h = word(p); let y = p.y / max(w.size.w, 0.5) + 0.5; let line = 0.54 - 0.20 * k; var o = dusk(h.d, 0.35, 0.4); o = upon(paint(vec3f(0.02, 0.01, 0.06), ink(h.d - 0.050)), o);
  if (h.d < 0.03) {
    // Biseau poli : sa pente renvoie une autre partie du ciel que la face.
    let n = bevel(h, 0.050); let v = eye(p); let r = reflect(-v, n); let flat_ = mirror_(y + r.x * 0.05, p.x, line); let tilt = clamp(0.5 + 0.62 * r.y, 0.0, 1.0); let cut = mirror_(tilt, p.x + r.x, 0.5);
    let at = smoothstep(-0.052, -0.044, h.d); let metal = mix(flat_, cut * (0.75 + 0.45 * max(-n.y, 0.0)), at) * (0.88 + 0.45 * k) + vec3f(1.0) * gloss(n, v, lamp(), 0.16) * 0.8;
    o = upon(paint(vec3f(0.85, 0.92, 1.0) * (0.55 + 0.45 * smoothstep(0.4, -0.6, n.y)), ink(h.d - 0.014)), o); o = upon(paint(metal, ink(h.d)), o);
  }
  let edge = neon(h.d - 0.064, 0.009, two(), 0.55 + 0.9 * k);
  // Étoiles sur les coins, une nouvelle place à chaque basse.
  var glint = 0.0; for (var j = 0; j < 3; j++) { let i = i32(dice(f32(j) * 5.0 + 1.0) * w.size.x); let g = w.glyphs[min(i, max(count() - 1, 0))].at; let c = p - g.xy - vec2f(g.z - 0.16, -(g.w - 0.16)); let s = 0.45 * k + 0.05; glint += max(exp(-abs(c.x) / 0.006 - abs(c.y) / s * 3.0), exp(-abs(c.y) / 0.006 - abs(c.x) / s * 3.0)) + 0.6 * exp(-length(c) / 0.03); }
  return upon(edge, o) + light(vec3f(1.0) * glint * k * 1.3);
}
