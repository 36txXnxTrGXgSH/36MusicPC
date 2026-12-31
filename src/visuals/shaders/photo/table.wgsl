// Table de jeu : une carte quitte la main, passe devant l'écran et se pose au milieu du tapis. La vue
// plonge sur elle et y reste le temps de son effet (`poses.wgsl`), puis on revient à la main et une
// nouvelle carte est piochée. Aucune carte ne suit la musique : seul le cercle du tapis le fait.
const HALF = vec2f(0.285, 0.40);
struct Pose { c: vec3f, r: vec3f, t: vec3f };
struct Hit { s: f32, q: vec2f, face: f32 };
// Rencontre d'un rayon et d'une carte : distance, place sur la carte (haut négatif), côté vu.
fn meet(ro: vec3f, rd: vec3f, m: Pose) -> Hit {
  let n = cross(m.t, m.r); let k = dot(rd, n); let s = dot(m.c - ro, n) / select(k, 1e-4, abs(k) < 1e-4); let h = ro + rd * s - m.c;
  return Hit(select(s, 1e3, s < 0.02), vec2f(dot(h, m.r), -dot(h, m.t)), step(k, 0.0));
}
fn between(a: Pose, b: Pose, k: f32) -> Pose {
  let r = normalize(mix(a.r, b.r, k)); let t0 = mix(a.t, b.t, k); return Pose(mix(a.c, b.c, k), r, normalize(t0 - r * dot(t0, r)));
}
// Ordre dans lequel les cinq places de la main sont jouées, et tirage de la carte qui s'y trouve.
fn slot(n: f32) -> f32 { return f32(i32(n * 2.0 + 2.0) % 5); }
fn drawn(s: f32, n: f32) -> f32 { let turn_ = f32((i32(s) + 3) * 3 % 5); return floor((n + 5.0 - turn_) / 5.0) * 5.0 + s; }
fn print(q: vec2f, id: f32, main_: bool, tall: f32) -> vec3f {
  let d = box(q, HALF, 0.022); var pic: vec3f;
  if (main_) { pic = crop(q / (HALF * 1.94), HALF.x / HALF.y, heart(), 1.0, tall); } else { pic = tile(floor(hash(vec2f(id, 3.0)) * 16.0), q / 0.776 + 0.5, tall); }
  let fine = px() / max(tall, 0.05) * 0.8; return mix(pic, vec3f(0.93, 0.92, 0.88), smoothstep(-0.0125 - fine, -0.0125 + fine, d));
}
fn back(q: vec2f) -> vec3f {
  let d = box(q, HALF, 0.022); let g = abs(fract(vec2f(q.x + q.y, q.x - q.y) * 13.0) - 0.5); let net = smoothstep(0.10, 0.04, min(g.x, g.y));
  return mix(mix(u.back.rgb * 0.4 + tint(0.2) * 0.30, tint(0.8) * 0.85, net), vec3f(0.93, 0.92, 0.88), smoothstep(-0.026, -0.022, d));
}
fn effect(v: View) -> vec3f {
  let p = centre(v.uv); let n = u.eye.x; let s = since(); let left = select(until(), 9.0, u.eye.w < 0.5 && s < 0.4);
  let fly = left < 1.30; let away = slip(1.30, 0.80, left); let fall = pow(clamp(1.0 - left / 0.74, 0.0, 1.0), 1.7);
  // La première carte est jouée après l'arrivée de l'image : avant, la main est au repos.
  let landed = u.eye.w > 0.5; let main_ = i32(u.eye.w) % 2 == 1; let look = select(select(0.0, 1.0 - slip(GONE - 0.5, GONE + 0.5, s), landed), fall, left < 0.74);
  let hand0 = vec3f(0.10 * sin(u.time * 0.21), 1.12 + 0.03 * sin(u.time * 0.34), -1.95); let hit_ = select(0.0, exp(-s * 8.0), landed);
  var ro = mix(hand0, vec3f(0.0, 1.36 - 0.016 * min(s, 6.0) * look, -0.30), look); let fw0 = normalize(vec3f(0.0, 0.17, 0.10) - hand0);
  // La vue suit la carte pendant sa chute.
  let aim = mix(mix(vec3f(0.0, 0.17, 0.10), vec3f(0.0, 0.0, 0.015), look), mix(hand0 + fw0 * 0.66, vec3f(0.0), fall), select(0.0, sin(3.14159 * look), left < 0.74));
  let fw = normalize(aim - ro); let ri = normalize(cross(vec3f(0.0, 1.0, 0.0), fw)); let up_ = cross(fw, ri);
  let lens = 1.25; let rd = normalize(fw * lens + ri * p.x - up_ * p.y);
  let ri0 = normalize(cross(vec3f(0.0, 1.0, 0.0), fw0)); let up0 = cross(fw0, ri0); let hc = hand0 + fw0 * 1.02 - up0 * (0.33 + 1.1 * look);
  let kind = i32(u.side.w + 0.5); let show_ = landed && s < GONE + 1.2;

  // La main, du dessus vers le fond : là où elle cache tout, rien d'autre n'est calculé.
  let next = slot(n + 1.0); let mine = slot(n); let hp = Pose(hc, ri0, up0); let pivot = vec2f(0.0, 0.95); let pick_ = select(1.0, slip(GONE + 0.55, GONE + 1.3, s), landed); let open = 0.22;
  let hm = meet(ro, rd, hp); var shade = 1.0; var dim = 1.0; var top = -1.0; var tq = vec2f(0.0); var td = 9.0; var low_ = -1.0; var lq = tq; let fine = px() * hm.s / lens;
  if (look < 0.98) {
    for (var i = 4; i >= 0; i--) {
      let k = f32(i); if ((k == next && fly) || (k == mine && pick_ < 1.0)) { continue; }
      let o = rot(-(k - 2.0) * open) * (hm.q - pivot) + pivot; let d = box(o, HALF * 0.80, 0.018);
      let on = d < 0.75 * fine; if (on && top >= 0.0) { low_ = k; lq = o; break; }
      if (on) { top = k; tq = o; td = d; shade = dim; dim = 1.0; if (d < -0.5 * fine) { break; } }
      dim *= 1.0 - 0.45 * exp(-max(box(o - vec2f(0.0, 0.010), HALF * 0.80, 0.018), 0.0) * 26.0);
    }
  }
  let edge = clamp(0.5 - td / fine, 0.0, 1.0); let bare = top < 0.0 || edge < 1.0;

  let spin = 0.16 * (hash(vec2f(n, 9.0)) - 0.5); let turned = mat2x2f(cos(spin), -sin(spin), sin(spin), cos(spin));
  // Le tapis, sa lumière et le cercle où la carte se pose.
  let ground = -ro.y / min(rd.y, -0.001); let at = (ro + rd * ground).xz; let l = length(at); var c = vec3f(0.0);
  let deck = Pose(vec3f(1.02, 0.07, 0.10), vec3f(0.97, 0.0, 0.24), vec3f(-0.24, 0.0, 0.97));
  if (bare) {
  let grain = noise(at * 170.0) * 0.5 + noise(at * 61.0) * 0.5;
  let cloth = mix(vec3f(0.015, 0.115, 0.075), u.back.rgb * 0.5 + tint(0.35) * 0.10, 0.40); let lamp = exp(-l * l * 0.42) * 1.10 + 0.10;
  c = cloth * (0.72 + 0.5 * grain) * lamp * 1.9; let ang = fract(atan2(at.x, at.y) / TAU + 1.0); let line = px() * ground * 0.9 + 0.0015;
  let ray = loopband(ang) * 0.20 * v.force; let teeth = smoothstep(0.34, 0.26, abs(fract(ang * 72.0) - 0.5));
  c += tint(ang) * (smoothstep(line, 0.0, abs(l - 0.60)) * 0.8 + teeth * smoothstep(0.004, -0.004, abs(l - 0.63 - ray * 0.5) - ray * 0.5) * 0.42) * lamp;
  c += vec3f(1.0, 0.82, 0.45) * smoothstep(line, 0.0, abs(l - 1.28)) * 0.30 * lamp; if (l > 1.6) { c = mix(far(v.uv) * 0.34 + tint(0.5) * 0.015, c, exp(-(l - 1.6) * 0.62)); }
  if (show_) {
    let q = turned * (at * vec2f(1.0, -1.0)); let d = box(q, HALF, 0.022); let f = px() * ground / lens;
    c = under(kind, q, d, s, n, c, f); let wave_ = abs(l - 0.42 - s * 1.5); c += tone(kind) * exp(-wave_ * 16.0) * hit_ * 0.55;
    // La carte posée, prise dans son effet.
    if (s < GONE && d < 0.30) {
      var left_ = 1.0; var glow = 0.0; if (kind == 0) { let b = burnt(q, n, burning(s)) + step(s, 2.0); left_ = smoothstep(-0.004, 0.004, b); glow = exp(-abs(b) * 42.0) * alive(s); }
      else { let t = clamp((s - LEAVE) / (GONE - LEAVE), 0.0, 1.0); if (t > 0.0) { let b = leave(kind, q, d, n) - t * 1.04 + 0.02; left_ = smoothstep(-0.008, 0.008, b); glow = exp(-abs(b) * 26.0) * smoothstep(0.0, 0.1, t); } }
      c *= 1.0 - 0.50 * exp(-max(d, 0.0) * 34.0) * left_ * (1.0 - step(d, 0.0)) * (1.0 - slip(LEAVE, GONE, s)); let on = clamp(0.5 - d / f, 0.0, 1.0);
      if (on > 0.0) {
        let tall = 0.80 * lens / ground; var pic = print(bend(kind, q, s), drawn(slot(n), n - 1.0), main_, tall); if (kind != 0) { pic = worn(kind, q, d, s, n, pic, f); } else { let b = burnt(q, n, burning(s)); pic *= 1.0 - 0.94 * smoothstep(0.17, 0.02, b) * alive(s) * step(2.0, s); }
        c = mix(c, pic * (1.0 + 0.35 * hit_) + tone(kind) * glow * 1.6 + vec3f(1.0, 0.92, 0.75) * glow * glow * 0.5, on * left_); c += tone(kind) * glow * on * (1.0 - left_) * 0.7;
      }
    }
  }
  // Le talon, à droite.
  let dk = meet(ro, rd, deck); let dd = box(dk.q, HALF, 0.022);
  let low = meet(ro, rd, Pose(vec3f(1.02, 0.002, 0.10), deck.r, deck.t)); let dl = box(low.q, HALF, 0.022); let lit = exp(-1.04 * 0.42) + 0.25;
  c *= 1.0 - 0.5 * exp(-max(dl, 0.0) * 18.0); let fd = px() * dk.s / lens; c = mix(c, vec3f(0.80, 0.78, 0.72) * (0.35 + 0.3 * step(0.5, fract(dl * 160.0))) * lit, clamp(0.5 - dl / fd, 0.0, 1.0)); if (dd < fd) { c = mix(c, back(dk.q) * lit, clamp(0.5 - dd / fd, 0.0, 1.0)); }
  }

  if (look < 0.98) {
    if (top < 0.0) { c *= mix(1.0, dim, step(hm.s, 50.0)); }
    else {
      let tall = 0.64 * lens / hm.s;
      if (low_ >= 0.0) { c = print(lq / 0.8, drawn(low_, n), low_ == next && !main_, tall) * 0.8; } c *= dim;
      c = mix(c, print(tq / 0.8, drawn(top, n), top == next && !main_, tall) * 0.92 * shade, edge);
    }
  }
  // Place d'une carte dans la main.
  let sl = select(mine, next, fly); let ta = (sl - 2.0) * open; let hc2 = rot(ta) * vec2f(0.0, -0.95) + pivot; let held = Pose(hc + ri0 * hc2.x - up0 * hc2.y, ri0 * cos(ta) - up0 * sin(ta), up0 * cos(ta) + ri0 * sin(ta));
  if (landed && s > GONE + 0.35 && pick_ < 1.0) {
    // La carte piochée quitte le talon et se retourne en chemin.
    let k = slip(GONE + 0.45, GONE + 1.3, s); var m = between(Pose(deck.c + vec3f(0.0, 0.01, 0.0), deck.r, deck.t), held, k); m.c += vec3f(0.0, 0.25 * sin(k * 3.14159), 0.0);
    let f = 3.14159 * (1.0 - slip(0.25, 0.85, k)); let nn = cross(m.t, m.r); m.r = normalize(m.r * cos(f) + nn * sin(f)); let h = meet(ro, rd, m); let o = h.q / mix(1.0, 0.8, k); let d = box(o, HALF, 0.022);
    if (h.s < 50.0) { c = mix(c, select(back(o), print(o, drawn(mine, n), false, 0.72 * lens / h.s), h.face > 0.5), clamp(0.5 - d * lens / (px() * h.s), 0.0, 1.0)); }
  }
  if (fly) {
    // Elle monte devant l'écran, puis se plaque sur le tapis.
    let front = Pose(hand0 + fw0 * 0.66 + up0 * 0.01, normalize(ri0 + up0 * 0.05), up0); let spin2 = 0.16 * (hash(vec2f(n + 1.0, 9.0)) - 0.5);
    let flat_ = Pose(vec3f(0.0, 0.004, 0.0), vec3f(cos(spin2), 0.0, sin(spin2)), vec3f(-sin(spin2), 0.0, cos(spin2))); var m = between(held, front, away); if (left < 0.74) { m = between(front, flat_, fall); }
    let h = meet(ro, rd, m); let o = h.q / mix(0.8, 1.0, away); let d = box(o, HALF, 0.022); let high = max(m.c.y, 0.0);
    if (rd.y < 0.0) { let sh = box((at - m.c.xz) * vec2f(1.0, -1.0), HALF, 0.05); c *= 1.0 - 0.5 * fall * exp(-max(sh, 0.0) / (0.03 + high * 0.5)); }
    if (h.s < 50.0) { let glare = exp(-pow((o.x + o.y * 0.5 + 0.7 - away * 1.4) * 6.0, 2.0)) * 0.25; c = mix(c, print(o, drawn(next, n), !main_, 0.80 * lens / h.s) * 1.03 + glare, clamp(0.5 - d * lens / (px() * h.s), 0.0, 1.0)); }
  }
  // Ce qui vole au-dessus de la carte, tant que la main n'est pas revenue devant.
  if (show_ && s < GONE && rd.y < -0.05) { c = above(kind, Eye(ro, rd, turned, px() * ground / lens), s, n, c); }
  return c;
}
