// « Traînées » : sur un coup, le sujet file. Une image étirée, puis des copies de lui le rattrapent et
// s'éteignent l'une après l'autre. Le sujet est posé sur deux images, le fond bouge à toutes.
fn effect(v: View) -> vec3f {
  let t = since(); let n = u.eye.x; let f = min(v.force, 1.3); let first = u.eye.w < 0.5; let h = hash2(vec2f(n, 5.0)); let own = u.subject.z > 0.5; let a = select(h.x * 0.8 - 0.4, 3.14159 + h.x * 0.8 - 0.4, h.y > 0.5); let way = vec2f(cos(a), sin(a) * 0.8) / vec2f(ratio(), 1.0);
  let hard = 0.65 + 0.35 * max(u.ahead.y, u.ahead.z); let long_ = 0.42 * hard * f; let pose = posed(2.0, t); let soon = slip(4.0 / CEL, 0.0, until());
  // Le fond glisse en continu, à l'opposé.
  let speed = select(exp(-t * 9.0), 0.0, first); var c = vec3f(0.0); let base = v.uv + way * (0.05 * exp(-t * 4.0) * select(1.0, 0.0, first) - 0.012 * soon) * f;
  if (speed > 0.02) { for (var i = 0; i < 9; i++) { c += shot(v, base + way * speed * long_ * 0.45 * (f32(i) / 8.0 - 0.5)); } c /= 9.0; } else { c = shot(v, base); }
  let at = place(v.uv, u.photo.x, v.zoom, v.shift); let here = select(smoothstep(0.35, 0.65, luma(shot(v, v.uv))), inside(contour(at)), own);
  if (!first) {
    let paint = mix(tint(0.85), hue(fract(n * 0.381 + 0.1)), 0.4); let back = select(paint, tint(0.15), i32(n) % 2 == 0); let k = pow(max(1.0 - pose / 0.75, 0.0), 1.6);
    // Copies : dix, de plus en plus pâles, qui rejoignent le sujet.
    if (k > 0.0) { for (var i = 10; i > 0; i--) { let j = f32(i); let uv = v.uv - way * long_ * k * (j / 10.0); let g = place(uv, u.photo.x, v.zoom, v.shift); let mask = select(smoothstep(0.42, 0.62, luma(shot(v, uv))), inside(contour(g)), own); if (mask <= 0.0) { continue; } let o = pow(0.80, j) * min(k * 2.2, 1.0) * 0.95; let col = mix(shot(v, uv), mix(paint, back, j / 10.0) * (0.35 + 1.0 * luma(shot(v, uv))), 0.45 + 0.45 * j / 10.0); c = mix(c, col, mask * o); } }
    // L'image étirée : une seule, pleine et vive.
    if (t < 1.5 / CEL) { var best = 0.0; var hue_ = vec3f(0.0); for (var i = 0; i < 18; i++) { let uv = v.uv - way * long_ * (f32(i) + 0.5 * hash(v.uv0 * u.size * 0.5)) / 18.0; let g = place(uv, u.photo.x, v.zoom, v.shift); let mask = select(step(0.55, luma(shot(v, uv))), inside(contour(g)), own); if (mask > 0.0) { hue_ += shot(v, uv) * mask; best += mask; } } if (best > 0.0) { let q = hue_ / best; let vivid = clamp(luma(q) + (q - luma(q)) * 1.35, vec3f(0.0), vec3f(1.0)) * 1.12; c = mix(c, vivid, min(best * 0.5, 1.0)); } }
    // Traits au pinceau sec dans le sillage.
    let q = rot(-atan2(-way.y, way.x * ratio())) * (vec2f(v.uv.x - 0.5, 0.5 - v.uv.y) * vec2f(ratio(), 1.0)); let s = streaks(vec2f(0.55 + q.x * 0.55 + t * 0.7, q.y + 0.5), 13.0, n + floor(pose * 8.0), 0.30); c = mix(c, mix(paint, vec3f(1.0), 0.65), s * smoothstep(0.42, 0.05, t) * 0.60 * f * (1.0 - 0.85 * here));
  }
  // Le sujet repasse devant ses copies.
  let lead = vec2f(0.0, 0.012 * u.beat * f); return mix(c, shot(v, v.uv + lead * here), here * smoothstep(0.02, 0.10, t));
}
