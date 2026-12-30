// Platine du vinyle. Au calme : une table de bois sous une lampe. Quand la main tient le disque, la
// lampe s'éteint et la salle s'allume : projecteurs, faisceaux et étincelles suivent le geste.
// u.view[0] : tours du disque, vitesse, chaleur du scratch, fader. [1] : diamant et doigt, en rayons
// depuis le centre. [2] : disque tenu, âge du dernier changement de sens, glissement, marche.
fn seg(p: vec2f, a: vec2f, b: vec2f) -> f32 { let q = p - a; let e = b - a; return length(q - e * clamp(dot(q, e) / max(dot(e, e), 1e-9), 0.0, 1.0)); }
fn heat() -> f32 { return u.view[0].z; }
fn way() -> f32 { return clamp(u.view[0].y, -3.0, 3.0); }
fn hue_() -> vec3f { return mix(u.second.rgb, u.accent.rgb, smoothstep(-0.15, 0.15, u.view[0].y)); }
fn gleam(c: vec3f) -> vec3f { return c / max(max(c.r, max(c.g, c.b)), 0.2); }
fn flash_() -> f32 { return exp(-u.view[2].y * 9.0) * heat(); }
fn gate_() -> f32 { return mix(0.22, 1.0, u.view[0].w); }
struct Light { warm: vec3f, club: vec3f };
fn lamp_at() -> vec2f { return vec2f(-ratio() * 0.36, 0.60); }
fn spot(i: i32) -> vec2f { let n = f32(i); let a = u.view[0].x * 1.7 + u.time * 0.35 + n * 2.1; return vec2f(cos(a) * ratio() * 0.40, sin(a * 1.13 + n) * 0.42); }
fn spot_color(i: i32) -> vec3f { if (i == 0) { return gleam(u.accent.rgb); } if (i == 1) { return gleam(u.second.rgb); } return gleam(hue_()); }
fn lights(p: vec2f) -> Light {
  let h = heat(); let d = length(p - lamp_at()); var l = Light(vec3f(0.0), vec3f(0.0)); l.warm = (vec3f(1.0, 0.80, 0.56) * (2.0 / (1.0 + d * d * 1.9)) + vec3f(0.13, 0.15, 0.21)) * (0.93 + 0.07 * u.beat) * mix(1.0, 0.10, h);
  if (h > 0.01) { for (var i = 0; i < 3; i++) { let e = p - spot(i); let r = dot(e, e); l.club += spot_color(i) * (exp(-r * 11.0) * 1.5 + 0.10) * (0.55 + 0.9 * band(0.08 + 0.3 * f32(i))); } l.club = (l.club * gate_() + flash_() * 0.9) * h; }
  return l;
}
fn plank(p: vec2f) -> vec3f {
  let y = p.y / 0.262 + 0.37; let i = floor(y); let h = hash2(vec2f(i, 3.0)); let e = abs(fract(y) - 0.5); let q = vec2f(p.x * 1.5 + h.x * 40.0, p.y * 11.0 + i * 5.0); let w = noise(q * vec2f(1.0, 0.7)); let ring = 0.5 + 0.5 * sin((q.y * 1.4 + w * 5.0) * 4.0); let fine = noise(vec2f(p.x * 14.0 + h.y * 9.0, p.y * 420.0));
  var c = mix(vec3f(0.150, 0.075, 0.036), vec3f(0.330, 0.180, 0.088), ring * 0.55 + 0.45 * fine) * (0.80 + 0.35 * h.x); let gap = (0.5 - e) * 0.262; return c * mix(0.25, 1.0, smoothstep(0.0004, 0.0030, gap)) * (1.0 + 0.25 * exp(-abs(gap - 0.0042) * 700.0));
}
// Éclat des sillons sous une lumière : deux ailes opposées, comme sur un vrai disque.
fn wings(a: f32, at: f32, tight: f32) -> f32 { let c = abs(cos(a - at)); return pow(c, tight) + 0.16 * pow(c, 5.0); }
fn record(q: vec2f, r: f32, size: f32, l: Light, p: vec2f) -> vec3f {
  let f = px(); let k = r / size; let a = atan2(q.y, q.x); let turned = a + u.view[0].x * TAU; let kind = variant(); let h = heat();
  // Cire, plages gravées et silences entre les titres.
  let wax = select(vec3f(0.017, 0.017, 0.020), gleam(u.accent.rgb) * gleam(u.accent.rgb) * 0.30 + 0.010, kind == 1); let cut = 1.0 / max(1.0, f * 520.0); var groove = noise(vec2f(k * 150.0, 2.0)) * 0.55 + noise(vec2f(k * 520.0, 7.0)) * 0.45 * cut; let part = abs(fract(k * 8.3 + 0.30) - 0.5); let gap = smoothstep(0.482, 0.492, part) * step(0.47, k) * step(k, 0.95); let blank = max(smoothstep(0.958, 0.966, k), smoothstep(0.440, 0.430, k)); groove = mix(groove, 0.15, max(gap, blank)); let wave_ = noise(vec2f(cos(turned), sin(turned)) * 3.0 + k * 9.0) - 0.5;
  let to = lamp_at() - (p - q); let w1 = wings(a + wave_ * 0.10, atan2(to.y, to.x), 26.0); let rough = 0.30 + 1.15 * groove + 0.8 * gap; var c = wax * (l.warm * 0.85 + l.club * 0.7 + 0.04); c += l.warm * w1 * rough * 0.20;
  if (h > 0.01) { for (var i = 0; i < 3; i++) { let e = spot(i) - (p - q); c += spot_color(i) * wings(a - wave_ * 0.12, atan2(e.y, e.x), 34.0) * rough * 0.42 * h * gate_(); } }
  // Les bandes courent dans les sillons : graves au bord, aigus au centre.
  let v = band(clamp((0.96 - k) / 0.54, 0.0, 1.0)); let line = 0.35 + 0.65 * smoothstep(0.35, 0.9, noise(vec2f(k * 90.0, 4.0))); let col = tint(clamp((0.96 - k) / 0.54, 0.0, 1.0)); c += col * v * v * line * (0.055 + 0.16 * h * gate_()) * (1.0 - blank);
  // Traînée du diamant : elle part du côté où tourne le disque.
  let n = u.view[1].xy * size; let nr = length(n) / size; let na = atan2(n.y, n.x); let s = select(-1.0, 1.0, way() >= 0.0); let back = fract((na - a) * s / TAU); let long_ = exp(-back * (7.0 - 5.6 * h) / (0.12 + abs(way()))); let wide = exp(-abs(k - nr) * mix(260.0, 34.0, h)) + 0.5 * exp(-abs(k - nr) * 700.0); c += gleam(hue_()) * long_ * wide * (0.10 + 1.0 * h) * (0.35 + 0.65 * noise(vec2f(k * 420.0, 1.0))) * gate_() * min(abs(way()) * 2.0, 1.0);
  // Poussières et repère de DJ : ils tournent avec le disque.
  let cell = vec2f(turned / TAU * 46.0, k * 13.0); let hh = hash2(vec2f(floor(cell.x) - 46.0 * floor(floor(cell.x) / 46.0), floor(cell.y))); let dust = length((fract(cell) - 0.25 - 0.5 * hh) * vec2f(TAU * k / 46.0, 1.0 / 13.0)) * size; c += (l.warm + l.club) * 0.20 * step(0.80, hh.x) * smoothstep(0.0011, 0.0003, dust); let m = rot(-u.view[0].x * TAU) * q / size; let tape = box(m - vec2f(0.0, 0.405), vec2f(0.013, 0.026), 0.004); c = mix(c, vec3f(0.93, 0.92, 0.86) * (l.warm * 0.62 + l.club * 0.55 + 0.03), smoothstep(f, -f, tape * size));
  // Bord poli.
  c += (l.warm * 0.10 + l.club * 0.16) * smoothstep(0.012, 0.0, abs(k - 0.990)) * (0.4 + w1 * 2.0); return c;
}
fn knob_(c0: vec3f, d: f32, col: vec3f, f: f32) -> vec3f { return mix(c0, col, smoothstep(f, -f, d)); }
fn body(c0: vec3f, p: vec2f, mid: vec2f, half_: vec2f, at: vec2f, size: f32, l: Light) -> vec3f {
  let f = px(); let q = p - mid; let e = box(q, half_, 0.022); var c = c0; if (e > f) { return c; } let k = size / 0.4136; let sum = l.warm + l.club;
  // Cadre de noyer, puis dessus de métal brossé.
  let side = plank(q.yx * 1.7 + 9.0) * 1.5; let edge = smoothstep(-0.006, 0.0, e); c = mix(c, side * sum * (0.80 + 0.6 * edge * smoothstep(-0.3, 0.6, q.y - q.x * 0.5)), covered(e)); let inner = e + 0.016 * k; if (inner > f) { return c; } let brush = noise(vec2f(q.x * 5.0, q.y * 640.0)) * 0.6 + noise(vec2f(q.x * 19.0, q.y * 1500.0)) * 0.4; let dl = p - lamp_at(); var top = vec3f(0.062, 0.063, 0.068) * (0.72 + 0.56 * brush) * sum * 1.25 + l.warm * 0.055 * brush * exp(-dl.x * dl.x * 4.0) + l.club * 0.05 * brush; top *= 0.55 + 0.45 * smoothstep(0.0, -0.010, inner); let rad = length(p - at); top *= 1.0 - 0.55 * exp(-max(rad - size * 1.035, 0.0) * 34.0);
  // Couronne de diodes autour du plateau : une par bande.
  let ang = atan2(p.y - at.y, p.x - at.x) / TAU; let n = 120.0; let id = (floor(ang * n) + 0.5) / n; let v = loopband(id + 0.25); let ring = vec2f((ang - id) * TAU * size * 1.092, rad - size * 1.092); let led = box(ring, vec2f(0.0042, 0.0024) * k, 0.0014) ; let lit = smoothstep(0.10, 0.75, v); let ledc = mix(tint(1.0 - abs(fract(id + 0.25) * 2.0 - 1.0)), gleam(hue_()), heat()); top = mix(top, vec3f(0.020) + ledc * (0.05 + 1.25 * lit) * gate_(), smoothstep(f, -f, led)); top += ledc * lit * exp(-abs(ring.y) * 95.0 / k) * 0.13 * gate_();
  // Bouton marche, touches de vitesse et glissière.
  let low = vec2f(-half_.x, -half_.y); let b = q - low - vec2f(0.075, 0.070) * k; let bd = box(b, vec2f(0.034, 0.024) * k, 0.006 * k); top *= 1.0 - 0.5 * exp(-max(bd, 0.0) * 160.0); top = knob_(top, bd, vec3f(0.20, 0.20, 0.21) * sum * (0.8 + 9.0 * b.y / k * 0.6), f); let on = u.view[2].w; let lamp = length(b - vec2f(0.0, 0.0)) - 0.0060 * k; top = knob_(top, lamp, mix(vec3f(0.06, 0.02, 0.02), gleam(u.accent.rgb) * 1.3, on), f); top += gleam(u.accent.rgb) * on * exp(-max(lamp, 0.0) * 110.0) * 0.16; for (var i = 0; i < 2; i++) { let t = b - vec2f(0.058 + 0.030 * f32(i), -0.012) * k; let d = box(t, vec2f(0.0105, 0.0075) * k, 0.002 * k); top = knob_(top, d, vec3f(0.17) * sum * (0.9 + 20.0 * t.y), f); if (i == 0) { top = knob_(top, length(t) - 0.0024 * k, gleam(u.second.rgb) * 1.1, f); } }
  let g = q - vec2f(half_.x - 0.046 * k, -0.045 * k); let slot = box(g, vec2f(0.0034, 0.150) * k, 0.003 * k); if (g.x > -0.04 * k) { let tick = abs(fract(g.y / (0.025 * k)) - 0.5); top = mix(top, sum * 0.34, smoothstep(0.465, 0.485, tick) * step(abs(g.y), 0.151 * k) * step(abs(abs(g.x) - 0.0155 * k), 0.0040 * k) * 0.8); top = knob_(top, slot, vec3f(0.006), f); let pull = clamp(way() - 1.0, -1.0, 1.0) * 0.10 * k * heat(); let cap = box(g - vec2f(0.0, -pull), vec2f(0.0155, 0.0095) * k, 0.003 * k); top *= 1.0 - 0.45 * exp(-max(cap, 0.0) * 190.0) * step(0.0, cap); top = knob_(top, cap, mix(vec3f(0.23), vec3f(0.75), step(abs(g.y + pull), 0.0011 * k)) * sum * (1.0 + 26.0 * (g.y + pull)), f); }
  // Vis aux quatre coins.
  let s = abs(q) - half_ + vec2f(0.034) * k; let sr = length(s); if (sr < 0.012 * k) { let m = rot(0.7 + q.x * 3.0) * s; top = mix(top, vec3f(0.30) * sum * (0.75 + 30.0 * s.y), smoothstep(f, -f, sr - 0.0068 * k)); top = mix(top, vec3f(0.02), smoothstep(f, -f, min(box(m, vec2f(0.0046, 0.0008) * k, 0.0), box(m, vec2f(0.0008, 0.0046) * k, 0.0)))); }
  c = mix(c, top, smoothstep(f, -f, inner)); return c;
}
// Plateau d'aluminium : ses points semblent immobiles quand le disque tourne à la bonne vitesse.
fn rim(p: vec2f, at: vec2f, r: f32, size: f32, l: Light) -> vec3f { let k = r / size; let q = p - at; let a = atan2(q.y, q.x); let to = lamp_at() - at; let sum = l.warm + l.club; var c = vec3f(0.36, 0.37, 0.39) * sum * (0.42 + 0.9 * wings(a, atan2(to.y, to.x), 8.0)); let n = 150.0; let row = (k - 1.012) / 0.0185; let t = fract((a / TAU + u.view[2].z) * n + 0.5 * floor(row)) - 0.5; let d = length(vec2f(t * TAU / n * k, (fract(row) - 0.5) * 0.0185)) * size; let blur = clamp(abs(way() - 1.0) * 0.35, 0.0, 0.8); let on = smoothstep(px(), -px(), d - 0.0050 * size) * step(0.0, row) * step(row, 2.0); c = mix(c, vec3f(0.028), on * (1.0 - blur)); let z = q - vec2f(-0.76, -0.70) * size; return c + vec3f(1.0, 0.16, 0.08) * exp(-length(z) * 15.0) * (0.9 - 0.6 * on) * u.view[2].w; }
fn line_(p: vec2f, a: vec2f, dir: vec2f) -> f32 { let q = p - a; let t = dot(q, dir); if (t < 0.0) { return 9.0; } return abs(q.x * dir.y - q.y * dir.x); }
@fragment fn fs(in: Out) -> @location(0) vec4f {
  var p = centre(in.uv); p.y = -p.y; let f = px(); let h = heat(); let tall = min(1.0, ratio() * 0.75) * 0.94; let half_ = vec2f(tall * 0.680851, tall * 0.5); let size = tall * 0.44; let at = vec2f(-0.16 * half_.x, 0.0); let mid = vec2f(0.0); let tip = at + u.view[1].xy * size; let q = p - at; let r = length(q); let l = lights(p); var c: vec3f;
  if (r < size - f) { c = record(q, r, size, l, p); } else {
    // Table, ombre du meuble, meuble, plateau.
    let e = box(p - mid, half_, 0.022); if (e > -f) { let sh = box(p - mid - vec2f(0.020, -0.026), half_, 0.03); c = plank(p) * (l.warm + l.club) * (1.0 - 0.72 * exp(-max(sh, 0.0) * 26.0)); c += (l.warm * 0.05 + l.club * 0.10) * noise(vec2f(p.x * 3.0, p.y * 90.0)) * exp(-length(p - lamp_at()) * 1.3); } c = body(c, p, mid, half_, at, size, l); let edge = r - size * 1.052; if (edge < f) { c = mix(c, rim(p, at, r, size, l), smoothstep(f, -f, edge)); c *= mix(1.0, 0.35, smoothstep(size * 1.012, size, r)); } if (r < size + f) { c = mix(c, record(q, r, size, l, p), smoothstep(f, -f, r - size)); }
  }
  // Doigt posé sur le disque.
  if (u.view[2].x > 0.5) { let d = length(p - at - u.view[1].zw * size); let col = gleam(hue_()); c += col * (exp(-d * 34.0) * 0.55 + exp(-abs(d - 0.040 - 0.012 * u.bass) * 260.0) * 0.8 + exp(-abs(fract(u.time * 1.6) * 0.12 - d) * 190.0) * 0.35 * (1.0 - fract(u.time * 1.6))) ; }
  if (h > 0.01) {
    let col = gleam(hue_()); let s = select(-1.0, 1.0, way() >= 0.0);
    // Onde de choc à chaque changement de sens.
    let age = u.view[2].y; let wave_ = abs(r - size * (1.0 + age * 2.4)); c += col * exp(-wave_ * 46.0) * exp(-age * 4.5) * h * 0.9;
    // Étincelles arrachées par le diamant.
    let n = p - tip; if (dot(n, n) < 0.09) { let out_ = normalize(tip - at); let along = vec2f(out_.y, -out_.x) * s; let push = min(abs(way()), 2.5); for (var i = 0; i < 14; i++) { let w = hash2(vec2f(f32(i), 5.0)); let t = fract(u.time * (1.6 + 1.4 * w.x) + w.y); let dir = normalize(along * (0.6 + w.x) + out_ * (w.y - 0.45) * 1.3); let tip = dir * t * (0.05 + 0.11 * push) * (0.5 + w.x); let d = seg(n, tip * 0.80, tip); c += mix(vec3f(1.0, 0.86, 0.6), col, t) * exp(-d * 900.0) * (1.0 - t) * h * push * 1.3 * u.view[0].w; } c += col * exp(-length(n) * 40.0) * h * push * 0.45 * u.view[0].w; }
    // Fumée et faisceaux.
    let haze = fbm(p * 2.1 + vec2f(u.time * 0.06, -u.time * 0.03) + vec2f(u.view[0].x * 0.15, 0.0)); var beams = vec3f(0.0); for (var i = 0; i < 6; i++) { let j = f32(i); let left = select(1.0, -1.0, i % 2 == 0); let from_ = vec2f(left * ratio() * 0.5, 0.56); let a = -1.5708 - left * (0.35 + 0.30 * floor(j * 0.5) + 0.38 * sin(u.view[0].x * TAU * 0.55 + j * 0.9 + u.time * 0.2)); let d = line_(p, from_, vec2f(cos(a), sin(a))); beams += spot_color(i % 3) * (exp(-d * 520.0) * 0.75 + exp(-d * 42.0) * 0.10) * (0.35 + 0.9 * band(0.1 + 0.12 * j)); } c += beams * (0.30 + 1.1 * haze) * h * gate_(); c += (l.club * 0.10 + col * 0.03) * smoothstep(0.35, 0.85, haze) * h;
  }
  return dither(film(c * 1.65) * vignette(in.uv, 0.45), in.uv);
}
