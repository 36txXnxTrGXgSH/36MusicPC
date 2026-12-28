// Une page qu'on déchire : une bande part à chaque événement et laisse voir l'image suivante ; au
// changement, celles qui restent sont arrachées l'une après l'autre.
const STRIPS = 6; const RIP = 0.26;
fn rank_(k: i32) -> f32 { var a = array<f32, 6>(4.0, 1.0, 5.0, 2.0, 0.0, 3.0); return a[k]; }
// Bord d'une bande, en travers de la page : de grands accrocs, puis des fibres.
fn cut(i: i32, y: f32) -> f32 {
  if (i <= 0) { return -9.0; } if (i >= STRIPS) { return 99.0; } let k = f32(i); let h = hash(vec2f(k, 71.0));
  return ratio() * (k + 0.34 * (h - 0.5)) / f32(STRIPS) + 0.055 * zigzag(y * 5.0 + h * 9.0, k) + 0.030 * zigzag(y * 17.0, k + 20.0) + 0.008 * zigzag(y * 63.0, k + 40.0) + 0.0030 * zigzag(y * 210.0, k + 60.0);
}
// Secondes depuis que la bande est arrachée ; négatif si elle tient encore.
fn torn(k: i32) -> f32 {
  let n = rank_(k); if (u.look.w < 1.0) { let gone = select(min(u.side.z, 4.0), 0.0, u.ground.w > 0.5); if (n < gone) { return 9.0; } return u.look.w * 1.9 - 0.02 - (n - gone) * 0.15; }
  let own = min(u.eye.w, 4.0); if (n < own - 0.5) { return select(9.0, since(), n > own - 1.5 && u.eye.w < 4.5); } return -1.0;
}
fn page(p: vec2f) -> vec3f { if (u.look.w < 1.0) { return old_sheet(p) * lamp(p); } return sheet(now, u.photo.x, p) * lamp(p); }
// Une bande vue à cet endroit : couleur et part couverte. La trame du papier paraît sur sa déchirure.
fn strip(k: i32, q: vec2f) -> vec4f {
  if (q.y < -0.01 || q.y > 1.01) { return vec4f(0.0); } let a = q.x - cut(k, q.y); let b = cut(k + 1, q.y) - q.x; let d = min(a, b); if (d < -px()) { return vec4f(0.0); }
  // La couche imprimée s'arrête un peu avant la déchirure.
  let wide = 0.0035 + 0.0125 * noise(vec2f(q.y * 23.0, f32(k) * 3.0 + select(0.0, 1.0, a < b))) + 0.0035 * noise(vec2f(q.y * 160.0, f32(k))); var c = page(clamp(q, vec2f(0.0), vec2f(ratio(), 1.0)));
  c = mix(c, paper(q * 1.7) * (0.93 + 0.12 * noise(q * vec2f(300.0, 700.0))), smoothstep(wide + px(), wide - px(), d)); return vec4f(c, clamp(d * u.size.y + 0.5, 0.0, 1.0) * on_page(q));
}
fn effect(v: View) -> vec3f {
  let r = ratio(); let p = v.uv * vec2f(r, 1.0); let swap = u.look.w < 1.0; var c: vec3f; var hold = 0.0; var shade = 0.0;
  // Bande de la page à cet endroit, si elle tient toujours.
  var here = 0; for (var i = 1; i < STRIPS; i++) { if (p.x > cut(i, p.y)) { here = i; } } let still = torn(here) < 0.0;
  if (still) { let s = strip(here, p); c = s.rgb; hold = s.a; }
  if (hold < 1.0) {
    var under: vec3f; if (swap) { under = sheet(now, u.photo.x, p); } else { under = next_sheet(p); } under *= lamp(p);
    // Les bandes voisines restées en place y portent leur ombre.
    for (var j = -1; j < 2; j += 2) { let o = here + j; if (o < 0 || o >= STRIPS) { continue; } if (torn(o) < 0.0) { let d = select(cut(here + 1, p.y) - p.x, p.x - cut(here, p.y), j < 0); shade = max(shade, exp(-max(d - select(0.0, 0.004, j < 0), 0.0) * select(34.0, 20.0, j < 0))); } }
    c = mix(under * (1.0 - 0.55 * shade), c, hold);
  }
  // Les bandes qui partent : la déchirure descend, la bande s'écarte, puis tombe en tournant.
  for (var k = 0; k < STRIPS; k++) {
    let t = torn(k); if (t < 0.0 || t > 1.5) { continue; } let h = hash2(vec2f(f32(k), 13.0)); let dir = select(-1.0, 1.0, h.x > 0.5); let mid = r * (f32(k) + 0.5) / f32(STRIPS); let fall = max(t - RIP, 0.0);
    let front = t / RIP * 1.15; let turn = dir * (0.10 * smoothstep(0.0, RIP, t) + fall * (0.55 + 0.7 * h.y)); let away = vec2f(dir * (0.05 * smoothstep(0.0, RIP, t) + 0.22 * fall), 2.9 * fall * fall - 0.10 * fall); let pivot = vec2f(mid, 1.02);
    // Tant que la déchirure descend, le bas de la bande ne bouge pas.
    let bend_ = slip(0.0, 0.55, front - p.y) * step(fall, 0.0) + step(1e-5, fall); let far_ = p + vec2f(0.022, 0.030) * (0.4 + fall); let z = 1.0 + 0.25 * fall;
    let q = pivot + rot(-turn * bend_) * (p - pivot - away * bend_) / z; let s_ = pivot + rot(-turn * bend_) * (far_ - pivot - away * bend_ - vec2f(0.03, 0.05)) / z;
    if (s_.y > 0.0 && s_.y < 1.0) { let d = min(min(s_.x - max(cut(k, s_.y), 0.0), min(cut(k + 1, s_.y), r) - s_.x), min(s_.y, 1.0 - s_.y)); c *= 1.0 - 0.34 * smoothstep(-0.03, 0.03, d) * bend_; }
    let s = strip(k, q); if (s.a > 0.0) { let curl = (q.x - mid) / (r / f32(STRIPS)); c = mix(c, s.rgb * (1.0 + 0.22 * dir * curl * bend_ - 0.10 * bend_), s.a); }
    // Des miettes de papier sautent de la déchirure.
    if (t < 0.8) { let g = p * 34.0; let id = floor(g); let m = hash2(id + f32(k) * 5.0); let at = vec2f(cut(k, clamp(front - 0.1, 0.0, 1.0)), 0.0); if (m.x > 0.90 && abs(p.x - at.x) < 0.14 * t + 0.03 && p.y < front + t * t * 2.0) { let l = length(fract(g + vec2f(0.0, -t * 9.0)) - 0.5); c = mix(c, vec3f(0.92, 0.90, 0.85), smoothstep(0.13, 0.08, l) * (1.0 - t / 0.8)); } }
  }
  return c;
}
