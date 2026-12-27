fn effect(v: View) -> vec3f {
  let uv = v.uv; let col = v.col; let zoom = v.zoom; let shift = v.shift; let force = v.force;
  // Le fond recule, le sujet avance : la profondeur vient du décalage.
  let sway = vec2f(sin(u.time * 0.43), cos(u.time * 0.31)) * 0.013 * force; let far = place(uv, u.photo.x, zoom + 0.05, shift - sway);
  let near = place(uv, u.photo.x, zoom + 0.09 + 0.05 * u.beat * force, shift + sway * 1.2); let fn_ = contour(near); let mn = inside(fn_);
  var c = mix(at_now(far, uv), blurry(uv, 2.5), 0.25 * u.subject.z) * mix(1.0, 0.72, u.subject.z);
  c *= 1.0 - 0.45 * u.subject.z * exp(-max(contour(place(uv - vec2f(0.012, 0.018), u.photo.x, zoom + 0.09, shift + sway)).x, 0.0) * 45.0);
  let ray = pow(max(noise(vec2f(atan2(uv.y + 0.25, uv.x - 0.7) * 9.0, u.time * 0.15)), 0.0), 2.0) * (1.0 - uv.y); c += tint(0.7) * ray * (0.18 + 0.35 * u.bass);
  return mix(c, at_now(near, uv) + col * exp(fn_.x * 60.0) * 0.20, mn);
}
