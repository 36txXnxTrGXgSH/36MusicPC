// La route de « Glisse » : elle serpente sans fin d'un pays à l'autre, sous le ciel du moment. Ses blocs
// arrivent en mesure, les images du dossier la bordent et celle du moment se lève à l'horizon.
const FAST = 8.5; const NOSE = 2.5; const LIP = 1.02;
fn bend(s: f32) -> f32 { return 3.4 * sin(s * 0.043) + 1.5 * sin(s * 0.097 + 1.3); }
fn paint(k: i32) -> vec3f {
  switch k { case 0: { return vec3f(0.42, 0.43, 0.48); } case 1: { return vec3f(0.62, 0.28, 0.98); } case 2: { return vec3f(0.20, 0.50, 1.0); } case 3: { return vec3f(0.20, 0.86, 0.45); } case 4: { return vec3f(1.0, 0.86, 0.22); } case 5: { return vec3f(1.0, 0.54, 0.14); } default: { return vec3f(1.0, 0.24, 0.28); } }
}
fn effect(v: View) -> vec3f {
  let f = v.force; let go_ = u.time * FAST; let head = bend(go_ + NOSE); let slope = (bend(go_ + NOSE + 1.0) - head); let ship = (u.side.x - 1.0) * 0.66;
  let hop = 0.010 * u.up.x * f; let p0 = centre(v.uv); let roll = clamp(slope * 0.16, -0.10, 0.10); let sky = 0.035 + 0.012 * sin(u.time * 0.23) + hop; let p = rot(roll) * p0; let y = p.y - sky;
  let k0 = head - slope * NOSE - ship * 0.35;
  // Ciel, relief lointain et grand écran.
  var c = vec3f(0.0); if (y <= 0.004) { c = faraway(vec2f(p.x + slope * 0.55, max(-y, 0.0)), ratio() * 0.5, 0.0) + tint(0.65) * exp(y * 13.0) * 0.12 * u.bass * f; }
  let a = clamp(aspect(), 0.75, 2.1); let tall = 0.225 * min(1.0, 1.75 / a) * (1.0 + 0.030 * u.beat * f); let half_ = vec2f(a, 1.0) * tall; let mid = vec2f(clamp(-(bend(go_ + 26.0) - k0 - slope * 26.0) * -0.018, -0.16, 0.16), -0.250); let o = p - mid - vec2f(0.0, sky); let d = box(o, half_, 0.012);
  let photo = crop(o / half_ * 0.5, a, vec2f(0.5), 1.0, tall * 2.0); c = mix(c, photo * (1.0 + 0.08 * u.beat), covered(d)) + mix(tint(0.5 + o.x), vec3f(1.0), 0.3) * (exp(-abs(d) * u.size.y * 0.30) * (0.5 + 0.7 * u.beat) + exp(-max(d, 0.0) * 14.0) * 0.12);
  var z = 400.0; var road = 0.0; var near = 0.0;
  if (y > 0.0005) {
    z = LIP / y; let x = p.x * z - (bend(go_ + z) - k0 - slope * z); let fog = exp(-z * 0.030); let fine = z * px(); near = fog;
    // Le sol du pays traversé ; le suivant arrive du fond de la route. L'eau renvoie le ciel et l'image.
    let edge = abs(x) - LIP; road = smoothstep(fine, -fine, edge); let mist = fog_(); let light = bright(); var soil = vec3f(0.0); let rip = (noise(vec2f(x * 1.6, (z + go_) * 1.1)) - 0.5) * 0.045 * min(z * 0.20, 1.4); let m = vec2f(p.x + rip * 0.6, -y * 0.92 + rip) - mid; let md = box(m, half_, 0.012);
    var shine = air(clamp(y * 1.6, 0.0, 1.0), 0.5); if (md < 0.05) { shine = mix(shine, crop(clamp(m / half_, vec2f(-1.0), vec2f(1.0)) * 0.5, a, vec2f(0.5), 1.0, tall * 0.30), smoothstep(0.03, -0.03, md)); }
    if (road < 1.0) { let g = land_(country(z / FAST + 0.25 * sin(x * 1.7)), x, (z + go_) % 4096.0, fine); soil = mix(g.rgb * light, shine, clamp(g.a + 0.32 * u.land.w * noise(vec2f(x, z + go_) * 0.8), 0.0, 0.75)); let gl = abs(fract((z + go_) / 3.0) - 0.5) * 3.0; soil += tint(0.3) * exp(-gl * 16.0) * 0.07 * fog * is_night(); }
    var tar = vec3f(0.115, 0.115, 0.130) * (0.35 + light) * (0.90 + 0.16 * noise(vec2f(x * 30.0, (z + go_) * 9.0)) * fog); tar = mix(tar, shine, 0.05 + 0.33 * u.land.w); tar += tint(0.75) * u.level1.x * 0.05; let lane_ = abs(fract((x + LIP) / 0.68) - 0.5) * 0.68; let dash = step(0.45, fract((z + go_) * 0.42));
    tar += vec3f(0.55) * smoothstep(0.014 + fine, 0.014, 0.34 - lane_) * dash * fog * step(edge, -0.12); let wave_ = exp(-abs(z - NOSE - u.shape.w * 34.0) * 0.7) * exp(-u.shape.w * 2.2); tar += tint(0.85) * wave_ * 0.55 * f;
    c = mix(soil, tar, road); let rail = exp(-abs(edge) * 26.0) + smoothstep(0.030 + fine, 0.030 - fine, abs(edge)); c += mix(tint(fract((z + go_) * 0.02)), vec3f(1.0), 0.25) * rail * (0.42 + 0.8 * band(clamp(z * 0.03, 0.0, 0.9)) * f + 0.4 * u.beat) * fog; c = mix(mist, c, fog * 0.94 + 0.06);
  }
  // Images au bord de la route, puis arbres et murs du pays, du plus proche au plus lointain : `left` est
  // la part encore visible derrière eux.
  var over = vec3f(0.0); var left = 1.0; let fogged = fog_(); let gap = 6.5; for (var i = 0; i < 7 && left > 0.02; i++) {
    let n = floor(go_ / gap) + f32(i) + 1.0; let pz = n * gap - go_; if (pz >= 1.5 && i < 6) { let cx = bend(go_ + pz) - k0 - slope * pz;
    for (var j = 0; j < 2; j++) {
      let s = select(-1.0, 1.0, j == 1); let foot = vec2f(cx + s * 2.75, pz); let way = vec2f(0.90 * s, -0.436); let nor = vec2f(way.y, -way.x); let t = dot(foot, nor) / dot(vec2f(p.x, 1.0), nor); if (t < 0.8) { continue; }
      let h = vec2f(p.x, 1.0) * t - foot; let q = vec2f(dot(h, way) * s, y * t - LIP + 1.42); let e = box(q, vec2f(1.15), 0.04); let fine = t * px(); let g = fract(n * 0.3125 + s * 0.22 + 0.5); let haze = slip(1.4, 2.4, t) * slip(40.0, 33.0, t); let thin = exp(-t * 0.022);
      if (e < fine) { let b = band(g * 0.9); let pic = tile(floor(g * 16.0), q / 2.24 + 0.5, 2.3 / t) * (0.52 + 0.65 * b * f + 0.2 * u.beat); let rim = smoothstep(-0.055 - fine, -0.055 + fine, e); let o_ = clamp(0.5 - e / fine, 0.0, 1.0) * haze * left; over += mix(fogged, mix(pic, tint(g) * (0.7 + 0.8 * u.beat), rim), thin) * o_; left -= o_; }
      else if (abs(q.x) < 0.05 && q.y > 1.1 && y * t < LIP) { over += mix(fogged, tint(g) * 0.35, thin) * haze * left; left *= 1.0 - haze; }
    } }
    // Le décor, entre deux panneaux : il paraît dans la brume et passe sur les côtés.
    let dz = pz + gap * 0.5; if (dz < 1.6 || y * dz > LIP + 0.2) { continue; } let k = country(dz / FAST); let size = select(select(select(select(5.4, 3.3, k == 3), 6.4, k == 2), 3.6, k == 1), 3.0, k == 0); let s = select(-1.0, 1.0, p.x * dz > bend(go_ + dz) - k0 - slope * dz); let h = hash2(vec2f(n % 512.0, s * 3.0 + 5.0)); let at = bend(go_ + dz) - k0 - slope * dz + s * (4.0 + size * 0.5 + 0.9 * h.y);
    let q = vec2f(p.x * dz - at, LIP - y * dz) / size; if (abs(q.x) > 0.5 || q.y > 1.02) { continue; } let o_ = landmark(k, q, h, dz * px() / size); let w = o_.a * slip(1.6, 3.2, dz) * smoothstep(50.0, 38.0, dz) * left; over += mix(fogged, o_.rgb, exp(-dz * 0.024)) * w; left -= w;
  }
  c = c * left + over;
  // Blocs : de vraies boîtes, sur leur voie, à l'instant de leur note.
  let ray = vec3f(p.x, y, 1.0); let across = p.x * z - (bend(go_ + z) - k0 - slope * z);
  // Tous sont sous l'horizon, et sur la route : ailleurs, rien à chercher.
  for (var i = 0; i < 16 && y > 0.0005 && abs(across) < 2.4; i++) {
    let n = gem(i); if (n.x > 50.0) { break; } let w = i32(n.y) % 64; let bz = NOSE + n.x * FAST;
    // Ni la boîte ni son ombre n'arrivent jusqu'à ce point de la route.
    if (n.x >= 0.0 && (z < bz - 2.2 || z > max(bz + 2.2, 1.55 * bz + 0.5))) { continue; } let x = (f32(w % 4) - 1.0) * 0.68 + bend(go_ + bz) - k0 - slope * bz; let col = paint(w / 4);
    if (n.x < 0.0) { let t = -n.x; let m = vec2f((f32(w % 4) - 1.0) * 0.68 + bend(go_ + NOSE) - k0 - slope * NOSE, LIP - 0.20) / NOSE; let l = length(vec2f(p.x, y) - m); c += mix(col, vec3f(1.0), 0.4) * (exp(-abs(l - 0.05 - t * 0.55) * 60.0) * exp(-t * 7.0) + exp(-l * 20.0) * exp(-t * 11.0) * 0.8) * f; continue; }
    let mid3 = vec3f(x, LIP - 0.21, bz); let h3 = vec3f(0.245, 0.150, 0.26); let n0 = (mid3 - h3) / ray; let n1 = (mid3 + h3) / ray; let lo = min(n0, n1); let hi = max(n0, n1); let t0 = max(max(lo.x, lo.y), lo.z); let t1 = min(min(hi.x, hi.y), hi.z);
    let sh = length((vec2f(p.x * z, z) - vec2f(x, bz)) * vec2f(1.0, 0.8)); if (y > 0.0) { c *= 1.0 - 0.45 * exp(-sh * 5.0) * road; c += col * exp(-sh * 3.2) * 0.22 * road; }
    if (t0 < t1 && t1 > 0.0) {
      let hit_ = ray * t0 - mid3; let q = abs(hit_) / h3; let top = step(max(lo.x, lo.z), lo.y); let e = select(max(min(q.x, q.y), min(max(q.x, q.y), q.z)), max(min(q.x, q.z), 0.0), top > 0.5); let rim = smoothstep(0.80, 0.94, e);
      let face_ = col * select(0.62 + 0.30 * (0.5 - hit_.y / h3.y * 0.5), 1.12, top > 0.5); c = mix(c, face_ + mix(col, vec3f(1.0), 0.6) * rim * (0.6 + 0.5 * u.beat) + col * 0.25 * u.beat, exp(-bz * 0.018)); break;
    }
  }
  c = rained(c, p);
  // Le véhicule : une aile, sa verrière et ses tuyères.
  let sx = (bend(go_ + NOSE) - k0 - slope * NOSE + ship) / NOSE; let q = rot(-slope * 0.5 - (u.side.x - round(u.side.x)) * 0.5) * (vec2f(p.x, y) - vec2f(sx, (LIP - 0.19) / NOSE - 0.006 * sin(u.time * 3.0))) / 1.45; let e = vec2f(abs(q.x), q.y); let s = px() / 1.45; if (dot(q, q) > 0.36) { return c; }
  c *= 1.0 - 0.5 * exp(-length((e - vec2f(0.0, 0.050)) * vec2f(1.0, 3.6)) * 17.0); let wing = max(dot(e, vec2f(0.50, 0.866)) - 0.030, -e.y - 0.052 + e.x * 1.25); let hull = max(abs(q.x) - 0.034 * sqrt(clamp((q.y + 0.066) / 0.10, 0.0, 1.0)), abs(q.y + 0.011) - 0.054); let shape = min(wing, hull);
  let jet = exp(-length((e - vec2f(0.030, 0.034)) * vec2f(1.0, 0.36)) * 70.0) * smoothstep(0.010, 0.040, q.y) * (0.7 + 0.3 * noise(vec2f(u.time * 40.0, 1.0))); c += mix(tint(0.9), vec3f(1.0), 0.4) * jet * (1.0 + 1.3 * u.bass);
  let metal = mix(vec3f(0.10, 0.11, 0.15), vec3f(0.62, 0.66, 0.74), smoothstep(0.03, -0.05, q.y) * 0.75) + tint(0.7) * smoothstep(0.008, 0.0, abs(e.x - 0.050 + e.y * 0.4)) * 0.9; c = mix(c, metal, smoothstep(s, -s, shape)); c = mix(c, tint(0.9) * 0.5 + 0.15, smoothstep(s, -s, length((q + vec2f(0.0, 0.022)) * vec2f(1.0, 0.55)) - 0.0115)); c += mix(tint(0.8), vec3f(1.0), 0.3) * exp(-abs(shape) * u.size.y * 0.42) * 0.55;
  return c;
}
