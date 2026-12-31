// Ce qui arrive à une carte posée sur la table : treize effets, un seul à la fois, tiré pour chaque
// carte. `q` est la place sur la carte (haut négatif), `d` la distance à son bord, `s` les secondes
// depuis la pose, `f` la taille d'un point de l'écran. Rien ici ne suit la musique.
const LEAVE = 4.2; const GONE = 5.3;
fn alive(s: f32) -> f32 { return slip(0.10, 0.80, s) * (1.0 - slip(GONE - 0.7, GONE, s)); }
fn grown(s: f32) -> f32 { return slip(0.10, 2.10, s); }
fn tone(k: i32) -> vec3f {
  switch k {
    case 0: { return vec3f(1.0, 0.42, 0.10); } case 1: { return vec3f(1.0, 0.16, 0.42); } case 2: { return vec3f(0.42, 1.0, 0.12); }
    case 3: { return vec3f(0.35, 0.68, 1.0); } case 4: { return vec3f(1.0, 0.76, 0.34); } case 5: { return vec3f(1.0, 0.66, 0.16); }
    case 6: { return vec3f(1.0, 0.88, 0.58); } case 7: { return vec3f(1.0, 0.17, 0.03); } case 8: { return vec3f(0.46, 0.16, 0.95); }
    case 9: { return vec3f(0.38, 0.86, 0.26); } case 10: { return vec3f(0.58, 0.87, 1.0); } case 11: { return vec3f(0.15, 1.0, 0.85); }
    default: { return vec3f(0.60, 0.42, 1.0); }
  }
}
fn love(p0: vec2f) -> f32 {
  let p = vec2f(abs(p0.x), 0.55 - p0.y); if (p.x + p.y > 1.0) { return length(p - vec2f(0.25, 0.75)) - 0.3536; }
  let a = p - vec2f(0.0, 1.0); let b = p - 0.5 * max(p.x + p.y, 0.0); return sqrt(min(dot(a, a), dot(b, b))) * sign(p.x - p.y);
}
// Une croche, ou deux liées.
fn quaver(p: vec2f, two: bool) -> f32 {
  var d = (length(rot(0.45) * (p - vec2f(-0.02, 0.0)) * vec2f(1.0, 1.45)) - 0.20) * 0.75; d = min(d, box(p - vec2f(0.155, -0.40), vec2f(0.026, 0.40), 0.01));
  if (two) {
    let e = p - vec2f(0.56, -0.08); d = min(d, (length(rot(0.45) * (e - vec2f(-0.02, 0.0)) * vec2f(1.0, 1.45)) - 0.20) * 0.75); d = min(d, box(e - vec2f(0.155, -0.38), vec2f(0.026, 0.38), 0.01));
    let y = p.y + 0.74 + (p.x - 0.155) * 0.14; return min(d, max(abs(y) - 0.065, abs(p.x - 0.435) - 0.306));
  }
  let g = p - vec2f(0.17, -0.52); let bow = abs(length(g - vec2f(-0.02, 0.0)) - 0.27) - 0.035 - 0.05 * clamp(-g.y * 3.0, 0.0, 1.0); return min(d, max(bow, max(-g.x, g.y - 0.12)));
}
// Pavage irrégulier : distance au joint, et tirages de la case.
fn cell(p: vec2f) -> vec3f {
  let i = floor(p); let g = p - i; var a = 9.0; var b = 9.0; var id = vec2f(0.0);
  for (var y = -1; y < 2; y++) { for (var x = -1; x < 2; x++) {
    let o = vec2f(f32(x), f32(y)); let h = hash2(i + o); let e = o + 0.12 + 0.76 * h - g; let l = dot(e, e); if (l < a) { b = a; a = l; id = h; } else { b = min(b, l); }
  } }
  return vec3f(sqrt(b) - sqrt(a), id);
}
fn polar(q: vec2f) -> f32 { return atan2(q.y, q.x) / TAU + 0.5; }
// Avance du feu en un point de la carte : négatif, déjà brûlé.
fn burnt(q: vec2f, n: f32, part_: f32) -> f32 {
  let from_ = (vec2f(hash(vec2f(n, 1.0)), hash(vec2f(n, 2.0))) - 0.5) * vec2f(0.5, 0.7);
  return fbm(q * 7.0 + n * 3.7) * 0.42 + length(q - from_) * 1.05 - part_ * 1.12 + 0.05;
}
fn burning(s: f32) -> f32 { return clamp((s - 2.0) / 3.5, 0.0, 1.0); }

