// Lignes décalées, blocs figés sur l'image suivante, couleurs qui se séparent avec les attaques.
fn effect(old: View) -> vec3f {
  let v = view(old.uv0, glitch(old.uv0, clamp(u.beat * 0.9 * old.force, 0.0, 1.0)));
  let uv0 = v.uv0; let uv = v.uv; let force = v.force; let t = floor(u.time * 9.0);
  // Des blocs restent collés sur l'autre image, comme une vidéo mal décodée.
  let n = vec2f(floor(9.0 * ratio()), 14.0); let id = floor(uv0 * n); let h = hash2(id + floor(u.subject.w) * 1.7);
  let stuck = step(1.0 - (0.05 + 0.22 * smoothstep(0.15, 0.7, u.beat)) * force, h.x) * smoothstep(0.06, 0.2, u.beat);
  let s = (0.0020 + 0.012 * u.beat + 0.010 * u.onset.z) * force; let way = vec2f(s, s * 0.35 * (hash(vec2f(t, 2.0)) - 0.5));
  let a = shot(v, uv + way); let c = shot(v, uv); let b = shot(v, uv - way); var o = vec3f(a.r, c.g, b.b);
  if (stuck > 0.0) { let q = uv0 + (h - 0.5) * 0.10; let m = coming(q, 1.1); o = mix(o, mix(m, floor(m * 5.0 + 0.5) / 5.0, 0.6) * mix(vec3f(1.0), 0.6 + u.accent.rgb, 0.45), stuck); }
  let row = hash(vec2f(floor(uv0.y * 46.0), t)); o = mix(o, u.accent.rgb * (o.r + o.g + o.b) * 0.6, step(0.965 - 0.05 * u.beat, row));
  return o * (0.94 + 0.06 * sin(uv0.y * u.size.y * 1.5));
}
