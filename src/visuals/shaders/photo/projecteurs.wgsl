// « Projecteurs » : l'image est cachée dans le noir. Trois projecteurs la fouillent, chacun sur sa bande :
// où ils se croisent, leur lumière s'ajoute. Au silence, ils s'éteignent.
fn effect(v: View) -> vec3f {
  let f = v.force; let p = vec2f(v.uv.x - 0.5, 0.5 - v.uv.y) * vec2f(ratio(), 1.0); let c = scene_(v); let wide = ratio() * 0.5; let awake = smoothstep(0.02, 0.10, u.energy + u.bass * 0.5); let first = slip(0.0, 0.8, u.look.z); let dark = 1.0 - turn_off();
  let own = (heart() - 0.5) * vec2f(1.0, -1.0) * vec2f(min(u.photo.x, ratio()), 1.0); var light = vec3f(0.0); var air_ = vec3f(0.0);
  for (var i = 0; i < 3; i++) {
    let k = f32(i); let level = select(select(u.level1.z, u.level1.y, i == 1), u.level1.x, i == 0); let col = mix(select(select(tint(0.05), tint(0.5), i == 1), vec3f(1.0, 0.95, 0.86), i == 0), vec3f(1.0), 0.42);
    // Le premier va d'un temps à l'autre et revient sur le sujet ; les deux autres se promènent.
    var at = select(stroll(u.time * (0.42 + 0.10 * k), k + u.photo.w), hop(1.0, 2.0) * 0.72, i == 0) * vec2f(wide, 0.5) * 0.80; if (i == 0) { at = mix(at, own, select(0.0, 0.85, i32(u.subject.w / 2.0) % 3 == 0)); }
    at += (vec2f(noise(vec2f(u.time * 17.0, k)), noise(vec2f(u.time * 19.0, k + 9.0))) - 0.5) * 0.020 * u.bass * f; let r = (0.135 + 0.10 * level * f + select(0.02, 0.065 * u.beat, i == 0)) * mix(1.0, 1.35, u.ahead.y);
    let from_ = vec2f((k - 1.0) * wide * 0.78, 0.62); let way = normalize(at - from_); let q = p - at; let e = length(vec2f(dot(q, way) * 0.80, q.x * way.y - q.y * way.x)) - r; let s = spot(e, 0.050); let on_ = (0.55 + 0.75 * level * f) * awake * first * dark;
    light += col * (s.x * 1.15 + s.y) * on_; air_ += col * beam(p, from_, at, 0.012, r * 0.95) * (0.075 + 0.10 * level) * on_ * (0.75 + 0.5 * noise(p * 5.0 - u.time * 0.15)) * (1.0 - s.x * 0.8) + col * motes(p + k, 16.0) * beam(p, from_, at, 0.012, r * 0.95) * 0.5 * on_;
  }
  return lit(c, light) + dim(c, 0.055 + 0.03 * u.beat * f) + air_;
}