// Où l'image de la carte est prise : le verre l'ondule, les pixels l'arrondissent, la spirale l'aspire.
fn bend(k: i32, q: vec2f, s: f32) -> vec2f {
  if (k == 5) { return q + vec2f(sin(q.y * 11.0 + s * 1.5), 0.6 * cos(q.x * 13.0 - s * 1.2)) * 0.010 * alive(s); }
  if (k == 10) { let c = cell(q * 8.0); return q + (c.yz - 0.5) * 0.020 * grown(s); }
  if (k == 11) { let n = mix(110.0, 26.0, slip(0.3, 1.8, s)); return mix(q, (floor(q * n) + 0.5) / n, step(0.3, s)); }
  if (k == 12) { let l = length(q); return rot(2.6 * slip(LEAVE - 0.6, GONE, s) * (0.6 - l)) * q; }
  return q;
}
// Ordre dans lequel la carte s'en va : 0 part en premier.
fn leave(k: i32, q: vec2f, d: f32, n: f32) -> f32 {
  switch k {
    case 1: { return clamp(0.52 - love(q / 0.60) * 1.3, 0.0, 1.0); }
    case 2: { return clamp(0.46 - q.y * 0.9 + 0.30 * (noise(vec2f(q.x * 24.0, q.y * 3.0 + n)) - 0.4), 0.0, 1.0); }
    case 3: { return clamp(0.75 * hash(vec2f(floor(q.x * 34.0), n)) + 0.25 * noise(q * 30.0), 0.0, 1.0); }
    case 4: { return clamp(0.5 + q.x * 1.5 + 0.07 * sin(q.y * 26.0), 0.0, 1.0); }
    case 5: { return clamp(0.52 - q.y * 1.0 + 0.22 * (noise(q * 26.0) - 0.5), 0.0, 1.0); }
    case 6: { return clamp(0.5 - q.y * 0.7 + 0.5 * (noise(q * vec2f(30.0, 5.0)) - 0.5), 0.0, 1.0); }
    case 7: { return clamp(1.05 - length(q) * 1.9 + 0.35 * (fbm(q * 9.0 + n) - 0.4), 0.0, 1.0); }
    case 8: { return clamp(-d / 0.30 + 0.45 * (noise(q * 9.0 + n) - 0.3), 0.0, 1.0); }
    case 9: { return clamp(0.65 * noise(q * 10.0 + n) + 0.35 * noise(q * 31.0), 0.0, 1.0); }
    case 10: { return cell(q * 8.0).y; }
    case 11: { return hash(floor(q * 26.0) + n); }
    default: { return clamp(1.02 - length(q) * 1.75 + 0.12 * sin(polar(q) * TAU * 3.0 + length(q) * 22.0), 0.0, 1.0); }
  }
}
// Bulles rangées par cases : ombre, reflet et bord. `w` avance avec le temps.
fn fizz(w: vec2f, size: f32, s: f32) -> vec2f {
  let i = floor(w); let h = hash2(i); let r = 0.16 + 0.26 * h.x; let o = (vec2f(h.y, fract(h.x * 7.0)) - 0.5) * (0.9 - 2.0 * r); let e = fract(w) - 0.5 - o; let l = length(e);
  let live = sin(3.14159 * fract(s * (0.25 + 0.3 * h.y) + h.x * 5.0)); let r1 = r * smoothstep(0.0, 0.4, live); if (r1 < 0.04) { return vec2f(0.0); }
  let ring = smoothstep(r1, r1 - size, l); return vec2f(ring, ring * (0.25 + 0.75 * smoothstep(r1 * 0.55, r1, l)) + smoothstep(r1 * 0.28, 0.0, length(e + r1 * vec2f(0.34, 0.38))) * 1.3);
}

