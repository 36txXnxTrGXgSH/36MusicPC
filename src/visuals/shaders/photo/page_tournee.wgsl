// Une page d'album qui se tourne vraiment : elle s'enroule autour d'un cylindre depuis son coin et
// découvre la suivante. Entre deux, le coin se soulève sur les temps.
fn effect(v: View) -> vec3f {
  let r = ratio(); let p = v.uv * vec2f(r, 1.0); let turning = u.look.w < 1.0; let t = u.look.w; let e = slip(0.0, 1.0, t);
  // Axe du pli : penché au départ, presque droit à l'arrivée. `lift` : longueur de page soulevée.
  let near = smoothstep(0.55, 1.0, u.ahead.w); let peek = (0.19 + 0.10 * near + (0.06 + 0.04 * near) * u.up.x * v.force + 0.02 * u.bass + 0.012 * sin(u.time * 1.3)) * slip(1.5, 2.6, u.look.z);
  let lean = select(0.80, mix(0.72, 0.04, slip(0.0, 0.75, t)), turning); let n = vec2f(cos(lean), sin(lean)); let big = select(0.030 + peek * 0.16, 0.055 + 0.125 * sin(min(t * 1.15, 1.0) * 3.14159), turning);
  let corner = dot(vec2f(r, 1.0), n); let lift = select(peek, mix(select(0.19, 0.0, u.ground.w > 0.5), corner + 3.3 * big, e), turning); let s = dot(p, n) - (corner - lift);
  var c: vec3f; let wind = 0.0022 * sin(p.x * 5.0 - u.time * 1.7) * u.bass * v.force * smoothstep(0.1, r, p.x);
  // 1. Ce que la page découvre, avec l'ombre de son enroulement.
  if (s > 0.0) {
    if (turning) { c = sheet(now, u.photo.x, p); } else { c = next_sheet(p); } c *= lamp(p); let shade = max(s - big, 0.0); c *= 1.0 - 0.62 * exp(-shade / (0.035 + big * 0.65)) - 0.12 * exp(-shade * 2.2);
  }
  // 2. L'endroit de la page : à plat, puis au départ du cylindre.
  let k = clamp(s / big, 0.0, 1.0); let up = asin(k) * big; let q = p + n * (up - max(s, 0.0)) + vec2f(0.0, wind);
  if (s < big) {
    let front = on_page(q); if (front > 0.0) { var f: vec3f; if (turning) { f = old_sheet(q); } else { f = sheet(now, u.photo.x, q); } f *= lamp(q); f *= 1.0 - 0.50 * k * k + 0.10 * k * (1.0 - k) * 4.0; c = mix(c, f, front); }
    // 3. L'envers, revenu par-dessus : le papier, où l'image transparaît un peu.
    let long = select(big * (3.14159 - asin(k)), 3.14159 * big - s, s < 0.0); let b = p + n * (long - s); let back = on_page(b); let edge = max(max(b.x - r, b.y - 1.0), max(-b.x, -b.y));
    if (s < 0.0) { c *= 1.0 - 0.42 * exp(-max(edge, 0.0) * (11.0 + 40.0 * (1.0 - e * select(0.0, 1.0, turning)))) * step(0.0, edge); }
    if (back > 0.0) {
      var ghost: vec3f; if (turning && u.ground.w > 0.5) { ghost = old_sheet(b); } else if (turning) { ghost = sheet(before, u.photo.y, b); } else { ghost = sheet(now, u.photo.x, b); }
      let round_ = select(sqrt(max(1.0 - k * k, 0.0)), 1.0, s < 0.0); let light = 0.55 + 0.42 * round_ + 0.16 * exp(-pow((k - 0.45) * 4.0, 2.0)) - 0.10 * exp(-max(-s, 0.0) * 9.0); let f = mix(paper(b), ghost, 0.17) * light * (1.0 + 0.06 * u.beat); c = mix(c, f, back);
      c += vec3f(1.0, 0.97, 0.9) * exp(-abs(edge) * u.size.y * 0.55) * 0.22;
    }
  }
  return c;
}
