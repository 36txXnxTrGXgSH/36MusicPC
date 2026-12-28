// Une main de cartes. À chaque événement, la vue saute à une autre carte, qui sort du jeu et grossit.
fn who(n: f32) -> i32 { return i32(3.0 + n * 3.0) % 7; }
fn face(i: i32, q: vec2f, d: f32, lit: f32, tall: f32) -> vec3f {
  let k = f32(i); var pic: vec3f;
  if (i == 3) { pic = crop(q / vec2f(0.392, 0.56), 0.70, heart(), 1.0, tall); }
  else { pic = tile(floor(hash(vec2f(k, floor(u.photo.w / 3.0))) * 16.0), q / 0.56 + 0.5, tall); }
  // Reflet qui balaie la carte choisie.
  let gleam = exp(-pow((q.x + q.y * 0.6 + 0.55 - since() * 1.9) * 7.0, 2.0)) * lit * 0.35;
  let paper = smoothstep(-0.0085 - px(), -0.0085 + px(), d); let shade = mix(0.62 + 0.30 * band((k + 0.5) / 7.0), 1.04 + 0.08 * u.beat, lit);
  return mix(pic * shade + gleam, vec3f(0.92, 0.91, 0.88) * mix(0.62, 1.0, lit), paper) + tint(k / 6.0) * exp(-abs(d + 0.0085) * 420.0) * (0.25 + 0.5 * lit);
}
fn effect(v: View) -> vec3f {
  let t = since(); let n = u.eye.w; let new_ = who(n); let old = who(n + 6.0); let first = n < 0.5;
  // Départ net, léger dépassement, puis la vue avance encore doucement.
  let e = select(1.0 - exp(-t * 9.0) * cos(t * 11.0), 1.0, first); let was = select(1.0 - slip(0.0, 0.30, t), 0.0, first);
  let open = 0.135 + (0.035 * u.energy + 0.020 * u.beat) * v.force; let a0 = (f32(old) - 3.0) * open; let a1 = (f32(new_) - 3.0) * open; let a = mix(a0, a1, e);
  let base = min(1.25, ratio() * 0.80); let far_ = select(0.20 * sin(3.14159 * slip(0.0, 0.42, t)), 0.0, first);
  let near = 1.10 - far_ + 0.022 * min(t, 4.0) + 0.035 * u.beat * v.force; let zoom = base * near;
  let tilt = a * 0.62 + 0.035 * sin(u.time * 0.6) + 0.03 * (hash(vec2f(u.eye.x, 7.0)) - 0.5);
  let eye = vec2f(0.0, 0.86) + rot(a) * vec2f(0.0, -1.025); let p = rot(tilt) * (centre(v.uv) / zoom) + eye; let turn0 = p - vec2f(0.0, 0.86);
  var top = -1; var below = -1; var q = vec2f(0.0); var q2 = q; var d = 9.0; var d2 = 9.0; var shade = 1.0; var dim = 1.0; let fine = px() / zoom;
  // De la carte du dessus vers le fond : celle qui sort, celle qui rentre, puis la main, de droite à
  // gauche. `dim` : ombres des cartes déjà passées.
  for (var j = 8; j >= 0; j--) {
    var i = j; if (j == 7) { i = old; } if (j == 8) { i = new_; } let up = select(select(0.0, was, i == old), e, i == new_);
    if ((j < 7 && (i == new_ || (i == old && was > 0.35))) || (j == 7 && was <= 0.35)) { continue; }
    let x = (f32(i) - 3.0) * open + select(0.0, sign(f32(i - new_)) * 0.055 * e, i != new_); let grow = 1.0 + 0.13 * up;
    let o = (rot(-x) * turn0 + vec2f(0.0, 0.86 + 0.045 * band((f32(i) + 0.5) / 7.0) * v.force + 0.155 * up)) / grow; let gap = box(o, vec2f(0.20, 0.284), 0.014) * grow;
    let hit_ = gap < 0.75 * fine; if (hit_ && top >= 0) { below = i; q2 = o; d2 = gap; break; }
    if (hit_) { top = i; q = o; d = gap; shade = dim; dim = 1.0; if (gap * zoom < -0.5 * px()) { break; } }
    dim *= 1.0 - (0.42 + 0.2 * up) * exp(-max(box(o - vec2f(0.0, 0.012 + 0.02 * up), vec2f(0.20, 0.284), 0.014), 0.0) * mix(26.0, 14.0, up));
  }
  let tall = 0.56 * zoom; var c = vec3f(0.0); let edge = covered(d * zoom);
  if (below >= 0) { c = face(below, q2, d2, select(0.0, e, below == new_), tall) * dim; }
  else if (edge < 1.0) { c = (far(v.uv + vec2f(a * 0.10, 0.0)) * (0.30 + 0.15 * u.level1.x) + tint(0.4) * exp(-abs(length(turn0) - 1.0) * 6.0) * (0.06 + 0.16 * u.bass)) * dim; }
  if (top < 0) { return c; }
  return mix(c, face(top, q, d, select(select(0.0, was, top == old), clamp(e, 0.0, 1.0), top == new_), tall) * shade, edge);
}
