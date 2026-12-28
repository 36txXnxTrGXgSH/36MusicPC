// Un manège d'images sur un sol poli ; il avance d'un cran tous les deux temps.
struct Card { s: f32, q: vec2f, who: f32, front: f32, edge: f32 };
fn ring(ro: vec3f, rd: vec3f, n: i32) -> Card {
  var best = Card(99.0, vec2f(0.0), 0.0, 1.0, 0.0); let start = (notch(2.0) + 0.2 * sin(u.time * 0.4)) * TAU / f32(n);
  for (var i = 0; i < n; i++) {
    let a = start + f32(i) * TAU / f32(n); let out_ = vec3f(sin(a), 0.0, -cos(a)); let b = band((f32(i) + 0.5) / f32(n));
    let mid = out_ * (1.75 + 0.16 * u.beat * b) + vec3f(0.0, 0.10 * b * u.look.y, 0.0);
    let slant = dot(rd, out_); let s = dot(mid - ro, out_) / slant; if (abs(slant) < 0.001 || s < 0.05 || s > best.s) { continue; }
    let o = ro + rd * s - mid; let q = vec2f(dot(o, vec3f(cos(a), 0.0, sin(a))), -o.y); let d = box(q, vec2f(0.46), 0.03);
    if (d < 0.0) { best = Card(s, q / 0.92 + 0.5, f32(i) + floor(u.photo.w), step(slant, 0.0), d); }
  }
  return best;
}
fn lit(c: Card, rd: vec3f) -> vec3f {
  let pic = tile(c.who, vec2f(mix(1.0 - c.q.x, c.q.x, c.front), c.q.y), 0.92 * 1.55 / (c.s * rd.z)); let k = tint(fract(c.who * 0.31));
  return pic * mix(0.26, 1.05, c.front) * smoothstep(7.6, 2.4, c.s) + k * exp(c.edge * 70.0) * (0.25 + 0.7 * u.beat) * mix(0.4, 1.0, c.front);
}
fn effect(v: View) -> vec3f {
  let p = (v.uv - 0.5) * vec2f(ratio(), 1.0); let n = select(8, 10, u.shape.z > 0.7);
  let ro = vec3f(0.14 * sin(u.time * 0.23), 0.62 + 0.06 * sin(u.time * 0.31), -4.05); let rd = normalize(vec3f(p.x, -p.y - 0.33, 1.55));
  let floor_ = select(99.0, (-0.52 - ro.y) / rd.y, rd.y < -0.001); let hit = ring(ro, rd, n);
  if (hit.s < min(floor_, 90.0)) { return lit(hit, rd); }
  var c = far(v.uv) * 0.30 * smoothstep(-0.1, 0.35, rd.y + 0.2) + u.back.rgb * 0.20;
  if (floor_ < 12.0) {
    let at = ro + rd * floor_; let up = vec3f(rd.x, -rd.y, rd.z); let l = length(at.xz);
    c = u.back.rgb * 0.22 + tint(0.3) * exp(-abs(l - 1.75) * 3.0) * (0.05 + 0.22 * u.bass) * v.force;
    // Le reflet demande un second parcours : la qualité réduite s'en passe.
    if (u.side.w > 0.5) { let m = ring(at, up, n); if (m.s < 90.0) { let e = lit(Card(m.s + floor_, m.q, m.who, m.front, m.edge), rd); c += e * 0.34 * exp(-m.s * 1.6); } }
    c *= smoothstep(11.0, 3.0, floor_);
  }
  return c;
}
