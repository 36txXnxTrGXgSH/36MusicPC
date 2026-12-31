// Des affiches sur un mur : elles se collent de haut en bas, se décollent par un coin, tombent. La
// scène qui s'en sert fournit `sheet(q, id, f)` : ce qui est imprimé, `q` de (0, 0) en haut à gauche à
// (1, 1), `f` la taille d'un point de l'écran.
fn ink(d: f32, w: f32) -> f32 { return smoothstep(w, -w, d); }
// Briques et crépi, vieux papiers arrachés, coulures.
fn bricks(p: vec2f) -> vec3f {
  let v = p * vec2f(8.6, 25.0); let row = floor(v.y); let q = vec2f(v.x + 0.5 * (row - 2.0 * floor(row * 0.5)), v.y); let id = vec2f(floor(q.x), row); let e = abs(fract(q) - 0.5); let h = hash2(id); let joint = smoothstep(0.455, 0.490, max(e.x + 0.030, e.y + 0.0)) ;
  var c = mix(vec3f(0.36, 0.17, 0.125), vec3f(0.47, 0.25, 0.18), h.x) * (0.78 + 0.34 * noise(p * vec2f(70.0, 110.0)) ) * (0.88 + 0.20 * h.y); c = mix(c, vec3f(0.42, 0.39, 0.36) * (0.8 + 0.3 * noise(p * 160.0)), joint);
  let plaster_ = smoothstep(0.52, 0.56, fbm(p * 2.4 + 7.0)); c = mix(c, vec3f(0.50, 0.48, 0.45) * (0.82 + 0.25 * noise(p * 45.0)), plaster_ * 0.85); let scrap = smoothstep(0.605, 0.615, noise(p * vec2f(7.0, 5.0) + 31.0) + 0.10 * noise(p * 60.0)); c = mix(c, vec3f(0.66, 0.62, 0.54) * (0.85 + 0.2 * noise(p * vec2f(200.0, 30.0))), scrap * 0.8);
  return c * (0.80 + 0.28 * noise(vec2f(p.x * 26.0, p.y * 1.4)));
}
// Une affiche vue de face : place (centre), demi-taille, penchant, instants de pose et de chute.
struct Sheet { at: vec2f, half_: vec2f, lean: f32, id: f32, z: f32, laid: f32, fall: f32, lift: f32, corner: f32 };
// Ce qu'on en voit au point `p`. `d` : distance à son bord ; `kind` : 1 l'image, 2 son dos replié, 3 le
// rouleau qu'on déroule ; `s` : épaisseur de l'ombre du pli.
struct Look { d: f32, q: vec2f, kind: i32, s: f32 };
fn peek(p: vec2f, a: Sheet) -> Look {
  var e = p - a.at; var lean = a.lean; if (a.fall > 0.0) { let t = a.fall; e += vec2f(0.10 * sin(t * 2.6 + a.id) * t, 0.10 * t + 1.35 * t * t); lean += (hash(vec2f(a.id, 6.0)) - 0.5) * 2.2 * t * t + 0.10 * sin(t * 8.0); }
  // Hors de portée, ombre comprise.
  let reach_ = length(a.half_) + 0.08; if (dot(e, e) > reach_ * reach_) { return Look(9.0, vec2f(0.0), 1, 0.0); }
  e = rot(lean) * e; let q = vec2f(e.x, -e.y); var d = box(q, a.half_, 0.0015);
  // Le bord inférieur se déroule sous le balai du colleur.
  if (a.laid < 1.0) { let y = -a.half_.y + 2.0 * a.half_.y * a.laid; let r = 0.016; let roll = box(q - vec2f(0.0, y + r * 0.6), vec2f(a.half_.x * 1.01, r), 0.004); if (roll < 0.0 && a.laid > 0.0) { return Look(roll, vec2f(0.5, clamp((q.y - y) / r * 0.5 + 0.2, 0.0, 1.0)), 3, 0.0); } d = max(d, q.y - y); return Look(d, q / a.half_ * 0.5 + 0.5, 1, 0.0); }
  if (a.lift > 0.004) {
    // Un coin se replie : ce qui dépasse le pli revient par-dessus, à l'envers.
    let c = vec2f(select(1.0, -1.0, a.corner < 0.5), select(-1.0, 1.0, fract(a.corner * 2.0) < 0.35)) * a.half_; let n = normalize(-c * vec2f(1.0, 0.75 + 0.5 * a.corner)); let s = dot(q - c, n) - a.lift; if (s < 0.0) { return Look(max(d, -s), q / a.half_ * 0.5 + 0.5, 1, 0.0); }
    let m = q - 2.0 * s * n; let back_ = box(m, a.half_, 0.0015); if (back_ < 0.0 && s < a.lift * 1.02) { return Look(max(back_, -s), m / a.half_ * 0.5 + 0.5, 2, s / a.lift); } return Look(d, q / a.half_ * 0.5 + 0.5, 1, smoothstep(0.045, 0.0, max(back_, 0.0)) * step(s, a.lift * 1.02 + 0.045));
  }
  return Look(d, q / a.half_ * 0.5 + 0.5, 1, 0.0);
}
// Le papier : plis de colle, grain, humidité de la pose. `wet` : 1 juste après le balai.
fn paper(c: vec3f, q: vec2f, id: f32, half_: vec2f, wet: f32) -> vec3f {
  let e = q * half_ * 2.0; let w = noise(e * vec2f(14.0, 5.0) + id * 7.0); let crease = smoothstep(0.035, 0.0, abs(w - 0.5)) * step(0.45, noise(e * 4.0 + id)); let g = noise(e * 26.0 + id * 3.0); var s = c * (0.90 + 0.14 * g) * (1.0 - 0.16 * crease) + 0.07 * crease * smoothstep(0.47, 0.50, w);
  let folds = min(abs(fract(q.y * 2.0 + 0.5) - 0.5) / 2.0 * half_.y * 2.0, abs(q.x - 0.5) * half_.x * 2.0); s *= 1.0 - 0.10 * exp(-folds * 420.0); s = s * (1.0 - 0.18 * wet) + vec3f(0.30) * wet * smoothstep(0.62, 0.80, noise(e * vec2f(9.0, 60.0) + id)); return s * (0.90 + 0.10 * smoothstep(0.0, 0.03, min(min(q.x, 1.0 - q.x) * half_.x, min(q.y, 1.0 - q.y) * half_.y)));
}
fn face_of(l: Look, a: Sheet, f: f32) -> vec3f {
  if (l.kind == 3) { let y = l.q.y; return vec3f(0.86, 0.83, 0.76) * (0.45 + 0.75 * sin(clamp(y, 0.0, 1.0) * 3.14159)); }
  if (l.kind == 2) { let k = clamp(l.s, 0.0, 1.0); return vec3f(0.80, 0.77, 0.70) * (0.50 + 0.62 * sin(3.14159 * pow(k, 0.45) * 0.86) + 0.10 * k) * (0.94 + 0.08 * noise(l.q * 80.0)); }
  let age = clamp((a.laid - 1.0) * 0.4, 0.0, 1.0); return paper(sheet(l.q, a.id, f / a.half_.y * 0.5), l.q, a.id, a.half_, exp(-age * 6.0)) * (1.0 - 0.45 * l.s);
}
// Un mur de rue couvert d'affiches : chaque case en change à son tour.
const TURN = 7.0;
// Affiche d'une case du mur ; `old` : celle qui était là avant.
// Une case change-t-elle en ce moment ? `falls` : et son ancienne affiche tombe-t-elle ?
fn changing(id: vec2f, falls: bool) -> bool { let h = hash2(id * 1.7 + 3.0); let n = u.eye.x + floor(h.x * TURN) + 70.0; let turn = floor(n / TURN); return n - TURN * turn < 0.5 && (!falls || hash2(vec2f(turn - 1.0, h.y * 40.0) + id).y > 0.52); }
fn slot(id: vec2f, old: bool) -> Sheet {
  let h = hash2(id * 1.7 + 3.0); let g = hash2(id * 2.3 + 11.0); let n = u.eye.x + floor(h.x * TURN) + 70.0; let age = n - TURN * floor(n / TURN); let turn = floor(n / TURN) - select(0.0, 1.0, old); let who = 1100.0 + turn * 3.0 + 4.0 * id.x + 5.0 * id.y; let k = hash2(vec2f(turn, h.y * 40.0) + id);
  let at = vec2f((id.x + 0.5 * f32(i32(abs(id.y)) % 2)) * 0.355 + (k.x - 0.5) * 0.05, id.y * 0.475 + 0.235 + (k.y - 0.5) * 0.05); let half_ = vec2f(0.182, 0.260) * (0.90 + 0.20 * k.x); let torn = k.y > 0.52; var s = Sheet(at, half_, (k.x - 0.5) * 0.10, who, -age * 2.0 + h.y, 9.0, 0.0, 0.0, k.x);
  let t = since(); if (old) { s.z -= 14.0; if (age < 0.5 && torn) { s.fall = max(t - 0.05, 0.001); s.z += 40.0; } return s; }
  if (age < 0.5) { let start = select(0.0, 0.55, torn); s.laid = clamp((t - start) / 0.62, 0.0, 1.0); if (s.laid >= 1.0) { s.laid = 1.0 + t - start - 0.62; } s.z += 20.0; } else { let wind = 0.5 + 0.5 * sin(u.time * 2.1 + h.x * 30.0); s.lift = max(age - 2.5, 0.0) * 0.020 * (0.75 + 0.5 * k.y) + step(2.5, age) * (0.012 * wind + 0.030 * u.up.x * u.look.y) * (0.4 + 0.2 * age); }
  return s;
}
// Case du mur, parmi celles qui peuvent couvrir ce point : deux par rangée, en montant.
fn place_of(p: vec2f, row0: f32, i: i32) -> vec2f { let row = row0 + f32(i / 2); let odd = 0.5 * f32(i32(abs(row)) % 2); return vec2f(ceil(p.x / 0.355 - odd - 0.69) + f32(i % 2), row); }
fn street(p: vec2f) -> vec3f {
  let f = px(); var top = Look(9.0, vec2f(0.0), 0, 0.0); var next = top; var a = Sheet(vec2f(0.0), vec2f(1.0), 0.0, 0.0, -99.0, 9.0, 0.0, 0.0, 0.0); var b = a; var over: array<vec2f, 4>;
  // Au plus deux colonnes et deux rangées peuvent couvrir un point. Une affiche qui tombe vient de plus haut.
  let row0 = ceil((p.y - 0.565) / 0.475); let fresh_ = since() < 1.3; let count = select(4, select(8, 14, fresh_ && since() > 0.25), fresh_);
  // Sous elles, seules comptent les anciennes affiches des cases qui changent : elles se comptent sur une main. Plus haut, seules celles qui tombent.
  var found: array<vec2f, 6>; var many = 0; if (fresh_) { for (var i = 0; i < count - 4; i++) { let id = place_of(p, row0, i); if (many < 6 && changing(id, i > 3)) { found[many] = id; many++; } } }
  for (var i = 0; i < 4 + many; i++) {
    let old = i > 3; var id: vec2f; if (old) { id = found[i - 4]; } else { id = place_of(p, row0, i); } let s = slot(id, old);
    if (s.laid <= 0.0) { if (!old) { over[i] = vec2f(-99.0, 9.0); } continue; }
    let l = peek(p, s); if (!old) { over[i] = vec2f(s.z, l.d); } if (l.d < f * 0.6) { if (s.z > a.z) { b = a; next = top; a = s; top = l; } else if (s.z > b.z) { b = s; next = l; } }
  }
  var shade = 0.0; for (var i = 0; i < 4; i++) { if (over[i].x > a.z + 0.01) { shade = max(shade, smoothstep(0.022, 0.0, over[i].y) * 0.42); } }
  let full = a.z > -90.0 && top.d < -f; var c = vec3f(0.0); if (!full) { if (b.z > -90.0) { c = face_of(next, b, f); if (next.d > -f) { c = mix(bricks(p), c, covered(next.d)); } } else { c = bricks(p); } } if (a.z > -90.0) { c = mix(c, face_of(top, a, f), select(covered(top.d), 1.0, full)); } c *= 1.0 - shade;
  // Le réverbère respire avec la musique ; de temps en temps, des phares balaient le mur.
  let lamp = p - vec2f(-0.30, 0.62); var light = vec3f(0.20, 0.22, 0.32) + vec3f(1.0, 0.80, 0.54) * 1.10 * exp(-dot(lamp, lamp) * vec2f(1.15, 0.0).x) * (0.90 + 0.12 * u.beat); light += mix(u.accent.rgb, u.second.rgb, 0.5 + 0.5 * sin(u.time * 0.4)) * 0.30 * exp(-length(p - vec2f(ratio() * 0.45, -0.35)) * 1.8) * (0.5 + 0.8 * u.energy); let car = (fract(u.time * 0.045) * 3.0 - 1.0) * ratio(); light += vec3f(0.95, 0.96, 1.0) * 0.45 * exp(-pow((p.x + p.y * 0.35 - car) * 2.6, 2.0)); return c * light * 1.15;
}
