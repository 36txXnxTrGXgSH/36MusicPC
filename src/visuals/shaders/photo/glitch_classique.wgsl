// Glitch d'origine : l'image se déchire en bandes, avec des lignes de couleur.
fn effect(old: View) -> vec3f {
  let v = view(old.uv0, glitch(old.uv0, clamp(u.beat * 0.9 * old.force, 0.0, 1.0)));
  let uv0 = v.uv0; let uv = v.uv; let at = v.at; let zoom = v.zoom; let shift = v.shift; let force = v.force;
  let s = (0.0025 + 0.012 * u.beat) * force; let a = at_now(place(uv + vec2f(s, 0.0), u.photo.x, zoom, shift), uv); let c = at_now(at, uv); let b = at_now(place(uv - vec2f(s, 0.0), u.photo.x, zoom, shift), uv);
  var o = vec3f(a.r, c.g, b.b); let h = hash(vec2f(floor(uv0.y * 46.0), floor(u.time * 9.0)));
  o = mix(o, u.accent.rgb * (o.r + o.g + o.b) * 0.6, step(0.965 - 0.05 * u.beat, h)); return o * (0.94 + 0.06 * sin(uv0.y * u.size.y * 1.5));
}
