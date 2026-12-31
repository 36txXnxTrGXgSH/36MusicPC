// Le mot tourne sur deux bandes de verre sombre autour du sujet, l'une dans chaque sens.
// Un texte trop long pour l'anneau s'écrit plus petit.
fn ring(q: vec2f, radius: f32, most: f32, turn: f32) -> f32 {
  let unit = w.size.z + 0.7; let tall = min(most, TAU * radius / unit); let n = max(floor(TAU * radius / (unit * tall)), 1.0); let wide = TAU * radius / n / unit;
  let a = fract((atan2(q.x, -q.y) / TAU + turn) * n) - 0.5; return word(vec2f(a * unit * wide / tall, (radius - length(q)) / tall)).d * tall;
}
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  var mid = w.place.xy; let framed = w.mode.x > 2.5; if (framed) { mid = w.card.xy + w.card.zw * 0.5; } else if (w.mode.x > 1.5 && u.subject.z > 0.5) { mid = clamp(u.subject.xy / vec2f(u.photo.x, 1.0), vec2f(0.3), vec2f(0.7)); }
  let k = kick(3.5); let q = (uv - mid) * vec2f(ratio(), 1.0); let r = length(q); let size = clamp(w.place.z * 0.42, 0.065, 0.105) * (1.0 + 0.05 * k);
  // Derrière une photo réduite, les anneaux dépassent en haut et en bas.
  let go = steps(5.0) / 32.0 + u.time * 0.012; let a = select(0.250, 0.385, framed) + 0.010 * k; let b = a + size * 1.35; var d = 9.0;
  if (abs(r - a) < size * 1.2) { d = ring(q, a, size, go); } if (abs(r - b) < size * 1.2) { d = min(d, ring(q, b, size * 0.8, -go)); }
  let outer = step((a + b) * 0.5, r); let band_ = abs(r - mix(a, b, outer)) - size * mix(0.62, 0.52, outer); let e = 1.0 / u.size.y; let c = mix(vec3f(1.0), one(), 0.25 + 0.35 * outer);
  // Bande : verre fumé, filets clairs, deux reflets qui restent en place pendant qu'elle tourne.
  let turn_ = atan2(q.y, q.x); let sheen = pow(max(cos(turn_ + 2.2), 0.0), 14.0) + 0.6 * pow(max(cos(turn_ - 0.9), 0.0), 20.0); let glass = clamp(0.5 - band_ / e, 0.0, 1.0);
  let line = clamp(1.0 - abs(band_ + 0.003) / (1.4 * e), 0.0, 1.0); let near = min(d, 0.2); let glow = exp(-max(near, 0.0) / (size * (0.08 + 0.10 * k))) * (0.30 + 0.45 * k) * glass;
  let body = vec4f(mix(two(), one(), outer) * (0.035 + 0.05 * k) + vec3f(0.30) * sheen * smoothstep(0.0, -size * 0.9, band_) + mix(c, two(), 0.3) * line * (0.35 + 0.5 * k + sheen), 0.62) * glass;
  return upon(paint(c, clamp(0.5 - near / e, 0.0, 1.0)), upon(body, vec4f(0.0, 0.0, 0.0, 0.34 * exp(-max(band_, 0.0) * 22.0)))) + light(mix(c, two(), 0.35) * glow + mix(two(), one(), outer) * exp(-max(band_, 0.0) / 0.02) * (1.0 - glass) * (0.10 + 0.75 * k));
}
fn ground() -> f32 { return 9.0; }
