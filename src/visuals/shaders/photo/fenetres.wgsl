// Des fenêtres flottantes : détails de l'image et autres images, qui se replacent en mesure.
const SHOWN: i32 = 7;
fn pose(i: f32, k: f32) -> vec4f {
  let h = hash2(vec2f(i * 3.0 + u.photo.w, k)); let g = hash2(vec2f(i * 5.0 + 1.0, k + u.photo.w * 2.0));
  // Une fenêtre par colonne : elles se chevauchent sans se cacher.
  let x = (fract((i * 3.0 + 0.5) / f32(SHOWN)) - 0.5) * 0.78 * ratio() + (h.x - 0.5) * 0.14;
  let tall = 0.17 + 0.10 * g.x; return vec4f(x, (fract(i * 0.382 + 0.13 + 0.25 * h.y) - 0.5) * 0.60, tall * mix(0.9, 1.45, g.y), tall);
}
fn content(v: View, i: i32, q: vec2f, half_: vec2f, k: f32) -> vec3f {
  let h = hash2(vec2f(f32(i) * 7.0, k + 11.0));
  if (i % 2 == 0) { let zoom = 1.6 + 1.2 * h.x; return shot(v, (h - 0.5) * 0.7 + 0.5 + q / vec2f(ratio(), 1.0) / zoom); }
  let big = max(half_.x, half_.y); return tile(floor(h.x * 16.0), q / big * 0.5 + 0.5, big * 2.0);
}
fn effect(v: View) -> vec3f {
  let p = (v.uv - 0.5) * vec2f(ratio(), 1.0); let k = notch(4.0); let a = floor(k); let e = k - a; let shown = a + step(0.5, e);
  let count = select(5, SHOWN, u.shape.z > 0.7);
  var c = far(v.uv) * (0.34 + 0.16 * u.level1.x); var top = -1; var below = -1; var d = 9.0; var q = vec2f(0.0); var half_ = vec2f(1.0);
  var q2 = vec2f(0.0); var half2 = vec2f(1.0); var shade = 1.0; var shade2 = 1.0;
  for (var i = 0; i < count; i++) {
    var w = pose(f32(i), a); if (e > 0.0) { w = mix(w, pose(f32(i), a + 1.0), e); } let b = band((f32(i) + 0.5) / 7.5);
    let s = w.zw * (1.0 + 0.16 * b * b * v.force + 0.05 * u.beat) * (1.0 - 0.25 * sin(e * 3.14159));
    let o = p - w.xy - vec2f(0.0, 0.012 * sin(u.time * 0.7 + f32(i) * 2.0)); let near = box(o, s, 0.012);
    shade *= 1.0 - 0.45 * exp(-max(box(o - vec2f(0.0, 0.012), s, 0.012), 0.0) * 22.0);
    if (near < 0.75 * px()) { below = top; q2 = q; half2 = half_; shade2 = shade; top = i; q = o; half_ = s; d = near; shade = 1.0; }
  }
  if (top < 0) { return c * shade; }
  let edge = covered(d); c *= shade2;
  if (edge < 1.0 && below >= 0) { c = content(v, below, q2, half2, shown) * shade2; }
  let k2 = tint(f32(top) / 6.0); let inner = content(v, top, q, half_, shown) * shade * (0.95 + 0.15 * u.beat);
  return mix(c, inner + mix(k2, vec3f(1.0), 0.5) * exp(d * u.size.y * 0.45) * 0.8, edge);
}
