// « Mur d'affiches » : la photo est collée en grand sur un mur couvert des autres images du dossier. La
// suivante est posée par-dessus, ou l'ancienne tombe d'abord.
const NOW = 5001.0;
fn sheet(q: vec2f, id: f32, f: f32) -> vec3f {
  if (id < 4000.0) { let e = abs(q - 0.5) * vec2f(0.70, 1.0) * 2.0; let c = tile(id, (q - 0.5) * vec2f(0.70, 1.0) * 1.05 + 0.5, 0.52); return mix(c, vec3f(0.92, 0.90, 0.85), step(0.95, max(e.x / 0.70 * 0.985, e.y))); }
  let on_ = id > 5000.5; let a = select(u.photo.y, u.photo.x, on_); let size = big(a); let rim = 0.014 / size; let z = (q - rim * 0.5) / (1.0 - rim); let k = 0.5 / size.y; var c: vec3f;
  if (on_) { c = textureSampleLevel(now, smp, z, lod(vec2f(textureDimensions(now)), k)).rgb; } else { c = textureSampleLevel(before, smp, z, lod(vec2f(textureDimensions(before)), k)).rgb; }
  let e = max(abs(z.x - 0.5), abs(z.y - 0.5)); return mix(c * 1.06, vec3f(0.95, 0.94, 0.90), smoothstep(0.4995, 0.5005, e));
}
// Demi-taille de la grande affiche : elle tient en entier à l'écran.
fn big(a: f32) -> vec2f { let y = min(0.455, ratio() * 0.485 / a); return vec2f(y * a, y); }
fn effect(v: View) -> vec3f {
  let p = vec2f(v.uv0.x - 0.5, 0.5 - v.uv0.y) * vec2f(ratio(), 1.0); let f = px(); let t = select(9.0, u.look.w * 2.2, u.look.w < 1.0 && u.drift.w > 5.5); let falls = fract(u.photo.w * 0.5) < 0.25; let sway = (u.photo.w - 4.0 * floor(u.photo.w * 0.25) - 1.5) * 0.008;
  var s = Sheet(vec2f(0.0), big(u.photo.x), sway, NOW, 50.0, 9.0, 0.0, 0.0, 0.8); var old = Sheet(vec2f(0.0), big(u.photo.y), -sway, 5000.0, 40.0, 9.0, 0.0, 0.0, 0.8); let start = select(0.05, 0.75, falls);
  if (t < 9.0) { s.laid = clamp((t - start) / 1.25, 0.0, 1.0); if (s.laid >= 1.0) { s.laid = 1.0 + t - start; } if (falls) { old.fall = max(t, 0.001); } } else if (u.look.z < 1.4 && u.eye.w < 0.5) { s.laid = 1.0 + u.look.z; }
  // Un coin se soulève aux coups de grosse caisse.
  s.lift = (0.030 + 0.050 * u.up.x * u.look.y) * smoothstep(1.5, 4.0, u.look.z); s.corner = fract(u.photo.w * 0.31) * 0.98 + 0.01; let light = 0.86 + 0.10 * u.beat + 0.10 * exp(-dot(p - vec2f(-0.2, 0.35), p - vec2f(-0.2, 0.35)));
  // Le mur ne se calcule que là où il se voit.
  let main_ = peek(p, s); let hidden = s.laid > 0.0 && main_.d < -f && main_.kind == 1; var c = vec3f(0.0); if (!hidden) { c = street(p); }
  if (t < 2.2 && !hidden) { let l = peek(p, old); c *= 1.0 - 0.5 * smoothstep(0.035, 0.0, l.d); c = mix(c, face_of(l, old, f) * light, covered(l.d)); }
  if (s.laid > 0.0) { let l = main_; c *= 1.0 - 0.5 * smoothstep(0.035, 0.0, l.d); c = mix(c, face_of(l, s, f) * light, covered(l.d)); } return c;
}
