// L'image se peint sous les yeux : un croquis au crayon, de grands aplats, des touches de plus en plus
// fines, puis tous les détails. Les touches suivent les formes de l'image.
fn toile(p: vec2f) -> f32 { let q = p * 230.0; let w = sin(q.x * 3.1416) * sin(q.y * 3.1416); return 0.5 + 0.30 * w * (0.6 + 0.4 * noise(q * 0.13)) + 0.35 * (noise(p * 340.0) - 0.5); }
fn ground_(p: vec2f) -> vec3f { return vec3f(0.80, 0.775, 0.72) * (0.90 + 0.16 * toile(p)); }
fn tone(uv: vec2f, level: f32) -> vec3f { let at = place(uv, u.photo.x, 1.06, vec2f(0.0)); let q = clamp(at.q, vec2f(0.0), vec2f(1.0)); let c = textureSampleLevel(now, smp, q, level).rgb; return c * select(1.0, 0.45, any(at.q != q)); }
// Une couche de touches larges de `s` : couleur, part couverte, et relief.
struct Coat { c: vec3f, a: f32, h: f32 };
fn coat(p: vec2f, s: f32, from_: f32, to: f32, go_: f32, seed: f32) -> Coat {
  if (go_ <= from_) { return Coat(vec3f(0.0), 0.0, 0.5); }
  let r = ratio(); let fit_ = vec2f(1.0 / r, 1.0); let size = f32(textureDimensions(now).y); let l = log2(s * size); let e = s * 0.9; let g = vec3f(0.3, 0.59, 0.11);
  // La touche longe les contours ; dans une zone unie, elle suit un mouvement d'ensemble.
  let dx = dot(tone((p + vec2f(e, 0.0)) * fit_, l) - tone((p - vec2f(e, 0.0)) * fit_, l), g); let dy = dot(tone((p + vec2f(0.0, e)) * fit_, l) - tone((p - vec2f(0.0, e)) * fit_, l), g); let calm = (noise(p * 2.2 + seed) - 0.5) * 4.5; let way = normalize(vec2f(-dy, dx) * sign(dx + 1e-5) * select(10.0, 4.0, s > 0.1) + vec2f(cos(calm), sin(calm)) * 0.5);
  let q = p / s; let id = floor(q); var top = -1.0; var best = vec2f(0.0); var al = 0.0; var ac = 0.0; var cover = 0.0; let mid = heart() * vec2f(r, 1.0); let fine = px() / s;
  for (var i = 0; i < 9; i++) {
    let k = id + vec2f(f32(i % 3) - 1.0, f32(i / 3) - 1.0); let h = hash2(k + seed); let m = k + 0.5 + (h - 0.5) * 0.5; let rank = hash(k + seed + 9.0); if (rank < top) { continue; }
    let begin = mix(from_, to, clamp(0.55 * rank + 0.45 * length(m * s - mid) / r, 0.0, 1.0)); let grown = (go_ - begin) / 0.055; if (grown <= 0.0) { continue; }
    let o = q - m; let a = dot(o, way); let c = dot(o, vec2f(-way.y, way.x)); let long = 0.76; let thick = 0.52 + 0.12 * h.y; if (abs(a) > long || abs(c) > thick) { continue; }
    // Poils de la brosse : bouts effilochés, stries en travers.
    let hair = noise(vec2f(c * 21.0, rank * 90.0)); if (a > mix(-long, long, min(grown, 1.0)) - 0.30 * hair) { continue; } let end = long - length(o) - 0.26 * hair; let side = thick - abs(c) - 0.05 * noise(vec2f(a * 9.0, rank * 50.0)); let k_ = clamp(min(end, side) / fine, 0.0, 1.0); if (k_ < 0.5) { continue; }
    top = rank; best = m; al = a; ac = c; cover = k_;
  }
  if (top < 0.0) { return Coat(vec3f(0.0), 0.0, 0.5); }
  let c = tone(best * s * fit_, l - 1.2); let hair = noise(vec2f(ac * 26.0, al * 1.6 + top * 60.0)); let v = hash(vec2f(top * 97.0, 2.0)) - 0.5; return Coat(c * (1.0 + 0.16 * v) + 0.03 * v + (hair - 0.5) * 0.09, cover, 0.35 + 0.65 * hair + 0.3 * smoothstep(0.25, 0.45, abs(ac)));
}
fn effect(v: View) -> vec3f {
  let r = ratio(); let p = v.uv * vec2f(r, 1.0); let age = u.look.z; let stay = age / max(u.ahead.w, 1e-4); let go_ = clamp((age - 0.7) / max(0.70 * stay - 0.7, 1.0), 0.0, 1.0); let relief = toile(p);
  var c = ground_(p); let g = vec3f(0.3, 0.59, 0.11);
  // La toile d'avant est recouverte de blanc, à grands coups de brosse.
  if (relay() < 1.0) { let k = (0.5 + 0.5 * sin(p.y * 21.0)) * 0.22 + 0.22 * noise(vec2f(p.x * 2.0, p.y * 60.0)) + 0.56 * p.x / r; c = mix(whole(before, u.photo.y, v.uv, 0.0), c, smoothstep(0.0, 0.05, relay() * 1.1 - k)); }
  let at = place(v.uv, u.photo.x, 1.06, vec2f(0.0));
  // Croquis : les contours, tracés du sujet vers les bords.
  let near = length(p - heart() * vec2f(r, 1.0)) / r; let drawn = smoothstep(0.0, 0.10, clamp((age - 0.35) / max(0.20 * stay, 0.6), 0.0, 1.0) * 1.1 - near); if (drawn > 0.0 && go_ < 0.62) { let ink_ = smoothstep(0.022, 0.13, edges(at, 1.0)) * (0.60 + 0.40 * noise(p * 260.0)); let hatch = smoothstep(0.62, 0.30, dot(tone(v.uv, 5.0), g)) * smoothstep(0.62, 0.86, noise(vec2f((p.x + p.y) * 210.0, (p.x - p.y) * 9.0))) * 0.22; c = mix(c, vec3f(0.17, 0.16, 0.19), clamp(ink_ + hatch, 0.0, 0.85) * drawn); }
  // Du plus fin au plus large ; dès qu'une touche couvre tout, le reste ne se calcule pas.
  var h = relief; var left = 1.0; var out_ = vec3f(0.0); let last = slip(0.80, 1.0, go_);
  if (go_ > 0.60) {
    let k = coat(p, 0.026, 0.60, 0.93, go_, 41.0); let real = whole(now, u.photo.x, v.uv, 0.0); let a = max(k.a, last); out_ += mix(k.c, real, max(0.75, last)) * a; left -= a; h = mix(h, k.h, a * (1.0 - 0.75 * last));
  }
  if (left > 0.002) { let k = coat(p, 0.052, 0.36, 0.72, go_, 23.0); out_ += k.c * k.a * left; h = mix(h, k.h, k.a * left); left *= 1.0 - k.a; }
  if (left > 0.002) { let k = coat(p, 0.115, 0.16, 0.50, go_, 11.0); out_ += k.c * k.a * left; h = mix(h, k.h, k.a * left); left *= 1.0 - k.a; }
  if (left > 0.002) { let k = coat(p, 0.23, 0.03, 0.30, go_, 3.0); out_ += k.c * k.a * left; h = mix(h, k.h, k.a * left); left *= 1.0 - k.a; }
  c = out_ + c * left;
  // Relief de la peinture sous une lampe qui passe ; la couleur s'avive sur les temps.
  let slope = vec2f(dpdx(h), dpdy(h)) * u.size.y / 1080.0; let lamp_ = normalize(vec2f(cos(u.time * 0.3), 0.8)); let thick = (1.0 - 0.62 * last) * (0.30 + 0.16 * u.beat * v.force); c *= 1.0 + clamp(dot(slope, lamp_) * thick * 1.7, -0.22, 0.30); let grey = dot(c, g); return mix(vec3f(grey), c, 1.05 + 0.22 * u.up.x * v.force) * (1.0 + 0.05 * u.bass);
}
