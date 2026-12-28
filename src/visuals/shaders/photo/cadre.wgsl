// L'image dans un cadre qui respire ; ses échos s'élargissent, chacun un peu en retard.
fn effect(v: View) -> vec3f {
  let p = (v.uv - 0.5) * vec2f(ratio(), 1.0); let a = clamp(u.photo.x, 0.62, 2.1); let n = select(3, 6, u.shape.z > 0.7);
  let base = 0.29 * min(1.0, ratio() / a * 0.92); var c = far(v.uv) * (0.30 + 0.12 * u.level1.x); var best = -1; var q = vec2f(0.0); var half_ = vec2f(1.0); var d = 9.0; var shade = 1.0;
  for (var i = n - 1; i >= 0; i--) {
    let k = f32(i); let late = u.shape.w - k * 0.055; let hit = exp(-6.0 * max(late, 0.0)) * step(0.0, late);
    let s = vec2f(a, 1.0) * base * (pow(1.24, k) + 0.07 * u.level1.x * v.force + (0.10 + 0.02 * k) * hit * v.force);
    let o = rot(-0.018 * k * sin(u.time * 0.37 + k * 0.6) * v.force) * p; let near = box(o, s, 0.010);
    shade *= 1.0 - 0.55 * exp(-max(box(o - vec2f(0.0, 0.010), s, 0.010), 0.0) * 24.0);
    if (near < 0.75 * px()) {
      // Le bord se fond dans ce qui est dessous : la couleur est prise au fur et à mesure.
      if (near > -1.5 * px() && best >= 0) { c = echo(q, half_, best, d); }
      best = i; q = o; half_ = s; d = near; shade = 1.0;
    }
  }
  if (best < 0) { return c * shade; }
  return mix(c, echo(q, half_, best, d) * shade, covered(d));
}
fn echo(q: vec2f, half_: vec2f, i: i32, d: f32) -> vec3f {
  let cut = min(vec2f(half_.x / half_.y / u.photo.x, half_.y / half_.x * u.photo.x), vec2f(1.0)); let k = f32(i);
  let at = q / half_ * 0.5 * cut + 0.5; let c = textureSampleLevel(now, smp, at, lod(vec2f(textureDimensions(now)), cut.y * 0.5 / half_.y)).rgb;
  let b = band(0.55 + 0.4 * fract(atan2(q.y, q.x) / TAU + 1.0)); let rim = mix(tint(k / 5.0), vec3f(1.0), 0.35);
  return c * pow(0.80, k) * (1.0 + 0.08 * u.beat) + rim * exp(-abs(d) * u.size.y * 0.35) * (0.35 + 1.1 * b);
}
