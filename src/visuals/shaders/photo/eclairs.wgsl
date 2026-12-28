// Une autre image du dossier traverse l'écran sur un temps fort, une fois par seconde au plus.
fn effect(v: View) -> vec3f {
  let every = max(ceil(u.go.z / 60.0), 1.0) * select(2.0, 1.0, v.force > 1.2); let n = u.subject.w; let i = floor(n / every); let first = n - i * every < 0.5;
  let t = u.shape.w; let on = select(0.0, smoothstep(0.0, 0.03, t) * smoothstep(0.34, 0.16, t), first) * min(v.force, 1.0);
  let punch = 0.045 * u.beat * v.force; let uv = (v.uv - 0.5) * (1.0 - punch) + 0.5; let s = (0.0015 + 0.010 * u.beat * u.onset.z) * v.force;
  let mid = shot(v, uv); var c = mid; if (u.side.w > 0.5) { c = vec3f(shot(v, uv + vec2f(s, 0.0)).r, mid.g, shot(v, uv - vec2f(s, 0.0)).b); }
  let y = v.uv.y - 0.5; let h = hash2(vec2f(i, 4.0)); let lean = (h.x - 0.5) * 0.5 * (v.uv.x - 0.5); let row = floor(v.uv.y * 9.0); let g = vec3f(0.3, 0.59, 0.11);
  if (on > 0.0) {
    // Bandes qui s'ouvrent ; la clarté suit celle de l'image en place : pas d'éclair blanc.
    let open = smoothstep(0.0, 0.10, t) * 0.62; let d = abs(y + lean) - open * (0.55 + 0.45 * hash(vec2f(row, i))); let q = (v.uv - 0.5) * vec2f(ratio(), 1.0) / max(ratio(), 1.0) * 0.96 + 0.5;
    let other = tile(floor(h.y * 16.0), q + vec2f((hash(vec2f(row, i + 2.0)) - 0.5) * 0.10 * (1.0 - open), 0.0), max(ratio(), 1.0)); let mean = dot(textureSampleLevel(now, smp, vec2f(0.5), 9.0).rgb, g) + 0.06;
    let k = tint(h.x); let print = mix(other, k * dot(other, g) * 1.6, 0.35); let safe = min(1.0, (mean * 1.9 + 0.10) / (dot(tile(floor(h.y * 16.0), vec2f(0.5), 0.002), g) + 0.02));
    c = mix(c, print * safe, on * covered(d)) + k * exp(-abs(d) * u.size.y * 0.10) * on * 0.35;
  }
  return c * (0.94 + 0.10 * u.level1.x) + tint(0.5 + y) * exp(-(0.5 - abs(y)) * 16.0) * (0.05 + 0.35 * u.level1.x) * v.force;
}
