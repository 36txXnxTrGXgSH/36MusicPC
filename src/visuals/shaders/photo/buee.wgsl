// Un miroir couvert de buée que personne n'essuie : l'image se devine derrière, les gouttes la
// montrent à l'envers et la vapeur respire avec les graves.
fn effect(v: View) -> vec3f {
  let p = v.uv * vec2f(ratio(), 1.0); var w = Wet(vec2f(0.0), 0.0, 0.0, 0.0); beads(p, 15.0, 0.42, 1.0, &w); if (w.cover <= 0.0) { beads(p, 34.0, 0.50, 2.0, &w); } if (w.cover <= 0.0) { beads(p, 72.0, 0.45, 3.0, &w); } runs(p, 8.0, 4.0, 0.45, &w);
  return behind(v.uv, w, veil(p) + 0.25 * swell(), w.trail * 0.30, 0.0, p);
}
