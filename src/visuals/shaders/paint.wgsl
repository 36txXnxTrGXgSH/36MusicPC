// « Peinture » : une toile abstraite sans fin. Chaque frappe suivie y jette une marque, un pinceau
// invisible y trace de longs gestes, et les plus anciennes disparaissent sous les nouvelles.

fn pigment(h: f32) -> vec3f {
  if (h < 0.28) { return u.accent.rgb; } if (h < 0.52) { return u.second.rgb; } if (h < 0.64) { return mix(u.accent.rgb, u.second.rgb, 0.5) * 1.05; } if (h < 0.78) { return vec3f(0.055, 0.055, 0.085); }
  if (h < 0.90) { return mix(hue(fract(keyhue() + h * 7.0)), vec3f(0.5), 0.18) * 0.92; } return vec3f(0.95, 0.93, 0.88);
}
fn cloth(p: vec2f) -> f32 { let q = p * 210.0; return 0.5 + 0.28 * sin(q.x * 3.1416) * sin(q.y * 3.1416) + 0.4 * (noise(p * 330.0) - 0.5); }
struct Pic { c: vec3f, h: f32, wet: f32 };
fn lay(o: ptr<function, Pic>, col: vec3f, a: f32, h: f32, fresh: f32) { (*o).c = mix((*o).c, col, a); (*o).h = mix((*o).h, h, a); (*o).wet = mix((*o).wet, fresh, a); }
fn soak(o: ptr<function, Pic>, col: vec3f, a: f32) { (*o).c *= mix(vec3f(1.0), col, a); }

