// Lumières de scène : la lumière est un masque. On calcule d'abord ce qui est éclairé, puis on montre la
// scène au travers ; son bord est doux, et déborde un peu en halo. Détail dans specs/lumieres.md.
fn ink(d: f32, w: f32) -> f32 { return smoothstep(w, -w, d); }
fn seg(p: vec2f, a: vec2f, b: vec2f) -> f32 { let e = b - a; return length(p - a - e * clamp(dot(p - a, e) / max(dot(e, e), 1e-6), 0.0, 1.0)); }
// Tache d'un projecteur : pleine au centre, bord doux, puis un halo. x : lumière, y : halo.
fn spot(d: f32, soft_: f32) -> vec2f { return vec2f(smoothstep(soft_, -soft_, d) * (0.82 + 0.18 * exp(-max(d + soft_, 0.0) * 9.0)), exp(-max(d, 0.0) * 7.0) * 0.16); }
// Le noir d'une salle : on y devine encore les formes.
fn dim(c: vec3f, k: f32) -> vec3f { return mix(vec3f(luma(c)), c, 0.45) * vec3f(0.62, 0.74, 1.0) * k; }
// Ce qu'une lumière rend d'une scène : couleur de la scène, lumière, sans jamais brûler les clairs.
fn lit(c: vec3f, light: vec3f) -> vec3f { let o = c * light; return o / (1.0 + max(luma(o) - 0.80, 0.0) * 0.75); }
// Poussière dans un faisceau.
fn motes(p: vec2f, n: f32) -> f32 {
  var o = 0.0; for (var i = 0; i < 3; i++) { let k = f32(i); let q = p * n * (1.0 + 0.6 * k) + vec2f(0.05 * u.time * (1.0 + 0.3 * k), 0.09 * u.time) + k * 13.0; let id = floor(q); let h = hash2(id); if (h.x < 0.62) { continue; } let g = fract(q) - 0.5 - (vec2f(h.y, fract(h.x * 17.0)) - 0.5) * 0.7; let l = length(g); if (l > 0.12) { continue; } o += smoothstep(0.10 * h.y + 0.02, 0.0, l) * (0.35 + 0.65 * sin(u.time * (0.7 + h.y) + h.x * 30.0)); }
  return max(o, 0.0);
}
// Faisceau vu de côté : de `from_` à `to_`, large de `r0` puis `r1`. Rend sa clarté.
fn beam(p: vec2f, from_: vec2f, to_: vec2f, r0: f32, r1: f32) -> f32 {
  let e = to_ - from_; let n = length(e); let d = e / max(n, 1e-4); let q = p - from_; let x = dot(q, d); if (x < 0.0) { return 0.0; } let k = x / n; let w = mix(r0, r1, min(k, 1.0)); let y = abs(q.x * d.y - q.y * d.x);
  return exp(-pow(y / max(w, 1e-4), 2.0) * 2.4) * smoothstep(1.25, 0.6, k) * (0.45 + 0.55 / (1.0 + 2.5 * k));
}
// Courbe où se promène un projecteur, sans à-coup.
fn stroll(t: f32, k: f32) -> vec2f { return vec2f(sin(t * 0.83 + k * 2.1) + 0.35 * sin(t * 1.91 + k), sin(t * 1.17 + k * 1.3) * 0.8 + 0.3 * sin(t * 0.53 + k * 4.0)) * vec2f(0.72, 0.80); }
// Saut d'un point à l'autre à chaque temps : vif, avec un peu d'élan. `beats` temps par place.
fn hop(k: f32, every: f32) -> vec2f {
  let b = floor(u.subject.w / every); let t = u.subject.w - b * every + min(u.shape.w * 2.0, 1.0); let e = clamp(t / min(every, 1.0) * 1.5, 0.0, 1.0); let s = 1.0 - pow(1.0 - e, 3.0) * cos(e * 4.0);
  let a = hash2(vec2f(b - 1.0, k * 7.0 + 3.0)); let c = hash2(vec2f(b, k * 7.0 + 3.0)); return mix(a, c, s) * 2.0 - 1.0;
}
