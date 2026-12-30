// « Mur de téléviseurs » : la photo occupe tout le mur, puis chaque poste reprend une image du dossier.
fn mood(ch: f32) -> vec3f { if (ch < 0.0) { return textureSampleLevel(now, smp, vec2f(0.5), 16.0).rgb; } return tile(ch, vec2f(0.5), 0.0006) + 0.05; }
fn signal(q: vec2f, ch: f32) -> vec3f {
  if (ch >= 0.0) { return tile(ch, (q - 0.5) * vec2f(1.0, 0.75) + 0.5, 0.27); }
  let uv = vec2f((q.x - 0.5) * 1.333 / ratio(), q.y - 0.5) + 0.5; let zoom = 1.02 + 0.015 * u.bass * u.look.y; if (relay() < 0.5) { return whole(before, u.photo.y, (uv - 0.5) / zoom + 0.5, 0.0); } return whole(now, u.photo.x, (uv - 0.5) / zoom + 0.5, 0.0);
}
fn pick(id: vec2f, h: vec2f, x: f32) -> Pick {
  let n = u.eye.x; let e = relay(); let ripple = since() * 2.6 - length(id * vec2f(0.55, 0.8)); let wave_ = clamp(1.0 - abs(ripple) * 1.7, 0.0, 1.0) * step(since(), 2.2); let own = floor(h.x * 16.0) + n * 3.0 + id.x * 5.0 + id.y * 7.0; let swap = max(1.0 - abs(e * 2.0 - 1.0), 0.0);
  // La photo d'abord ; ensuite, une fois sur trois, elle laisse la place, sauf au milieu.
  let kind = i32(n) % 3; let free = u.eye.w > 0.5 && e >= 1.0; let heart_ = max(abs(id.x), abs(id.y)) < 0.5;
  if (free && kind == 1 && ripple > 0.0) { return Pick(abs(own), false, wave_, 1.4); }
  if (free && kind == 2 && (i32(id.x) + i32(id.y) + i32(floor(u.subject.w * 0.5))) % 2 != 0 && !heart_) { return Pick(abs(own), false, 0.0, 1.4); }
  return Pick(-1.0, true, max(swap, wave_ * 0.6), 1.45);
}
fn effect(v: View) -> vec3f { return rack(vec2f(v.uv0.x - 0.5, 0.5 - v.uv0.y) * vec2f(ratio(), 1.0), v.uv0 * u.size); }