// Un geste : une courbe dans un repère tourné, peinte de gauche à droite. Rend le long, le travers, et
// l'épaisseur relative.
// Quatre tirages d'un coup pour une marque : il y en a trente à examiner en chaque point.
fn dice(s: f32, salt: u32) -> vec4f { var h = (bitcast<u32>(i32(s * 4.0)) ^ (salt * 2654435761u)) * 1597334677u; h = (h ^ (h >> 16u)) * 2246822519u; h = (h ^ (h >> 13u)) * 3266489917u; return unpack4x8unorm(h ^ (h >> 16u)); }
struct Path { a: f32, c: f32, on: bool };
fn gesture(p: vec2f, s: f32, long: f32, bow: f32, wide: f32) -> Path {
  let h = dice(s, 1u); let o = p - (h.xy - 0.5) * vec2f(ratio() * 0.80, 0.74); let far_ = long + bow; if (dot(o, o) > far_ * far_) { return Path(0.0, 0.0, false); }
  let way = normalize(vec2f(0.30 + 0.85 * fract(h.x * 7.0), (h.z - 0.5) * 2.2)); let q = vec2f(dot(o, way), dot(o, vec2f(-way.y, way.x))); if (abs(q.x) > long || abs(q.y) > bow * 1.32 + wide) { return Path(0.0, 0.0, false); }
  let w = 1.4 + 3.4 * h.w; let k = q.x * w + h.x * 6.28; let y = bow * (sin(k) + 0.35 * sin(k * 2.1 + 1.0)); let d = bow * w * (cos(k) + 0.735 * cos(k * 2.1 + 1.0)); return Path(q.x / long, (q.y - y) / sqrt(1.0 + d * d), true);
}
// Coup de brosse : plein au départ, sec et strié à la fin.
fn brush(o: ptr<function, Pic>, p: vec2f, s: f32, t: f32, keep: f32, wide: f32, long: f32) {
  let e = gesture(p, s, long, 0.10, wide * 2.2); if (!e.on) { return; } let reach = slip(0.0, 1.0, t) * 2.1 - 1.0; if (e.a > reach) { return; }
  let half_ = wide * (0.75 + 0.25 * sin(e.a * 3.0 + s)); let c = e.c / half_; if (abs(c) > 1.0) { return; } let hair = noise(vec2f(c * 15.0 + s, e.a * 3.0)); let fine = noise(vec2f(c * 46.0 + s, e.a * 7.0)); let load = 1.0 - smoothstep(-0.55, 1.0, e.a); let dry = mix(-0.15, 0.80, 1.0 - load) + 0.55 * smoothstep(0.80, 1.0, abs(c)); let edge = min(e.a + 1.0, reach - e.a) * 9.0 - hair;
  let a = smoothstep(dry - 0.10, dry + 0.10, 0.62 * hair + 0.38 * fine + 0.10) * smoothstep(0.0, 0.25, edge) * smoothstep(1.0, 1.0 - 3.0 * px() / half_, abs(c)); if (a <= 0.0) { return; }
  let k = hash2(vec2f(s, 4.0)); let col = mix(pigment(k.x), pigment(k.y), smoothstep(0.35, 0.75, noise(vec2f(c * 3.2 + s, e.a * 1.5))) * 0.75); lay(o, col * (0.90 + 0.20 * fine), a * keep, 0.30 + 0.70 * hair + 0.35 * smoothstep(0.7, 0.95, abs(c)), smoothstep(1.0, 0.0, t - 0.6));
}
// Fil de peinture lancé : fin, irrégulier, avec des perles.
fn thread(o: ptr<function, Pic>, p: vec2f, s: f32, t: f32, keep: f32) {
  let e = gesture(p, s, 0.95, 0.17, 0.05); if (!e.on || e.a > slip(0.0, 0.6, t) * 2.1 - 1.0) { return; } let n = noise(vec2f(e.a * 22.0, s)); let w = 0.0022 + 0.0085 * n * n + 0.006 * smoothstep(0.70, 1.0, noise(vec2f(e.a * 26.0, s + 5.0))); let d = abs(e.c) - w * smoothstep(1.0, 0.85, abs(e.a));
  let a = covered(d); if (a > 0.0) { lay(o, pigment(hash(vec2f(s, 6.0))), a * keep, 0.6 + 0.5 * (1.0 - abs(e.c) / w), smoothstep(1.4, 0.2, t)); }
}
// Éclaboussure : une tache dentelée, ses gouttes alentour, ses coulures.
fn splat(o: ptr<function, Pic>, p: vec2f, s: f32, t: f32, keep: f32, base: f32) {
  let h = dice(s, 11u); let g = h.zw; let e = p - (h.xy - 0.5) * vec2f(ratio() * 0.92, 0.86); let l2 = dot(e, e); if (l2 > base * base * 40.0) { return; } let l = sqrt(l2); let r = base * loud(s) * (0.45 + 0.9 * g.x * g.x); if (l > r * 3.6 && (abs(e.x) > r || e.y < 0.0 || e.y > r * 6.5)) { return; }
  let grow = 1.0 - exp(-t * 22.0); let a = atan2(e.y, e.x) / TAU + 0.5; let n = 26.0; let ray = abs(fract(a * n) - 0.5); let id = floor(a * n); let hh = hash2(vec2f(id, s)); let star = pow(hh.x, 3.0) * smoothstep(0.5, 0.0, ray); let edge = r * grow * (0.62 + 0.20 * loopnoise(a, s) + 0.75 * star); var d = l - edge;
  // Gouttes projetées, plus petites en s'éloignant.
  let far_ = r * grow * (1.15 + 2.1 * hh.y); let q = vec2f((fract(a * n) - 0.5) / n * TAU * l, l - far_); d = min(d, length(q * vec2f(1.0, 0.62)) - r * 0.13 * hh.x * (1.6 - hh.y)); let col = pigment(g.y); var k = covered(d); var hump = 0.45 + 0.55 * smoothstep(0.0, r * 0.5, -d);
  let c = floor(e.x / r * 5.0); let hc = hash2(vec2f(c, s + 3.0)); let long = r * (0.6 + 5.0 * hc.y) * (1.0 - exp(-t * 0.8)); if (hc.x < 0.40 && abs(c + 0.5) < 3.6 && e.y > 0.0) { let w = r * 0.035 * (0.6 + hc.y); let x = e.x - (c + 0.5) * r / 5.0; let drop = min(length(vec2f(x, max(e.y - r * 0.3 - long, 0.0))) - w, length(vec2f(x, e.y - r * 0.3 - long)) - w * 1.7); k = max(k, covered(drop)); hump = max(hump, 0.7 * step(drop, 0.0)); }
  if (k > 0.0) { lay(o, col, k * keep, hump, smoothstep(2.2, 0.3, t)); }
}
// Taille d'une marque : la force de la bande qu'elle a tirée.
fn loud(s: f32) -> f32 { return (0.55 + 0.75 * band(fract(s * 0.3719) * 0.8)) * u.look.y; }
fn loopnoise(a: f32, s: f32) -> f32 { let x = a * 9.0; let i = floor(x); let f = x - i; let k = f * f * (3.0 - 2.0 * f); return mix(hash(vec2f(i % 9.0, s)), hash(vec2f((i + 1.0) % 9.0, s)), k); }
// Tache d'aquarelle : elle s'étend dans le papier, et sa couleur se dépose au bord.
fn bloom(o: ptr<function, Pic>, p: vec2f, s: f32, t: f32, keep: f32, warp: vec2f, base: f32) {
  let h = dice(s, 21u); let g = h.zw; let m = (h.xy - 0.5) * vec2f(ratio() * 0.96, 0.92); let near = p - m + warp * (0.55 + 0.5 * g.x); if (dot(near, near) > base * base * 4.4) { return; } let r = base * loud(s) * (0.55 + 0.9 * g.x) * (0.45 + 0.55 * (1.0 - exp(-t * 1.5)) + 0.06 * min(t, 6.0) / 6.0); let d = length(near) - r; if (d > 0.02) { return; }
  let body = smoothstep(0.004, -0.030, d); let rim = exp(-abs(d + 0.006) * 95.0); let inner = 0.45 + 0.40 * noise(p * 9.0 + s) + 0.18 * smoothstep(-r, 0.0, d); var raw = pigment(select(g.y * 0.89, 0.80 + 0.09 * g.x, g.y > 0.72 && g.y < 0.86)); let col = mix(raw, vec3f(1.0), 0.14); soak(o, mix(vec3f(1.0), col, clamp(inner, 0.0, 1.0)), body * keep); soak(o, col, rim * 0.42 * keep);
}
fn wash(o: ptr<function, Pic>, p: vec2f, s: f32, t: f32, keep: f32, warp: vec2f) {
  let e = gesture(p + warp * 0.20, s, 0.95, 0.08, 0.20); if (!e.on || e.a > slip(0.0, 1.6, t) * 2.2 - 1.0) { return; } let w = 0.085 + 0.05 * hash(vec2f(s, 7.0)); let d = abs(e.c) - w; if (d > 0.0) { return; } let col = pigment(hash(vec2f(s, 8.0)) * 0.62); soak(o, mix(vec3f(1.0), col, 0.30 + 0.30 * noise(vec2f(e.c * 30.0, e.a * 5.0) + s)), smoothstep(0.0, -0.014, d) * keep * smoothstep(1.0, 0.7, abs(e.a))); soak(o, col, exp(-abs(d + 0.004) * 170.0) * 0.30 * keep);
}
// Formes franches : disque, anneau, quartier, triangle, damier, faisceau.
fn shape(o: ptr<function, Pic>, p: vec2f, s: f32, t: f32, keep: f32, base: f32) {
  let h = dice(s, 31u); let g = h.zw; let o_ = p - (h.xy - 0.5) * vec2f(ratio() * 0.90, 0.84); if (dot(o_, o_) > base * base * 16.0) { return; } let r = base * loud(s) * (0.35 + 1.0 * g.x * g.x); let pop = 1.0 - exp(-t * 9.0) * cos(t * 24.0); let e = rot(g.y * 6.28 + u.time * 0.05 * (g.x - 0.5)) * o_ / max(pop, 0.02); if (dot(e, e) > r * r * 5.0) { return; }
  let what = i32(s * 5.0 + h.x * 7.0) % 6; let l = length(e); var d = 9.0; var ink_ = 1.0;
  switch what {
    case 0: { d = l - r; ink_ = 1.0 - 0.85 * smoothstep(r * 0.55 + px(), r * 0.55 - px(), l) * step(0.5, g.y); }
    case 1: { d = abs(l - r) - r * (0.05 + 0.16 * h.y); }
    case 2: { d = max(l - r * 1.35, max(-e.x, -e.y) - 0.0); }
    case 3: { let q = vec2f(abs(e.x), e.y); d = max(q.x * 0.866 + q.y * 0.5, -q.y) - r * 0.62; }
    case 4: { let q = abs(e) - r * 0.80; d = max(q.x, q.y); ink_ = select(0.06, 1.0, (i32(floor(e.x / r * 2.5 + 10.0)) + i32(floor(e.y / r * 2.5 + 10.0))) % 2 == 0); }
    default: { let y = e.y / r * 3.5; d = max(abs(e.x) - r * 1.7, (abs(fract(y) - 0.5) - 0.13) * r / 3.5); d = max(d, abs(e.y) - r * 0.86); }
  }
  let shade = smoothstep(0.022, -0.004, d) * 0.20 * keep; (*o).c *= 1.0 - shade * step(0.0, d); let k = covered(d); if (k > 0.0) { var col = pigment(h.y); if (ink_ < 0.5) { col = pigment(fract(h.y + 0.37)); } lay(o, col * (0.94 + 0.10 * noise(e * 90.0)), k * keep * select(0.92, 0.80, what == 2), 0.55, smoothstep(0.5, 0.0, t)); }
}
@fragment fn fs(in: Out) -> @location(0) vec4f {
  let v = variant(); let p = centre(in.uv); let weave = cloth(p); let beat_ = 60.0 / u.go.z; let part = min(u.shape.w / beat_, 1.0); var o = Pic(vec3f(0.86, 0.835, 0.78), weave, 0.0);
  if (v == 1) { o.c = mix(vec3f(0.80, 0.76, 0.68), u.back.rgb, 0.12); } if (v == 2) { o.c = vec3f(0.93, 0.92, 0.885); } o.c *= 0.88 + 0.20 * weave;
  // Un vieux fond déjà peint, qui glisse très lentement.
  let old = fbm(p * 1.6 + vec2f(u.time * 0.013, 3.0)); if (v != 2) { o.c = mix(o.c, mix(u.second.rgb, u.accent.rgb, old), 0.16 * smoothstep(0.35, 0.65, old)); }
  var warp = vec2f(0.0); if (v == 2) { warp = (vec2f(fbm(p * 4.0 + 1.0), fbm(p * 4.0 + 31.0)) - 0.47) * 0.34; }
  // Du plus ancien au plus récent : les longs gestes et les frappes s'entremêlent.
  let every = select(select(2.7, 1.5, v == 1), 3.4, v == 2); let turn = floor(u.time / every); let inside_ = u.time / every - turn;
  for (var i = 9; i >= 0; i--) {
    let n = turn - f32(i); let t = (u.time - n * every); let keep = smoothstep(10.0, 8.0, f32(i) + inside_); let s = (n % 977.0) + 3.0; let hh = hash(vec2f(s, 5.0));
    if (v == 0) { brush(&o, p, s, t / 1.7, keep, 0.035 + 0.075 * hh, 0.75); } else if (v == 1) { thread(&o, p, s, t, keep); } else if (v == 2) { wash(&o, p, s, t, keep, warp); } else { let e = gesture(p, s, 0.95, 0.05 + 0.16 * hh, 0.02); if (e.on && e.a < slip(0.0, 0.9, t) * 2.1 - 1.0) { let k = covered(abs(e.c) - 0.0022 - 0.006 * hash(vec2f(s, 9.0))); lay(&o, pigment(fract(hh * 3.0)), k * keep, 0.6, 0.0); } }
    // Deux frappes récentes pour chaque geste.
    for (var j = 1; j >= 0; j--) {
      let m = f32(i * 2 + j); let id = (u.subject.w - m + 1024.0) % 1024.0; let age = u.shape.w + m * beat_; let hold = smoothstep(20.0, 16.0, m + part);
      if (v == 0) { if (j == 0) { splat(&o, p, id + 0.5, age, hold, 0.030); } else { brush(&o, p, id + 300.5, age / 0.35, hold, 0.034, 0.30); } } else if (v == 1) { splat(&o, p, id + 0.5, age, hold, 0.070); } else if (v == 2) { bloom(&o, p, id + 0.5, age, hold, warp, 0.115); } else { shape(&o, p, id + 0.5, age, hold, 0.120); }
    }
  }
  // Une lampe rase la toile : elle accroche les reliefs et la peinture fraîche.
  let slope = vec2f(dpdx(o.h), dpdy(o.h)) * u.size.y / 1080.0; let way = normalize(vec2f(cos(u.time * 0.21), 0.75)); let lit = dot(slope, way); let strength = select(select(0.55, 0.40, v == 3), 0.16, v == 2); var c = o.c * (1.0 + clamp(lit * strength, -0.30, 0.42)) + vec3f(1.0, 0.97, 0.92) * o.wet * smoothstep(0.16, 0.7, lit) * 0.30;
  if (v == 2) { c *= 0.965 + 0.06 * weave; } c *= 0.92 + 0.05 * u.energy + 0.06 * u.beat; return dither(c * vignette(in.uv, 0.42), in.uv);
}