// Autour de la carte, sur le tapis.
fn under(k: i32, q: vec2f, d: f32, s: f32, n: f32, c0: vec3f, f: f32) -> vec3f {
  var c = c0; let on = alive(s); let g = grown(s); let col = tone(k); let l = length(q); if (l > 1.25 || on <= 0.0) { return c; }
  let near = exp(-max(d, 0.0) * 5.0) * on; let rim = smoothstep(1.25, 0.85, l);
  switch k {
    case 0: {
      let p = burning(s); c *= 1.0 - 0.62 * p * smoothstep(0.10, -0.16, d + 0.24 * (fbm(q * 15.0) - 0.45)) * (1.0 - slip(GONE, GONE + 1.2, s));
      return c + col * exp(-l * 2.2) * on * (0.34 + 0.12 * noise(vec2f(u.time * 9.0, 1.0)));
    }
    case 1: {
      // Des ondes en forme de cœur s'éloignent de la carte.
      let h = love(q / 0.70); let w = fract(h * 2.6 - s * 0.34); let line = smoothstep(0.09, 0.0, abs(w - 0.5)) + 0.35 * smoothstep(0.30, 0.0, abs(w - 0.5));
      return c * (1.0 - 0.25 * on) + col * (line * 0.55 * smoothstep(-0.05, 0.10, h) * exp(-max(h, 0.0) * 1.9) * on + near * 0.35) * rim;
    }
    case 2: {
      let e = d - g * (0.05 + 0.26 * fbm(q * 3.4 + n)) + 0.02; let in_ = smoothstep(f, -f, e) * on; if (in_ > 0.0) {
        let flow = fbm(q * 6.0 + vec2f(s * 0.10, -s * 0.07)); let vein = pow(clamp(1.0 - abs(flow - 0.46) * 9.0, 0.0, 1.0), 2.0); let b = fizz(q * 15.0, f * 15.0 * 1.6, s);
        var a = mix(vec3f(0.02, 0.10, 0.015), vec3f(0.12, 0.42, 0.03), flow * 1.5) + col * vein * 0.40 + vec3f(0.35, 0.06, 0.45) * smoothstep(0.52, 0.72, noise(q * 5.0 - s * 0.1)) * 0.5;
        a += col * (b.y * 0.45) + vec3f(0.9, 1.0, 0.7) * smoothstep(0.018, 0.004, abs(e + 0.016)) * (0.25 + 0.5 * smoothstep(0.3, 0.8, noise(q * 7.0 + 3.0))); c = mix(c, a, in_);
      }
      return c + col * exp(-max(e, 0.0) * 9.0) * 0.16 * on * (1.0 - in_);
    }
    case 3: { return c * (1.0 - 0.55 * on * rim) + col * near * 0.30; }
    case 4: {
      // Une portée ondule sous la carte.
      let y = q.y - 0.10 * sin(q.x * 3.2 - s * 0.9); let wide = smoothstep(0.0, 0.12, g * 1.25 - abs(q.x)); let m = clamp(round(y / 0.075), -2.0, 2.0);
      return c * (1.0 - 0.3 * on * rim) + col * (smoothstep(f * 1.5 + 0.0016, 0.0, abs(y - m * 0.075)) * 0.85 + exp(-abs(y - m * 0.075) * 60.0) * 0.14) * wide * on * rim + col * near * 0.18;
    }
    case 5: {
      let e = d - g * (0.05 + 0.13 * noise(q * 4.0 + n)) + 0.01; let in_ = smoothstep(f, -f, e) * on; let b = fizz(q * 19.0 + vec2f(0.0, s * 0.3), f * 19.0 * 1.6, s); let b2 = fizz(q * 41.0 + 7.0, f * 41.0 * 1.6, s * 1.4);
      let foam = smoothstep(0.055, 0.0, abs(e + 0.030)) * (0.55 + 0.45 * noise(q * 70.0)); var a = mix(vec3f(0.42, 0.18, 0.02), vec3f(0.85, 0.46, 0.06), noise(q * 5.0 + s * 0.2)) + (b.y * 0.55 + b2.y * 0.35) * vec3f(1.0, 0.86, 0.55);
      a = mix(a, vec3f(1.0, 0.94, 0.80), foam * 0.8); return mix(c, a, in_ * 0.92) + col * near * 0.12;
    }
    case 6: {
      let a = polar(q); let ray = smoothstep(0.34, 0.80, noise(vec2f(a * 22.0, s * 0.35)) * 0.6 + noise(vec2f(a * 47.0 + 9.0, 5.0 - s * 0.28)) * 0.5);
      let seam = smoothstep(0.0, 0.06, min(a, 1.0 - a)); return c + col * (exp(-l * l * 2.4) * 0.75 + ray * seam * exp(-l * 1.7) * smoothstep(0.1, 0.5, l) * 1.1) * on;
    }
    case 7: {
      let r = g * 1.10 - l + 0.20 * (noise(q * 5.0 + n) - 0.5); if (r <= 0.0) { return c + col * near * 0.2; } let v = cell(q * 5.2 + n); let v2 = cell(q * 13.0 + n * 2.0);
      let hot = exp(-max(d, 0.0) * 2.4); let deep = smoothstep(0.10 + 0.08 * hot, 0.0, v.x); let thin = smoothstep(0.07, 0.0, v2.x) * 0.45; let live = 0.70 + 0.5 * noise(q * 3.0 + vec2f(s * 0.5, 0.0));
      let rock = vec3f(0.045, 0.028, 0.026) * (0.5 + 1.1 * noise(q * 60.0)) * (0.6 + 0.8 * v.y); let lava = vec3f(1.0, 0.24, 0.03) * (deep + thin * deep + thin * hot) + vec3f(1.0, 0.75, 0.25) * deep * deep * 0.8;
      return mix(c, rock + lava * live * (0.35 + 1.1 * hot), smoothstep(0.0, 0.05, r) * on) + col * hot * 0.10 * on;
    }
    case 8: { let v = smoothstep(1.35 * g + 0.02, 0.35 * g, l + 0.25 * (fbm(q * 4.0 + vec2f(s * 0.12, n)) - 0.5)) * on; return mix(c, col * 0.035 * noise(q * 5.0 + s * 0.2), v * 0.97); }
    case 9: {
      // Mousse et brins d'herbe.
      let e = d - g * (0.06 + 0.15 * noise(q * 6.0 + n)); let grain = noise(q * 95.0) * 0.6 + noise(q * vec2f(210.0, 60.0)) * 0.4; let in_ = smoothstep(0.012, -0.012, e + 0.030 * (grain - 0.5)) * on;
      return mix(c * (1.0 - 0.35 * exp(-max(e, 0.0) * 22.0) * on), mix(vec3f(0.02, 0.10, 0.02), vec3f(0.24, 0.50, 0.10), grain * (0.6 + 0.6 * noise(q * 14.0))), in_);
    }
    case 10: {
      let e = d - g * (0.10 + 0.34 * fbm(q * 5.0 + n)); let v = cell(q * 8.0 + n); let v2 = cell(rot(0.6) * q * 23.0 + v.yz * 3.0); let in_ = smoothstep(0.05, -0.10, e) * on; let fern = smoothstep(0.10, 0.0, v2.x);
      return mix(c, vec3f(0.42, 0.62, 0.76) * (0.45 + 0.55 * v.y) + vec3f(0.85, 0.96, 1.0) * (smoothstep(0.05, 0.0, v.x) * 0.60 + fern * 0.22 + 0.16 * v2.y * v2.y), in_ * 0.88) + col * smoothstep(0.03, 0.0, abs(e)) * 0.35 * on;
    }
    case 11: {
      let z = 26.0; let i = floor(q * z); let w = abs(fract(q * z) - 0.5); let m = (i + 0.5) / z; let dm = box(m, vec2f(0.285, 0.40), 0.0); let h = hash(i + n); let far_ = g * 0.55;
      let lit = step(0.0, dm) * step(dm, far_ * h * 1.6) * step(0.45, hash(i + floor(s * 1.5 + h * 4.0) * 3.0)); let tile_ = smoothstep(0.42, 0.40, max(w.x, w.y));
      let grid = smoothstep(0.47, 0.49, max(w.x, w.y)) * exp(-max(d, 0.0) * 3.2) * 0.25; return c * (1.0 - 0.5 * on * rim) + (mix(col, vec3f(1.0, 0.15, 0.75), step(0.6, h)) * lit * tile_ * exp(-dm * 3.4) * 0.9 + col * grid) * on;
    }
    default: {
      let e = l - g * 0.98 + 0.05 * sin(polar(q) * TAU * 5.0 + s * 0.4); let in_ = smoothstep(0.03, -0.05, e) * on; if (in_ <= 0.0) { return c + col * exp(-max(e, 0.0) * 14.0) * 0.5 * on; }
      let w = rot(-s * 0.35 - 2.2 * log(l + 0.12)) * q / max(l, 0.02) * (l + 0.2); let dust = fbm(w * 4.5 + n); let arm = pow(0.5 + 0.5 * cos(2.0 * (atan2(q.y, q.x) - s * 0.35) - 5.5 * log(l + 0.08)), 2.5);
      let t = rot(-s * 0.12) * q * 24.0; let h = hash2(floor(t)); let star = smoothstep(0.10 * h.y + f * 24.0, 0.0, length(fract(t) - 0.5 - (h - 0.5) * 0.7)) * step(0.62, h.x) * (0.5 + 0.5 * sin(s * 2.0 + h.y * 30.0));
      var a = vec3f(0.008, 0.006, 0.025) + mix(vec3f(0.16, 0.30, 0.95), vec3f(0.95, 0.28, 0.75), dust * 1.3) * arm * dust * exp(-l * 1.1) * 2.6 + vec3f(1.0, 0.86, 0.66) * exp(-l * 5.0) * 0.6; a += vec3f(0.9, 0.95, 1.0) * star;
      return mix(c, a, in_) + col * exp(-abs(e) * 24.0) * 0.55 * on;
    }
  }
}

