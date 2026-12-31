// Une main de cartes. À chaque événement, la vue va à une autre carte, qui sort du jeu et grossit. Entre
// deux, aucune carte ne bouge : seul le halo de la carte mise en avant suit la musique.
fn who(n: f32) -> i32 { return i32(3.0 + n * 3.0) % 7; }
const CARD: vec2f = vec2f(0.20, 0.284);
const PIVOT: vec2f = vec2f(0.0, 0.86);
const OPEN: f32 = 0.150;
fn face(i: i32, q: vec2f, d: f32, lit: f32, tall: f32) -> vec3f {
  let k = f32(i); var pic: vec3f;
  if (i == 3) { pic = crop(q / vec2f(0.392, 0.56), 0.70, heart(), 1.0, tall); }
  else { pic = tile(floor(hash(vec2f(k, floor(u.photo.w / 3.0))) * 16.0), q / 0.56 + 0.5, tall); }
  // Reflet qui balaie la carte choisie, une fois, à son arrivée.
  let gleam = exp(-pow((q.x + q.y * 0.6 + 0.55 - since() * 1.9) * 7.0, 2.0)) * lit * 0.35;
  let paper = smoothstep(-0.0085 - px(), -0.0085 + px(), d);
  return mix(pic * mix(0.70, 1.04, lit) + gleam, vec3f(0.92, 0.91, 0.88) * mix(0.62, 1.0, lit), paper) + tint(k / 6.0) * exp(-abs(d + 0.0085) * 420.0) * (0.25 + 0.5 * lit);
}
// Place d'une carte sortie de `up`, vue depuis le pivot de la main ; `x` : son angle.
fn held_card(turn0: vec2f, x: f32, up: f32) -> vec2f { return (rot(-x) * turn0 + PIVOT + vec2f(0.0, 0.155 * up)) / (1.0 + 0.13 * up); }
// Halo : une lueur au bord, des flammes que le spectre allonge, une onde à chaque frappe.
fn halo(q: vec2f, up: f32) -> vec3f {
  let d = max(box(q, CARD, 0.014) * (1.0 + 0.13 * up), 0.0); if (d > 0.42 || up < 0.01) { return vec3f(0.0); }
  let a = atan2(q.x, -q.y) / TAU + 0.5; let v = loopband(a); let near = 0.5 + 0.5 * sin(a * TAU * 3.0 + u.time * 0.7) * sin(a * TAU * 2.0 - u.time * 0.45);
  let force = u.look.y; let reach = 0.016 + (0.030 * u.level1.x + 0.052 * v * v + 0.030 * u.beat) * force * (0.7 + 0.6 * near);
  let glow = exp(-d / reach) * (0.55 + 0.55 * u.level1.x + 0.45 * u.beat * force) + 0.20 * exp(-d * 9.0) * (0.35 + u.level1.x);
  let r = u.shape.w * 0.55; let wave_ = exp(-pow((d - r) * mix(70.0, 26.0, min(r * 4.0, 1.0)), 2.0)) * exp(-u.shape.w * 4.6) * 0.55 * force;
  let c = mix(tint(0.5 + 0.5 * sin(a * TAU + u.time * 0.4)), vec3f(1.0), 0.55 * exp(-d * 90.0));
  return c * (glow + wave_) * up;
}
fn effect(v: View) -> vec3f {
  let t = since(); let n = u.eye.w; let new_ = who(n); let old = who(n + 6.0); let first = n < 0.5;
  // Départ net, arrivée douce, sans dépassement.
  let e = select(1.0 - pow(1.0 - clamp(t / 0.62, 0.0, 1.0), 4.0), 1.0, first); let was = select(1.0 - slip(0.0, 0.30, t), 0.0, first);
  let a = mix((f32(old) - 3.0) * OPEN, (f32(new_) - 3.0) * OPEN, e);
  let far_ = select(0.20 * sin(3.14159 * slip(0.0, 0.42, t)), 0.0, first); let zoom = min(1.25, ratio() * 0.80) * (1.10 - far_);
  let eye = PIVOT + rot(a) * vec2f(0.0, -1.025); let p = rot(a * 0.62 + 0.03 * (hash(vec2f(u.eye.x, 7.0)) - 0.5) * e) * (centre(v.uv) / zoom) + eye; let turn0 = p - PIVOT;
  var top = -1; var below = -1; var q = vec2f(0.0); var q2 = q; var d = 9.0; var d2 = 9.0; var shade = 1.0; var dim = 1.0; let fine = px() / zoom;
  // De la carte du dessus vers le fond : celle qui sort, celle qui rentre, puis la main, de droite à
  // gauche. `dim` : ombres des cartes déjà passées.
  for (var j = 8; j >= 0; j--) {
    var i = j; if (j == 7) { i = old; } if (j == 8) { i = new_; } let up = select(select(0.0, was, i == old), e, i == new_);
    if ((j < 7 && (i == new_ || (i == old && was > 0.35))) || (j == 7 && was <= 0.35)) { continue; }
    let x = (f32(i) - 3.0) * OPEN + select(0.0, sign(f32(i - new_)) * 0.055 * e, i != new_); let grow = 1.0 + 0.13 * up;
    let o = held_card(turn0, x, up); let gap = box(o, CARD, 0.014) * grow;
    let hit_ = gap < 0.75 * fine; if (hit_ && top >= 0) { below = i; q2 = o; d2 = gap; break; }
    if (hit_) { top = i; q = o; d = gap; shade = dim; dim = 1.0; if (gap * zoom < -0.5 * px()) { break; } }
    dim *= 1.0 - (0.42 + 0.2 * up) * exp(-max(box(o - vec2f(0.0, 0.012 + 0.02 * up), CARD, 0.014), 0.0) * mix(26.0, 14.0, up));
  }
  let tall = 0.56 * zoom; var c = vec3f(0.0); let edge = covered(d * zoom);
  if (below >= 0) { c = face(below, q2, d2, select(0.0, e, below == new_), tall) * dim; }
  else if (edge < 1.0) { c = (far(v.uv + vec2f(a * 0.10, 0.0)) * 0.36 + tint(0.4) * exp(-abs(length(turn0) - 1.0) * 6.0) * 0.12) * dim; }
  if (top >= 0) { c = mix(c, face(top, q, d, select(select(0.0, was, top == old), e, top == new_), tall) * shade, edge); }
  // Le halo éclaire tout ce qui entoure la carte, jamais la carte elle-même.
  var light = halo(held_card(turn0, (f32(new_) - 3.0) * OPEN, e), e) * select(1.0, 1.0 - edge, top == new_);
  if (was > 0.01) { light += halo(held_card(turn0, (f32(old) - 3.0) * OPEN - sign(f32(new_ - old)) * 0.055 * e, was), was) * 0.6 * select(1.0, 1.0 - edge, top == new_ || top == old); }
  return 1.0 - (1.0 - min(c, vec3f(1.0))) * exp(-light);
}
