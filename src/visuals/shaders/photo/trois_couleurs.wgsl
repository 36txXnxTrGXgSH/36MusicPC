// « Trois couleurs » : un projecteur rouge, un vert et un bleu. Chacun ne montre que sa part de l'image ;
// ses vraies couleurs n'apparaissent que là où les trois se croisent.
fn effect(v: View) -> vec3f {
  let f = v.force; let p = vec2f(v.uv.x - 0.5, 0.5 - v.uv.y) * vec2f(ratio(), 1.0); let c = scene_(v); let dark = 1.0 - turn_off(); let own = (heart() - 0.5) * vec2f(1.0, -1.0) * vec2f(min(u.photo.x, ratio()), 1.0) * 0.8;
  // Ils tournent l'un autour de l'autre et se rejoignent quand la musique est pleine.
  let gather = smoothstep(0.9, 2.0, u.level1.w) * smoothstep(3.0, 2.3, u.level1.w); let far_ = mix(0.235, 0.10, max(gather, u.beat * 0.45 * f)); let turn_ = u.time * 0.35 + 0.8 * notch(4.0); var light = vec3f(0.0); var rim = vec3f(0.0);
  for (var i = 0; i < 3; i++) {
    let k = f32(i); let level = select(select(u.level1.z, u.level1.y, i == 1), u.level1.x, i == 0); let a = turn_ + k * TAU / 3.0; let at = own * 0.7 + vec2f(cos(a) * 1.35, sin(a)) * far_; let r = 0.275 + 0.10 * level * f + 0.03 * u.beat; let d = length(p - at) - r; let s = spot(d, 0.018); let col = vec3f(f32(i == 0), f32(i == 1), f32(i == 2));
    light += col * (s.x * (1.05 + 0.35 * level) + s.y * 0.55); rim += mix(col, vec3f(1.0), 0.15) * exp(-abs(d) * 90.0) * (0.10 + 0.22 * level);
  }
  // Une image sans rouge resterait noire sous le rouge : sa clarté prend un peu la couleur du projecteur.
  let l = luma(c); let o = mix(c, vec3f(l), 0.30); return lit(o * 1.12, light * dark) + rim * dark * 0.8 + light * 0.030 * dark + dim(c, 0.030);
}