// La carte elle-même, une fois son image prise.
fn worn(k: i32, q: vec2f, d: f32, s: f32, n: f32, pic: vec3f, f: f32) -> vec3f {
  let on = alive(s); let g = grown(s); let col = tone(k); let rim = exp(d * 26.0) * on; let grey = luma(pic); let gone_ = slip(LEAVE - 0.5, GONE, s);
  switch k {
    case 1: { let gloss = exp(-pow((q.x + q.y * 0.6 + 0.9 - fract(s * 0.22) * 2.2) * 7.0, 2.0)); return pic * mix(vec3f(1.0), vec3f(1.08, 0.86, 0.94), on) + col * rim * 0.6 + vec3f(1.0, 0.8, 0.88) * gloss * 0.22 * on; }
    case 2: {
      // Des coulures descendent du haut de la carte.
      let x = q.x * 13.0 + 0.12 * sin(q.y * 15.0); let i = floor(x); let h = hash2(vec2f(i, n)); let r = (0.17 + 0.20 * h.y) / 13.0; let w = (fract(x) - 0.5) / 13.0; let end_ = -0.40 + g * (0.09 + 0.50 * h.x * h.x);
      // Chaque coulure s'amincit, puis finit en goutte ronde.
      let y = q.y - end_; let thin = r * (0.72 + 0.28 * smoothstep(-0.10, 0.0, y)); let drip = select(abs(w) - thin, length(vec2f(w, y * 0.85)) - r, y > 0.0); let lip = q.y + 0.365 - 0.022 * cos(w * 13.0 * TAU); let e = min(drip, lip);
      let sick = mix(pic, vec3f(grey * 0.55, grey * 0.95, grey * 0.35), 0.45 * on); let in_ = smoothstep(f, -f, e); let shine = smoothstep(0.30, 0.0, abs(w / r + 0.42)) * smoothstep(0.0, -0.012, e);
      return mix(sick * (1.0 - 0.4 * exp(-max(e, 0.0) * 90.0) * on), vec3f(0.07, 0.30, 0.02) + col * (0.34 * smoothstep(-0.012, 0.0, e) + 0.10) + vec3f(0.80, 1.0, 0.55) * shine * 0.45, in_ * on) + col * rim * 0.35;
    }
    case 3: { let run = exp(-abs(d + 0.012 + 0.014 * (noise(q * 26.0 + s * 5.0) - 0.5)) * 190.0); return pic * (1.0 - 0.30 * on) + vec3f(0.10, 0.20, 0.42) * grey * on + (col * 0.9 + 0.35) * run * on + col * rim * 0.5; }
    case 4: { return pic * mix(vec3f(1.0), vec3f(1.08, 1.0, 0.82), on) + col * rim * 0.35; }
    case 5: {
      // La carte se remplit comme un verre.
      let top_ = 0.42 - 0.68 * slip(0.2, 2.8, s) + 0.014 * sin(q.x * 9.0 + s * 1.6); let e = q.y - top_; if (e < -0.05) { return pic + col * rim * 0.12; }
      let b = fizz(vec2f(q.x * 24.0, q.y * 24.0 + s * 3.2), f * 24.0 * 1.6, s); let b2 = fizz(vec2f(q.x * 52.0 + 3.0, q.y * 52.0 + s * 8.0), f * 52.0 * 1.6, s); let foam = smoothstep(-0.05, -0.02, e) * smoothstep(0.045, 0.012, e) * (0.75 + 0.35 * noise(q * 60.0 + vec2f(0.0, s)));
      let wine = pic * vec3f(1.05, 0.72, 0.28) + vec3f(0.26, 0.12, 0.01) + (b.y * 0.42 + b2.y * 0.30) * vec3f(1.0, 0.88, 0.60); return mix(mix(pic, wine, smoothstep(0.0, f * 2.0, e)), vec3f(1.0, 0.95, 0.84), clamp(foam, 0.0, 1.0)) + col * rim * 0.15;
    }
    case 6: { let shaft = pow(noise(vec2f(q.x * 9.0 + q.y * 2.0 + s * 0.25, 2.0)), 3.0); return pic * (1.0 + 0.25 * on) + col * (0.10 * on + shaft * 0.55 * on + rim * 0.5) + vec3f(1.0, 0.94, 0.78) * gone_ * 0.85; }
    case 7: { let v = cell(q * 9.0 + n); let hot = smoothstep(0.35, 1.0, slip(0.6, 4.4, s) * 1.05 + d * 2.6 + 0.2 * v.y); return pic * mix(vec3f(1.0), vec3f(0.86, 0.50, 0.42), on * 0.8) * (1.0 - 0.70 * hot) + (vec3f(1.0, 0.28, 0.04) * smoothstep(0.10, 0.0, v.x) * 1.5 + vec3f(1.0, 0.8, 0.3) * smoothstep(0.03, 0.0, v.x) * 0.7) * hot * on + col * rim * 0.5; }
    case 8: { let veil = smoothstep(0.25, 0.75, fbm(q * 5.0 + vec2f(s * 0.16, -s * 0.10)) + 0.35 * exp(d * 9.0)); return mix(pic, vec3f(grey) * vec3f(0.62, 0.50, 0.92), 0.62 * on) * (1.0 - 0.62 * veil * on) + col * rim * 0.22; }
    case 9: { return pic * mix(vec3f(1.0), vec3f(0.88, 1.04, 0.84), on) * (1.0 - 0.35 * rim); }
    case 10: {
      let v = cell(q * 8.0); let frost = smoothstep(0.02, 0.16, g * 0.11 + d * 0.9 + 0.13 * (fbm(q * 13.0) - 0.35)) * on; let line = smoothstep(0.035, 0.0, v.x) * on * slip(0.4, 1.6, s);
      return mix(mix(pic, vec3f(grey) * vec3f(0.80, 0.98, 1.12) + 0.05, 0.38 * on), vec3f(0.80, 0.93, 1.0) * (0.70 + 0.30 * fbm(q * 40.0)), frost * 0.80) * (0.90 + 0.22 * v.z * on) + vec3f(0.8, 0.95, 1.0) * line * 0.38;
    }
    case 11: { let w = abs(fract(q * 26.0) - 0.5); let scan = smoothstep(0.03, 0.0, abs(q.y + 0.45 - fract(s * 0.32) * 0.95)); return pic * (1.0 - 0.30 * smoothstep(0.42, 0.49, max(w.x, w.y)) * slip(0.8, 1.8, s) * on) + col * (scan * 0.7 + rim * 0.45) * on; }
    default: { return mix(pic, pic * vec3f(0.80, 0.78, 1.15) + 0.03, on) + col * rim * 0.65; }
  }
}

