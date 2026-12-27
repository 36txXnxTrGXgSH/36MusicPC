// Grille : des milliers de blocs posés en une fois, dont la hauteur raconte les deux dernières secondes.
fn sky(d: vec3f) -> vec3f {
  let up = d.y; let fog = fbm(d.xz * 1.9 + vec2f(d.y * 2.0, -d.y) + u.time * 0.03); var c = mix(u.back.rgb * 0.30, u.second.rgb * 0.10, fog); c += mix(u.second.rgb, u.accent.rgb, 0.5 + 0.5 * d.x) * exp(-abs(up) * 7.0) * (0.10 + 0.22 * u.level1.x);
  let lamp = smoothstep(0.93, 0.99, dot(d, normalize(vec3f(0.4, 0.75, 0.3)))) + smoothstep(0.95, 0.99, dot(d, normalize(vec3f(-0.6, 0.5, -0.5)))); return c + mix(u.accent.rgb, vec3f(1.0), 0.6) * lamp * 1.1;
}
// Au centre de l'arène, la piste garde les ondes des derniers instants.
fn behind(d: vec3f) -> vec3f {
  var c = sky(d); if (variant() != 2 || d.y > -0.01) { return c; } let p = u.eye.xz - d.xz * u.eye.y / d.y; let r = length(p / vec2f(1.15, 1.0)); if (r > 12.0) { return c; }
  let a = abs(atan2(p.y, p.x)) / 3.14159; let h = past((11.0 - r) * 5.0, 0.05 + 0.4 * a); let line = smoothstep(0.10, 0.0, abs(fract(r * 1.5) - 0.5) - 0.02); return c * 0.5 + vivid(r / 11.0) * h * h * (0.10 + 0.9 * line) + u.accent.rgb * exp(-r * 0.9) * (0.15 + 0.8 * u.beat);
}
@compute @workgroup_size(16, 8) fn advance(@builtin(global_invocation_id) g: vec3u) { keep(g); }

@vertex fn vs3(@builtin(vertex_index) i: u32, @builtin(instance_index) k: u32) -> Point {
  let v = variant(); var at = vec3f(0.0); var size = vec3f(1.0); var level = 0.0; var hue_ = 0.0; var turn = 0.0; let n = 96u;
  if (i >= 18u) { return nothing(); }
  if (v == 1) {
    // Une nappe : les notes en largeur, le temps en profondeur.
    let x = f32(k % n) / f32(n - 1u); let z = f32(k / n); if (z >= 100.0) { return nothing(); } let e = 1.0 - abs(x * 2.0 - 1.0); level = past(z * 1.25, 1.0 - e) * exp(-z * 0.006); hue_ = 1.0 - e;
    at = vec3f((x - 0.5) * 44.0, 1.2 * sin(x * 7.0 + u.time * 0.5) * sin(z * 0.06 - u.time * 0.4), 16.0 - z * 0.46); size = vec3f(0.36, 0.12 + 7.5 * level * level, 0.36);
  } else if (v == 2) {
    // Des gradins en cercle : chaque étage répond un peu plus tard que le précédent.
    let tier = f32(k / 180u); if (tier >= 26.0) { return nothing(); } let a = f32(k % 180u) / 180.0 * TAU; let s_ = a / TAU * 2.0; let e = abs(fract(s_) * 2.0 - 1.0); level = past(tier * 3.2, 0.02 + 0.9 * e); hue_ = tier / 26.0;
    let r = 11.0 + tier * 0.85; at = vec3f(cos(a) * r * 1.15, tier * tier * 0.030 + tier * 0.18, sin(a) * r); turn = a; let w = r * TAU / 180.0 * 0.78; size = vec3f(0.62, 0.25 + 4.2 * level * level, w);
  } else {
    // Une plaine : l'onde part du centre et s'éloigne.
    let c = vec2f(f32(k % n), f32(k / n)) - 47.5; if (k >= n * n) { return nothing(); } let r = length(c); let a = abs(atan2(c.y, c.x)) / 3.14159; level = past(r * 1.55, 0.03 + 0.85 * a) * exp(-r * 0.012) * smoothstep(47.0, 40.0, r); hue_ = clamp(r / 46.0, 0.0, 1.0); if (r > 47.0) { return nothing(); }
    at = vec3f(c.x * 0.5, 0.0, c.y * 0.5); size = vec3f(0.40, 0.10 + 6.5 * level * level + 0.8 * u.bass * exp(-r * 0.25), 0.40);
  }
  let to = rot(-turn) * (u.eye.xz - at.xz); let s = faced(i, vec3f(to.x, u.eye.y - at.y - size.y * 0.5, to.y));
  let q = rot(turn) * vec2f(s.p.x * size.x, s.p.z * size.z); let m = rot(turn) * s.n.xz; let p = at + vec3f(q.x, s.p.y * size.y, q.y);
  return point(p, vec3f(m.x, s.n.y, m.y), s.uv, vec4f(level, hue_, size.y, abs(s.n.y)), vec4f(s.p.y, 0.0, 0.0, 0.0));
}
@fragment fn fs3(in: Point) -> @location(0) vec4f {
  let l = normalize(vec3f(0.4, 0.75, 0.3)); let level = in.tone.x; let col = vivid(1.0 - in.tone.y); let glow = smoothstep(0.22, 0.95, level); let e = 0.5 - max(abs(in.uv.x), abs(in.uv.y)); let bevel = 1.0 - smoothstep(0.0, 0.09, e);
  var c = matter(in.at, normalize(in.n), mix(u.back.rgb * 0.8 + 0.02, col * 0.55, 0.25 + 0.6 * level), 0.35, 0.32, l, vec3f(2.6)); c *= 0.35 + 0.65 * in.mix_.x;
  c += col * glow * (select(0.55 * pow(in.mix_.x, 3.0), 1.5, in.tone.w > 0.5) + bevel * 0.5); return vec4f(mist(c, in.at, 0.016), 1.0);
}
