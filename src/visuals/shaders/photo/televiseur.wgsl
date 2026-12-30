// « Vieux téléviseur » : la photo passe à la télé, sur un poste à tube qui grésille.
fn mood(ch: f32) -> vec3f { let a = textureSampleLevel(now, smp, vec2f(0.5), 16.0).rgb; let b = textureSampleLevel(before, smp, vec2f(0.5), 16.0).rgb; return (mix(b, a, relay()) * 1.1 + 0.10) * (0.72 + 0.25 * u.energy + 0.22 * u.beat); }
// Une photo en hauteur garde toute sa taille, entre deux bandes floues.
fn shown(t: texture_2d<f32>, a: f32, q: vec2f) -> vec3f {
  let zoom = 1.0 - 0.05 * min(u.look.z * 0.08, 1.0) - 0.012 * u.bass * u.look.y; if (a >= 0.95) { return cut_(t, a, q - 0.5, 1.333, heart(), zoom, 0.81); }
  let wide = a / 1.333; let x = (q.x - 0.5) / wide; let side = smoothstep(0.497, 0.503, abs(x)); let c = textureSampleLevel(t, smp, vec2f(x + 0.5, q.y), lod(vec2f(textureDimensions(t)), 1.2)).rgb; return mix(c, textureSampleLevel(t, smp, vec2f(q.x, q.y * 0.6 + 0.2), 6.0).rgb * 0.45, side);
}
fn signal(q: vec2f, ch: f32) -> vec3f { if (relay() < 0.5) { return shown(before, u.photo.y, q); } return shown(now, u.photo.x, q); }
fn pick(id: vec2f, h: vec2f, x: f32) -> Pick { return Pick(0.0, true, 0.0, 1.0); }
fn effect(v: View) -> vec3f {
  let p = vec2f(v.uv0.x - 0.5, 0.5 - v.uv0.y) * vec2f(ratio(), 1.0) * (1.0 - 0.006 * u.beat * u.look.y); let k = min(1.0, (ratio() - 0.10) / 1.32); let half_ = vec2f(0.540, 0.405) * k; let side = 0.130 * k; let e = p - vec2f(-side * 0.5, 0.012); let glow = mood(0.0) + 0.06; var c = parlor(p, e, half_, side, -half_.y * 1.115 + 0.004, glow) * 1.35; let s = bulge(e, half_); let d = tube(s, half_);
  // Le changement d'image est un changement de chaîne ; à l'arrivée, le poste s'allume.
  let r = relay(); let cut = max(1.0 - abs(r * 2.0 - 1.0), 0.0); if (d < 0.004) { c = mix(c, lit_tube(e, half_, v.uv0 * u.size, 0.0, rough() * 0.6, cut, select(clamp(u.look.z * 1.8, 0.0, 1.0), 1.0, r < 1.0 || u.look.z > 1.0), 0.8) * 1.55, covered(d)); }
  return c + glow * exp(-max(d, 0.0) * 9.0) * 0.05 * step(0.0, d);
}