// Point du plan à la hauteur `h`, dans le repère de la carte.
struct Eye { ro: vec3f, rd: vec3f, m: mat2x2f, f: f32 };
fn plane(e: Eye, h: f32) -> vec2f { return e.m * ((e.ro + e.rd * ((h - e.ro.y) / e.rd.y)).xz * vec2f(1.0, -1.0)); }
fn flames(e: Eye, s: f32, n: f32, c0: vec3f, hell: bool) -> vec3f {
  var c = c0; let on = alive(s); let p = burning(s);
  for (var i = 1; i < 5; i++) {
    let w = plane(e, f32(i) * 0.050); let d = box(w, vec2f(0.285, 0.40), 0.02); if (d > 0.22) { continue; }
    var edge = 0.0; if (hell) { edge = exp(-abs(d - 0.02) * 17.0) * 1.15; } else { edge = exp(-abs(burnt(w, n, p) - 0.02) * 15.0) * smoothstep(0.05, -0.09, d); }
    if (edge < 0.02) { continue; } let lick = noise(vec2f(w.x * 15.0, w.y * 11.0 + u.time * 5.5) + f32(i) * 5.0) * 0.72 + noise(vec2f(w.x * 34.0, w.y * 26.0 + u.time * 9.0)) * 0.28;
    c += mix(vec3f(1.0, 0.66, 0.18), vec3f(0.9, 0.14, 0.02), f32(i) / 4.0) * edge * smoothstep(0.34, 0.82, lick) * on * (1.0 - clamp(luma(c) * 0.9 - 0.25, 0.0, 0.9)) * 0.80;
  }
  return c;
}
// Ce qui vole ou pousse au-dessus de la table.
fn above(k: i32, e: Eye, s: f32, n: f32, c0: vec3f) -> vec3f {
  var c = c0; let on = alive(s); if (on <= 0.0) { return c; } let q = plane(e, 0.02); let l = length(q); if (l > 1.45) { return c; } let col = tone(k); let g = grown(s); let f = e.f;
  if (k == 0 || k == 7) { c = flames(e, s, n, c, k == 7); }
  if (k == 3) {
    // Des arcs partent du bord, meurent, et repartent ailleurs.
    for (var j = 0; j < 2; j++) {
      let m = 7.0 + 4.0 * f32(j); let a = polar(q) * m + f32(j) * 0.37; let i = floor(a); let h = hash2(vec2f(i, n + f32(j) * 9.0)); let t = s * (1.5 + 0.9 * h.x) + h.y * 5.0; let turn_ = floor(t); let z = hash2(vec2f(i * 3.0 + turn_, turn_ + n));
      if (z.x < 0.35) { continue; } let end_ = 0.55 + 0.55 * z.y; let sway = zigzag(l * 13.0, i + turn_ * 7.0) * 0.55 + zigzag(l * 41.0, i * 2.0 + turn_) * 0.20; let off = abs(fract(a) - 0.5 + sway * clamp((l - 0.25) * 3.0, 0.0, 1.0)) * l * TAU / m;
      let live = exp(-fract(t) * 3.2) * smoothstep(end_, end_ - 0.25, l) * smoothstep(-0.04, 0.01, box(q, vec2f(0.285, 0.40), 0.02)); c += (vec3f(0.85, 0.94, 1.0) * smoothstep(0.0040 + f, 0.0, off) * 1.4 + col * (exp(-off * 75.0) * 0.60 + exp(-off * 18.0) * 0.12)) * live * on;
    }
  }
  if (k == 6) {
    // Un halo au-dessus de la carte, incliné vers l'œil.
    let w = plane(e, 0.10) - vec2f(0.0, -0.52); let r = abs(length(w * vec2f(1.0, 2.7)) - 0.21); c += vec3f(1.0, 0.90, 0.60) * (smoothstep(0.022, 0.006, r) * 0.95 + exp(-r * 22.0) * 0.45) * on;
  }
  if (k == 8) {
    // Des bras d'ombre sortent de dessous, et des yeux s'ouvrent dans le noir.
    let m = 9.0; let a = polar(q) * m; let i = floor(a); let h = hash2(vec2f(i, n + 3.0)); let reach_ = g * (0.55 + 0.35 * h.x); let sway = 0.30 * sin(l * (7.0 + 4.0 * h.y) - s * (0.9 + 0.5 * h.x) + h.y * 9.0) * clamp((l - 0.2) * 2.2, 0.0, 1.0);
    let w = 0.075 * (1.0 - l / max(reach_, 0.01)); let off = abs(fract(a) - 0.5 + sway) * l * TAU / m; let out_ = smoothstep(-0.075, -0.045, box(q, vec2f(0.285, 0.40), 0.02) + 0.03 * sin(polar(q) * 57.0)); let arm = smoothstep(f, -f, off - w) * step(l, reach_) * out_; let coil = smoothstep(0.35, 0.10, abs(off / max(w, 0.001) - 0.55)); c = mix(c, vec3f(0.012, 0.006, 0.024) + col * 0.16 * coil * coil, arm * on); c += col * exp(-abs(off - w) * 130.0) * step(l, reach_) * out_ * 0.42 * on;
    for (var j = 0; j < 7; j++) {
      let z = hash2(vec2f(f32(j) + 60.0, n)); let ang = (f32(j) + 0.6 * z.x) / 7.0 * TAU; let o = q - vec2f(cos(ang) * (0.62 + 0.22 * z.y), sin(ang) * (0.56 + 0.10 * z.y)); let r = 0.030 + 0.022 * z.y; if (abs(o.x) > r * 3.0 || abs(o.y) > r * 2.0) { continue; }
      let blink = slip(0.8 + z.x * 1.4, 1.1 + z.x * 1.4, s) * smoothstep(0.02, 0.09, abs(fract(s * 0.27 + z.y) - 0.5)); for (var t = -1.0; t < 2.0; t += 2.0) { let v = rot(-t * 0.42) * (o - vec2f(t * r * 1.12, 0.0)) / r; let lid = abs(v.y) - 0.46 * blink * (1.0 - v.x * v.x * 1.35); let slit = abs(v.x) + 0.35 * v.y * v.y - 0.12; let iris = mix(vec3f(1.0, 0.92, 0.62), vec3f(0.80, 0.18, 1.0), smoothstep(0.10, 0.75, length(v)));
        c = mix(c, iris * 1.1 * smoothstep(-f / r, f / r + 0.03, slit), smoothstep(f / r, -f / r, lid) * blink * on); c += col * exp(-max(lid, 0.0) * 3.6) * smoothstep(2.2, 1.0, length(v)) * 0.40 * blink * on; }
    }
  }
  if (k == 9) {
    // Des lianes sortent de dessous la carte, se déroulent, et leurs feuilles s'ouvrent.
    for (var j = 0; j < 9; j++) {
      let z = hash2(vec2f(f32(j) + 20.0, n)); let a0 = (f32(j) + 0.7 * z.x) / 9.0 * TAU; let from_ = vec2f(cos(a0) * 0.25, sin(a0) * 0.36); let v = rot(-a0 - (z.y - 0.5) * 1.1) * (q - from_); let long_ = (0.34 + 0.30 * z.y) * slip(0.15 + z.x * 0.6, 2.3 + z.x * 0.6, s);
      if (v.x < -0.08 || v.x > long_ + 0.09 || abs(v.y) > 0.22) { continue; } let bow = 0.075 * sin(v.x * 9.0 + z.x * 6.0) * smoothstep(0.0, 0.25, v.x) + (z.x - 0.5) * v.x * v.x * 0.9; let y = v.y - bow; let w = 0.0085 * (1.0 - 0.75 * v.x / max(long_, 0.01));
      let gap_ = 0.062; let i = floor(v.x / gap_ + 0.5); let side = select(-1.0, 1.0, i32(i) % 2 == 0); let open_ = slip(0.0, 0.10, long_ - i * gap_) * step(-0.5, i); let o = rot(-side * 0.85) * vec2f(v.x - i * gap_, y); let size = 0.060 * open_ * (0.7 + 0.5 * hash(vec2f(i, f32(j) + n)));
      let lx = o.x / max(size, 0.001); let leaf = abs(o.y) - size * 0.36 * sin(3.14159 * clamp(lx, 0.0, 1.0)) * (1.0 - 0.35 * lx); let on_leaf = smoothstep(f, -f, leaf) * step(0.0, lx) * step(lx, 1.0) * step(0.01, open_);
      let shadow = exp(-max(min(abs(y) - w, select(leaf, 9.0, lx < 0.0 || lx > 1.0)), 0.0) * 55.0) * step(0.0, v.x) * step(v.x, long_); c *= 1.0 - 0.38 * shadow * on;
      c = mix(c, vec3f(0.13, 0.26, 0.06) * (1.25 - abs(y) / max(w, 0.001) * 0.7), smoothstep(f, -f, abs(y) - w) * step(0.0, v.x) * step(v.x, long_) * on); c = mix(c, mix(vec3f(0.08, 0.34, 0.07), vec3f(0.44, 0.78, 0.20), 0.30 + 0.5 * lx + 0.25 * sign(o.y)) * (0.75 + 0.45 * smoothstep(0.0, 0.004, abs(o.y))), on_leaf * on);
      // Une fleur au bout.
      let b = v - vec2f(long_, 0.075 * sin(long_ * 9.0 + z.x * 6.0) * smoothstep(0.0, 0.25, long_) + (z.x - 0.5) * long_ * long_ * 0.9); let r = 0.052 * slip(1.9 + z.x, 2.8 + z.x, s); let bl = length(b); if (r > 0.002 && bl < r * 1.2) { let petal = r * (0.62 + 0.38 * abs(cos(atan2(b.y, b.x) * 2.5 + z.y * 5.0))); let hue_ = mix(vec3f(1.0, 0.45, 0.70), vec3f(1.0, 0.86, 0.35), step(0.5, z.y)); c = mix(c, mix(hue_ * (0.55 + 0.6 * bl / r), vec3f(1.0, 0.80, 0.18), smoothstep(r * 0.30, r * 0.24, bl)), smoothstep(f, -f, bl - petal) * on); }
    }
  }
  // Ce qui s'envole : cœurs, notes, bulles, plumes, étincelles, flocons, cubes, étoiles.
  let many = select(16, 22, k == 0 || k == 7 || k == 12);
  for (var i = 0; i < many; i++) {
    if (k == 8 || k == 9) { break; } let h = hash2(vec2f(f32(i), n)); let z = hash2(vec2f(f32(i) + 40.0, n)); let span = 1.5 + 0.9 * z.y; let t = (s - 0.25 - f32(i) * 3.6 / f32(many)) / span; if (t < 0.0 || t > 1.0) { continue; }
    let ang = h.x * TAU; let way = vec2f(cos(ang), sin(ang)); let start = way * vec2f(0.24, 0.34) * (0.5 + 0.5 * h.y); let o0 = start + way * t * (0.18 + 0.42 * z.x) + vec2f(0.035 * sin(t * 5.0 + z.y * 9.0), -0.10 * t); let w = plane(e, 0.04 + t * (0.12 + 0.28 * z.y)) - o0; let show_ = smoothstep(0.0, 0.10, t) * (1.0 - smoothstep(0.62, 1.0, t)) * on;
    let r = 0.045 + 0.035 * z.x; let far_ = length(w); if (far_ > r * 2.2) { continue; } let v = rot(-0.35 * sin(t * 4.0 + z.x * 9.0)) * w / r; let ff = f / r;
    switch k {
      case 1: { let m = love(v * 0.62); let lit = 0.62 + 0.42 * smoothstep(0.5, -0.6, v.y) + 0.9 * smoothstep(0.17, 0.0, length(v - vec2f(-0.42, -0.42))); c += col * exp(-max(m, 0.0) * 6.0) * 0.22 * show_; c = mix(c, mix(vec3f(0.80, 0.03, 0.22), vec3f(1.0, 0.36, 0.55), z.y) * lit, smoothstep(ff, -ff, m) * show_); }
      case 4: { let m = quaver(v * 0.62 - vec2f(-0.10 - 0.18 * step(0.5, z.x), 0.32), z.x > 0.5); c += col * exp(-max(m, 0.0) * 7.0) * 0.26 * show_; c = mix(c, mix(vec3f(1.0, 0.82, 0.42), vec3f(1.0, 0.96, 0.85), z.y), smoothstep(ff, -ff, m) * show_); }
      case 5: { let m = length(v) - 0.80; let in_ = smoothstep(ff, -ff, m); c = mix(c, c * 1.12 + vec3f(1.0, 0.82, 0.48) * (0.10 + 0.75 * smoothstep(-0.35, 0.0, m)) + smoothstep(0.24, 0.10, length(v - vec2f(-0.30, -0.34))) * 0.9, in_ * show_); }
      case 6: { let x = clamp(v.x * 0.75, -1.0, 1.0); let m = abs(v.y - 0.22 * x * x) - 0.24 * sqrt(max(1.0 - x * x, 0.0)) * (0.55 + 0.45 * smoothstep(-1.0, 0.2, x)); let barb = 0.94 + 0.06 * sin((v.x + abs(v.y) * 1.4) * 34.0); c = mix(c, vec3f(1.0, 0.97, 0.88) * barb * (1.0 - 0.25 * smoothstep(0.05, 0.0, abs(v.y - 0.22 * x * x))), smoothstep(ff, -ff, m) * step(abs(v.x), 1.33) * show_); }
      case 2: { let m = length(v * (1.25 + 0.5 * z.x)) - 0.7; c = mix(c, vec3f(0.14, 0.44, 0.04) + col * 0.75 * smoothstep(-0.30, 0.0, m) + smoothstep(0.24, 0.08, length(v - vec2f(-0.22, -0.26))) * 0.7, smoothstep(ff, -ff, m) * show_ * 0.92); }
      case 10: { let a = polar(v) * 6.0; let arm = abs(fract(a) - 0.5) * TAU / 6.0 * length(v); let along = length(v); let twig = abs(fract(along * 3.2 - arm * 2.6) - 0.5); let m = min(arm - 0.045, max(twig * 0.30 - 0.035, arm - 0.32 * (1.0 - along))); c += vec3f(0.85, 0.96, 1.0) * smoothstep(ff + 0.02, -0.02, m) * smoothstep(1.0, 0.92, along) * show_ * 0.95; }
      case 11: { let m = max(abs(w.x), abs(w.y)) - r * 0.55; let top_ = step(w.y, -r * 0.12) * 0.35 + 0.65; c = mix(c, mix(vec3f(0.10, 0.95, 0.85), vec3f(1.0, 0.18, 0.72), step(0.5, z.y)) * top_ + 0.25 * smoothstep(r * 0.10, 0.0, abs(m + r * 0.07)), smoothstep(f, -f, m) * show_); }
      case 12: { let star = 0.035 / (abs(v.x * v.y) * 14.0 + dot(v, v) * 0.5 + 0.035); c += mix(vec3f(0.75, 0.85, 1.0), vec3f(1.0, 0.75, 0.95), z.x) * star * star * smoothstep(1.6, 0.3, length(v)) * show_ * 1.5; }
      default: { let b = select(col, vec3f(1.0, 0.60, 0.18), k == 0 || k == 7); c += b * (exp(-far_ * 330.0) * 1.8 + exp(-far_ * 70.0) * 0.16) * show_; }
    }
  }
  return c;
}
