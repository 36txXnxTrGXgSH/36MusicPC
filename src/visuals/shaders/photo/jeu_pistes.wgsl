// La scène de « Pistes », en plein air : les vraies notes du morceau descendent le manche, l'image du
// moment sur l'écran géant, celles du dossier de chaque côté, et tout un pays derrière la foule.
const LANE = array<vec3f, 5>(vec3f(0.22, 0.81, 0.43), vec3f(0.94, 0.27, 0.32), vec3f(1.0, 0.82, 0.28), vec3f(0.26, 0.57, 0.98), vec3f(1.0, 0.57, 0.19));
const LOOK = 2.1; const DEEP = 5.6; const VAN = -0.075; const HIT = 0.365; const WIDE = 0.46;
fn lane(i: i32) -> vec3f { var l = LANE; return l[clamp(i, 0, 4)]; }
fn effect(v: View) -> vec3f {
  let f = v.force; let sway = vec2f(0.012 * sin(u.time * 0.37), 0.006 * cos(u.time * 0.29)) + vec2f(0.0, 0.005) * u.up.x * f; let p = centre(v.uv) - sway; let ys = HIT - VAN; let y = p.y - VAN;
  // Fond : le pays et son ciel, la foule, puis les faisceaux de la scène.
  var c = vista(vec2f(p.x, -y - 0.012), ratio() * 0.5, u.time * 0.012, 0.62) * (0.72 + 0.10 * u.level1.x);
  for (var i = 0; i < 3 && y > 0.02; i++) {
    let k = f32(i); let size = 0.036 + 0.020 * k + 0.008 * k * k; let top_ = 0.058 + 0.062 * k + 0.022 * k * k; if (y < top_ - size * 1.6) { break; } let x = p.x / size + k * 0.37 + 90.0; let id = floor(x); let h = hash2(vec2f(id, 60.0 + k));
    let q = vec2f(fract(x) - 0.5, (y - top_) / size + 0.38 * h.x * u.up.x * f + 0.10 * sin(u.time * 2.0 + h.y * 30.0)); let e = vec2f(abs(q.x), q.y); let up_ = step(0.60, h.y) * (0.45 + 0.55 * u.beat); let arm = max(abs(e.x - 0.36) - 0.060, max(-e.y - 1.15 * up_ + 0.45, e.y - 0.8)); let who = min(min(length(q) - 0.26, length((e - vec2f(0.0, 0.82)) * vec2f(0.86, 1.0)) - 0.42), min(arm, 0.82 - e.y));
    // La scène éclaire les têtes et les épaules.
    let dark = mix(vec3f(0.055, 0.055, 0.080), tint(h.y), 0.10) * (0.55 + 1.1 * day() + 0.25 * k); let rim = smoothstep(-0.13, 0.0, who) * (0.20 + 0.55 * u.beat); c = mix(c, dark * (1.0 - 0.35 * smoothstep(0.6, 3.0, q.y)) + mix(tint(k * 0.4 + 0.1), vec3f(0.8), 0.3) * rim * step(q.y, 0.8), clamp(0.5 - who * size * u.size.y, 0.0, 1.0));
  }
  let slim = min(1.0, ratio() / 1.6);
  for (var i = 0; i < 4; i++) {
    let k = f32(i); let foot = vec2f((k - 1.5) * 0.62 * slim, -0.62); let a = 0.45 * sin(u.time * (0.5 + 0.13 * k) + k * 1.9); let d = p - foot; let off = abs(d.x - d.y * a) / (0.03 + 0.12 * max(d.y, 0.0));
    c += tint(k / 3.0) * exp(-off * off * 2.2) * exp(-max(d.y, 0.0) * 1.7) * (0.10 + 0.34 * band(k * 0.22 + 0.05)) * f * (0.35 + 0.65 * is_night());
  }
  // Écrans de côté, posés le long du manche ; ils avancent avec les notes.
  let side = select(-1.0, 1.0, p.x > 0.0); let speed = DEEP / LOOK; let run = u.time * speed * 0.55; let gap = 1.55; let turn_ = vec2f(0.80, -0.60);
  for (var i = 0; i < 6; i++) {
    let z = (f32(i) - fract(run / gap)) * gap + 0.62; let id = floor(run / gap) + f32(i); let mid = vec2f(side * 1.34 * slim, z); let way = vec2f(side * turn_.x, turn_.y); let nor = vec2f(turn_.y, -side * turn_.x);
    // Rayon vu de dessus : x à droite, z au loin.
    let ray = vec2f(p.x / WIDE, 1.0); let s = dot(mid, nor) / dot(ray, nor); if (s < 0.2) { continue; } let o = (ray * s - mid); let q = vec2f(dot(o, way) * side, y / WIDE * s + 0.36); let half_ = vec2f(0.50 * slim + 0.05, 0.52); let d = box(q, half_, 0.02); let fine = s * px() / WIDE;
    let h = fract(id * 0.3125 + side * 0.22 + 0.5); let lit = 0.42 + 0.75 * band(h * 0.9) * f + 0.35 * u.beat; let haze = exp(-max(z - 0.6, 0.0) * 0.17) * smoothstep(0.28, 0.75, s);
    if (d < fine) {
      let pic = tile(floor(h * 16.0), q / 1.10 + 0.5, 1.1 * WIDE / s); let rim = smoothstep(-0.018 - fine, -0.018 + fine, d);
      c = mix(c, mix(pic * min(lit, 1.15), tint(h) * (0.6 + 0.9 * u.beat), rim) * haze, clamp(0.5 - d / fine, 0.0, 1.0) * smoothstep(0.28, 0.60, s)); break;
    }
    c += tint(h) * exp(-d * 9.0) * 0.05 * haze * lit;
  }
  // Écran géant au bout du manche.
  let a = clamp(aspect(), 0.75, 2.0); let half2 = vec2f(a, 1.0) * 0.205 * min(1.0, 1.55 / a) * (1.0 + 0.035 * u.up.x * f); let o = p - vec2f(0.0, -0.265); let d2 = box(o, half2, 0.008); let front = crop(o / half2 * 0.5, half2.x / half2.y, vec2f(0.5), 1.0, half2.y * 2.0);
  c *= 1.0 - 0.6 * exp(-max(d2, 0.0) * 30.0); c = mix(c, front * (1.0 + 0.10 * u.beat), covered(d2)) + mix(tint(v.uv.x), vec3f(1.0), 0.3) * exp(-abs(d2) * u.size.y * 0.30) * (0.5 + 0.7 * u.beat);
  c = rained(c, p); if (y < 0.012) { return c; }
  // Le manche : `k` vaut 1 sur la ligne de frappe ; `ahead` : secondes avant qu'une note y soit.
  let k = y / ys; let ahead = (1.0 / k - 1.0) / DEEP * LOOK; let x = p.x / (WIDE * k); let fade = slip(LOOK * 1.02, LOOK * 0.62, ahead); let away = abs(x) - 1.0; let soft = px() / (WIDE * k);
  if (away < 0.06 && fade > 0.0) {
    let at = (x * 0.5 + 0.5) * 5.0; let id = i32(clamp(floor(at), 0.0, 4.0)); let mirror = crop(vec2f(x * 0.32, clamp(0.55 - (k - 0.12) * 1.3, -0.45, 0.45)), aspect(), vec2f(0.5), 1.0, 0.03);
    var wood = vec3f(0.028, 0.028, 0.042) + mirror * 0.16 * (1.2 - k) + vec3f(0.012) * noise(vec2f(x * 60.0, (ahead + u.time) * 2.0)); let beat_ = 60.0 / u.go.z; let bar = abs(fract((ahead + u.shape.w) / beat_ + 0.5) - 0.5) * beat_;
    wood += vec3f(0.16) * smoothstep(0.016, 0.004, bar); let cord = abs(fract(at) - 0.5) / 2.5; wood += vec3f(0.30) * smoothstep(0.006 + soft, 0.006 - soft, cord); wood += vec3f(0.07) * smoothstep(0.004 + soft, 0.004, (0.5 - abs(fract(at) - 0.5)) / 2.5);
    c = mix(c, wood, smoothstep(soft, -soft, away) * fade); let glint = smoothstep(0.022 + soft, 0.022 - soft, abs(away - 0.015)); c = mix(c, mix(tint(0.8), vec3f(1.0), 0.35) * (0.45 + 0.9 * u.beat), glint * fade);
    // Notes tenues et pistes allumées par les notes jouées.
    for (var i = 0; i < 16; i++) {
      let n = gem(i); if (n.x > 50.0) { break; } let l = i32(n.y) % 64; if (l != id || away > 0.0) { continue; } let long = floor(n.y / 64.0) * 0.02; let col = lane(l); let hot = step(n.x, 0.0);
      if (long > 0.0 && ahead > max(n.x, 0.0) && ahead < n.x + long) { let w = 0.052 + 0.018 * hot * sin((ahead - u.time) * 40.0); c = mix(c, col * (0.75 + 0.6 * hot), smoothstep(w + soft, w - soft, cord) * fade); }
      let played = max(exp(min(n.x, 0.0) * 9.0) * hot, step(0.0, n.x + long) * hot * step(0.01, long) * 0.7); c += col * played * (0.16 + 0.10 * exp(-ahead * 1.5)) * fade;
    }
  }
  // Cibles, étincelles, puis notes : la plus proche passe devant.
  let step_ = WIDE * 0.4; let r = vec2f(step_ * 0.40, step_ * 0.17);
  for (var i = 0; i < 5; i++) {
    let m = vec2f((f32(i) - 2.0) * step_, HIT - VAN); let e = (vec2f(p.x, y) - m) / r; let l = length(e); if (l > 3.0) { continue; } let s = px() / r.y; let col = lane(i);
    c = mix(c, vec3f(0.02), smoothstep(1.0 + s, 1.0 - s, l) * 0.85); c = mix(c, col, smoothstep(0.11 + s, 0.11, abs(l - 0.92))); c = mix(c, col * 0.35, smoothstep(0.66 + s, 0.66 - s, l));
  }
  for (var i = 0; i < 16; i++) {
    let n = gem(i); if (n.x > 0.0) { break; } let l = i32(n.y) % 64; let col = lane(l); let t = -n.x; let long = floor(n.y / 64.0) * 0.02; let m = vec2f((f32(l) - 2.0) * step_, HIT - VAN); let e = vec2f(p.x, y) - m; let held = step(t, long) * step(0.01, long); let life = max(exp(-t * 9.0), held * 0.7);
    if (abs(e.x) < step_) { let flame = exp(-abs(e.x) * 34.0 / (0.5 + life)) * smoothstep(0.02, -0.02, e.y) * exp(min(e.y, 0.0) * (7.0 + 14.0 * (1.0 - life))) * (0.55 + 0.45 * noise(vec2f(e.x * 60.0, e.y * 22.0 + u.time * 12.0))); c += mix(col, vec3f(1.0, 0.95, 0.8), 0.45) * flame * life * 1.25 * f; }
    let ring = length(e / r); c += col * exp(-abs(ring - 1.0 - t * 7.0) * 5.0) * exp(-t * 8.0) * 0.8;
  }
  for (var i = 0; i < 16; i++) {
    let n = gem(i); if (n.x < 0.0) { continue; } if (n.x > LOOK) { break; } let l = i32(n.y) % 64; let kk = 1.0 / (1.0 + DEEP * n.x / LOOK); let m = vec2f((f32(l) - 2.0) * step_ * kk, ys * kk); let e = (vec2f(p.x, y) - m) / (r * kk * 1.06); if (abs(e.x) > 1.15 || abs(e.y) > 1.8) { continue; }
    let s = px() / (r.y * kk); let col = lane(l); let foot = length(e); let top = length(e + vec2f(0.0, 0.34)); let on = slip(LOOK, LOOK * 0.7, n.x); let body = max(smoothstep(1.0 + s, 1.0 - s, foot), smoothstep(1.0 + s, 1.0 - s, top)); if (body <= 0.0) { continue; }
    var g = col * 0.42; g = mix(g, col * (1.0 - 0.25 * e.y), smoothstep(1.0 + s, 1.0 - s, top)); g = mix(g, vec3f(0.07), smoothstep(0.60 + s, 0.60 - s, top)); g = mix(g, vec3f(1.0), smoothstep(0.42 + s, 0.42 - s, top)); g += vec3f(0.35) * exp(-length(e + vec2f(0.35, 0.75)) * 5.0); c = mix(c, g, body * on); break;
  }
  return c;
}
