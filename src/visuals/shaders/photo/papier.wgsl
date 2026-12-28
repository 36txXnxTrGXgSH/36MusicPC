// Une page d'album : du papier épais, l'image collée dessus. Commun à la page tournée et à la page
// déchirée. `p` se mesure en hauteurs d'écran depuis le coin haut gauche.
fn paper(p: vec2f) -> vec3f {
  let fibre = noise(p * vec2f(420.0, 90.0)) * 0.5 + noise(p * vec2f(110.0, 380.0) + 7.0) * 0.5; return vec3f(0.875, 0.850, 0.790) * (0.94 + 0.09 * fibre + 0.05 * (noise(p * 6.0) - 0.5));
}
const EDGE = 0.026;
fn sheet(t: texture_2d<f32>, a: f32, p: vec2f) -> vec3f {
  let r = ratio(); var half_ = vec2f(r * 0.5 - EDGE, 0.5 - EDGE); let full = half_.x / half_.y; half_.x = min(half_.x, half_.y * select(9.0, a, a < full * 0.72)); half_.y = min(half_.y, half_.x / select(0.01, a, a > full * 1.45));
  let o = p - vec2f(r * 0.5, 0.5); let d = box(o, half_, 0.003); let beat_ = 1.0 - (0.028 * u.up.x + 0.018 * u.bass) * u.look.y;
  if (d > 0.012) { return paper(p); }
  let c = cut_(t, a, o / half_ * 0.5, half_.x / half_.y, vec2f(0.5), beat_, half_.y * 2.0); return mix(paper(p) * (1.0 - 0.30 * exp(-max(d, 0.0) * 420.0)), c, covered(d));
}
// La page du dessus pendant le changement : l'écran d'avant, ou la page d'avant.
fn old_sheet(p: vec2f) -> vec3f {
  if (u.ground.w > 0.5) { let q = p / vec2f(ratio(), 1.0); return textureSampleLevel(before, smp, q, 0.0).rgb / vignette(q, 0.35); } return sheet(before, u.photo.y, p);
}
// Celle du dessous : la suivante, qui se développe si elle vient d'arriver.
fn next_sheet(p: vec2f) -> vec3f {
  let c = sheet(after, u.ground.x, p); if (u.ground.z >= 1.0) { return c; } return mix(paper(p) * 0.8, c, u.ground.z);
}
fn on_page(p: vec2f) -> f32 { let r = ratio(); let d = max(abs(p.x - r * 0.5) - r * 0.5, abs(p.y - 0.5) - 0.5); return covered(d); }
// Lumière de la lampe sur le papier : un reflet qui passe, le creux de la reliure à gauche.
fn lamp(p: vec2f) -> f32 { let r = ratio(); let g = p.x + 0.35 * p.y - r * (0.5 + 0.62 * sin(u.time * 0.23)); return 1.0 + (0.07 + 0.10 * u.beat) * exp(-g * g * 9.0) - 0.34 * exp(-p.x * 11.0) - 0.05 * exp(-abs(p.x - 0.13) * 30.0); }
