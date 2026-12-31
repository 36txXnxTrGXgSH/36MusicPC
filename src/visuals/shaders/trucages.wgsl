// Trucages du dessin animé : des fonctions pures, réglées en images à 24 par seconde. Elles servent au
// diaporama et à l'animation « Dessin animé ». Le détail de chacune est dans specs/trucages.md.
const CEL = 24.0;
fn ink(d: f32, w: f32) -> f32 { return smoothstep(w, -w, d); }
fn seg(p: vec2f, a: vec2f, b: vec2f) -> f32 { let e = b - a; return length(p - a - e * clamp(dot(p - a, e) / max(dot(e, e), 1e-6), 0.0, 1.0)); }
// Dessiné « sur deux » ou « sur trois » : une pose tenue `n` images.
fn posed(n: f32, t: f32) -> f32 { return floor(t * CEL / n + 0.001) * n / CEL; }
// Arrêt sur impact : `frames` images à 60 par seconde, puis le retard est rattrapé.
fn hitstop(t: f32, frames: f32) -> f32 { let h = frames / 60.0; if (t < h) { return 0.0; } return t - h * exp(-(t - h) * 5.0); }
// Tremblement franc : une place par image, qui retombe.
fn jolt(t: f32, fall: f32) -> vec2f { return (hash2(vec2f(floor(t * CEL), 41.0)) - 0.5) * exp(-t * fall); }
// Deux tons francs, sans gris.
fn two_tone(l: f32, cut: f32) -> f32 { return smoothstep(cut * 0.93, cut * 1.07, l); }
// Aiguilles d'encre qui visent un point : `n` leur nombre, `r0` où elles commencent.
fn needles(p: vec2f, n: f32, r0: f32, seed: f32) -> f32 {
  let l = length(p); let a = (atan2(p.y, p.x) / TAU + 0.5) * n; let h = hash2(vec2f(floor(a), seed)); let from_ = r0 * (0.70 + 0.95 * h.x); if (l < from_) { return 0.0; }
  let w = (0.08 + 0.36 * h.y) * min((l - from_) / (0.45 * r0 + 0.12), 1.0); return ink((abs(fract(a) - 0.5) - w) * TAU * l / n, px());
}
// Éclat au point de contact : des gouttes partent du centre, puis se vident. `k` : de 0 à 1.
fn splat(p: vec2f, r: f32, k: f32, seed: f32) -> f32 {
  let l = length(p) / r; if (l > 1.1 || k <= 0.0 || k >= 1.0) { return 0.0; } let n = 19.0; let a = (atan2(p.y, p.x) / TAU + 0.5) * n; let h = hash2(vec2f(floor(a), seed));
  let head = (0.42 + 0.58 * h.x) * (1.0 - pow(1.0 - min(k * 1.5, 1.0), 3.0)); let tail = head * smoothstep(0.10, 1.0, k); let x = clamp((l - tail) / max(head - tail, 0.01), 0.0, 1.0);
  let w = (0.12 + 0.30 * h.y) * sin(3.14159 * pow(x, 1.7)) * (1.0 - 0.5 * k); let e = max((abs(fract(a) - 0.5) - w) * TAU * l / n, max(l - head, tail - l)); return ink(e * r, px());
}
// Traits de vitesse au pinceau sec. `p` : dans le sens du mouvement, x vers l'arrière, de 0 à 1.
fn streaks(p: vec2f, rows: f32, seed: f32, wet: f32) -> f32 {
  var out_ = 0.0; for (var i = 0; i < 2; i++) {
    let y = p.y * rows * (1.0 + 0.7 * f32(i)) + f32(i) * 0.37; let id = floor(y); let h = hash2(vec2f(id, seed + f32(i) * 9.0)); if (h.x < 0.42) { continue; }
    let g = hash2(vec2f(id, seed + 31.0)); let a = g.x * 0.45; let x = (p.x - a) / (0.25 + 0.75 * h.y); if (x < 0.0 || x > 1.0) { continue; }
    let w = (0.14 + 0.30 * g.y) * pow(1.0 - x, 0.6) * smoothstep(0.0, 0.05, x); let hair = noise(vec2f(p.x * 7.0 + id, y * 9.0)); let dry = step(hair, 1.15 - x * (1.25 - wet)); out_ = max(out_, smoothstep(0.06, -0.02, abs(fract(y) - 0.5) - w) * dry * (0.85 - 0.45 * x));
  } return out_;
}
// Fumée dessinée. Une volute est un disque au bord bourgeonnant, peint en aplats : ombre, corps, clair, liseré.
struct Tones { dark: vec3f, mid: vec3f, lit: vec3f, rim: vec3f };
fn tones(body: vec3f, glow: vec3f) -> Tones { return Tones(body * 0.42 + glow * 0.05, body * 0.72 + glow * 0.10, body * 1.02 + glow * 0.18, mix(body * 1.25 + glow * 0.45, vec3f(1.0), 0.20)); }
// `light` : d'où vient la lumière ; `gone` : part déjà mangée, de 0 à 1. On peint de l'avant vers l'arrière :
// derrière une volute pleine, il n'y a plus rien à calculer. `c.rgb` est déjà multiplié par `c.a`.
fn lobe(c: vec4f, p: vec2f, at: vec2f, r: f32, seed: f32, light: vec2f, gone: f32, k: Tones) -> vec4f {
  let q = (p - at) / max(r, 1e-4); let l2 = dot(q, q); if (l2 > 1.20 || gone >= 1.0 || c.a > 0.995) { return c; } let l = sqrt(l2); let a = atan2(q.y, q.x); let puffy = 0.13 * abs(sin(a * 2.5 + seed * 5.1)) + 0.060 * abs(sin(a * 5.5 - seed * 9.7)); let edge = 0.89 + puffy;
  var d = l - edge; if (gone > 0.0) { d = max(d, (gone * 1.12 - 0.08 - noise(q * 2.3 + seed * 3.7) * 0.75 - 0.25 * noise(q * 5.1 + seed)) * 0.9 + 0.30 * l * gone); }
  let f = px() / r * 1.2; let m = ink(d, f); if (m <= 0.0) { return c; } let wob = 0.05 - 0.75 * puffy;
  let lit = ink(length(q - light * 0.40) - 0.76 + wob, f); let dark = ink(0.98 - wob - length(q - light * 0.30), f); let rim = ink(0.96 - wob - length(q + light * 0.12), f) * smoothstep(0.15, 0.45, dot(q, light));
  var o = mix(k.mid, k.dark, dark); o = mix(o, k.lit, lit); o = mix(o, k.rim, rim); return c + vec4f(o, 1.0) * m * (1.0 - c.a);
}
// Pose une fumée finie par-dessus une autre.
fn over(under: vec4f, c: vec4f) -> vec4f { let a = c.a + under.a * (1.0 - c.a); return vec4f((c.rgb + under.rgb * under.a * (1.0 - c.a)) / max(a, 1e-4), a); }
// Bouffée : sept poses tenues sur deux, petite et sombre, pleine, puis étirée et mangée. `t` : secondes.
fn puff(c0: vec4f, p: vec2f, at: vec2f, size: f32, t: f32, seed: f32, light: vec2f, k: Tones) -> vec4f {
  let pose = floor(t * 11.0); if (t < 0.0 || pose > 7.0) { return c0; } let g = 1.0 - pow(1.0 - min((pose + 1.0) / 4.0, 1.0), 2.0); let old = max(pose - 3.0, 0.0) / 5.0; if (length(p - at) > size * 1.9) { return c0; } var c = vec4f(0.0);
  for (var i = 6; i >= 0 && c.a < 0.995; i--) { let n = f32(i); let h = hash2(vec2f(n, seed)); let a = n * 2.399 + seed; let out_ = size * 0.62 * sqrt((n + 0.4) / 7.0) * (0.35 + 0.65 * g + 0.30 * old); let o = vec2f(cos(a), sin(a) * 0.8) * out_ + vec2f(0.0, size * (0.10 * g + 0.28 * old)); c = lobe(c, p, at + o, size * (0.30 + 0.24 * h.x) * (0.45 + 0.55 * g), seed + n, light, clamp(old * 1.25 - 0.25 * h.y, 0.0, 1.0), k); } return over(c0, c);
}
// Contour qui « bout » : redessiné à chaque pose, jamais au même endroit.
fn boil(p: vec2f, step_: f32) -> vec2f { return vec2f(noise(p * 9.0 + step_ * 7.3), noise(p * 9.0 + step_ * 7.3 + 40.0)) - 0.5; }
// Explosion : flammes franches qui vacillent, fumée qui se dissipe des secondes durant, éclats qui filent.
// `s` : secondes depuis l'éclair ; `count` : volutes.
fn blast(c0: vec3f, p: vec2f, from_: vec2f, size: f32, s: f32, n: f32, body: vec3f, core: vec3f, hot: vec3f, count: i32) -> vec3f {
  let q = p - from_; let l = length(q); if (s < 0.0 || l > size * 2.2) { return c0; } var c = c0; let small = size < 0.8; let wide = min(ratio() * 0.52, 1.0); let run = posed(2.0, s); let frame_ = floor(s * CEL);
  let burst = 1.0 - exp(-run * 4.2); let cool = exp(-run * 1.5); let k = tones(body, hot * (0.10 + 1.5 * cool)); let light = normalize(vec2f(0.15, -0.9)); var smoke = vec4f(0.0);
  if (run < select(4.8, 2.6, small)) { for (var i = count - 1; i >= 0 && smoke.a < 0.995; i--) {
    let j = f32(i); let g = hash2(vec2f(j, n + 60.0)); let ang = j * 2.399 + n; let far_ = sqrt((j + 0.6) / f32(count)) * size * mix(0.62, 1.05, g.x); let at = from_ + vec2f(cos(ang) * wide, sin(ang) * 0.62) * far_ * (0.10 + 0.90 * burst) + vec2f(0.0, 0.055 * run * size); let r = size * (0.13 + 0.12 * g.y) * (0.35 + 0.65 * burst) * (1.0 + 0.10 * run);
    let gone = slip(0.55, 3.6, run * select(1.0, 1.9, small) + 0.9 * (1.0 - far_ / size) + 0.5 * g.x); smoke = lobe(smoke, p, at, r, j + n, light, gone, k);
  } } c = c * (1.0 - smoke.a) + smoke.rgb;
  let flick = select(1.0, select(0.72, 1.06, i32(frame_) % 2 == 0), frame_ >= 3.0); let life = 1.0 - s / (9.0 / CEL) * select(1.0, 1.4, small);
  if (life > 0.0) {
    let spike = needle_star(atan2(q.y, q.x), n + floor(frame_ * 0.5)); let r = size * (0.24 + 0.95 * (1.0 - exp(-s * 16.0))) * flick * (0.45 + 0.55 * life); let edge = l - r * (0.62 + 0.75 * spike);
    var fire = mix(hot, core, ink(edge + r * 0.24, px() * 2.0)); fire = mix(fire, mix(core, vec3f(1.0), 0.45) * 0.95, ink(edge + r * 0.50, px() * 2.0)); c = mix(c, fire, ink(edge, px() * 1.5));
  }
  if (s < 1.6) { let a = (atan2(q.y, q.x) / TAU + 0.5) * 34.0; let e = hash2(vec2f(floor(a), n + 17.0)); let head = size * (0.30 + 1.1 * e.x) * (1.0 - exp(-s * 3.6)); let o = abs(fract(a) - 0.5) * TAU * l / 34.0; let w = size * 0.0075 * (1.0 - s / 1.6); c = mix(c, core, ink(max(o - w * smoothstep(head - 0.12 * size, head, l), abs(l - head + 0.05 * size) - 0.05 * size), px()) * step(0.40, e.y)); }
  return c;
}
fn needle_star(a: f32, seed: f32) -> f32 { let n = 13.0; let x = (a / TAU + 0.5) * n; let i = floor(x); let e = 1.0 - 2.0 * abs(fract(x) - 0.5); return pow(e, 1.6) * (0.35 + 0.65 * hash(vec2f(i, seed))); }
