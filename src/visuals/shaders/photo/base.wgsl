@group(1) @binding(0) var now: texture_2d<f32>;
@group(1) @binding(1) var before: texture_2d<f32>;
@group(1) @binding(2) var outline: texture_2d<f32>;
@group(1) @binding(3) var smp: sampler;
@group(1) @binding(4) var after: texture_2d<f32>;
@group(1) @binding(5) var pile: texture_2d_array<f32>;
// Dans u.ground : proportions de l'image suivante, vignettes prêtes, arrivée de l'image suivante
// (0 à 1), et vrai si « before » contient l'écran tel qu'il était avant le changement.

// Repère d'une photo : elle remplit l'écran ; une photo en hauteur se pose sur son propre flou.
struct Place { q: vec2f, k: f32 };
fn place(uv: vec2f, aspect: f32, zoom: f32, shift: vec2f) -> Place {
  let p = (uv - 0.5) / zoom + shift; let r = ratio();
  if (aspect > r || aspect < r * 0.62) { return Place(vec2f(p.x * r / aspect, p.y) + 0.5, 1.0 / zoom); }
  return Place(vec2f(p.x, p.y * aspect / r) + 0.5, aspect / r / zoom);
}
fn lod(size: vec2f, k: f32) -> f32 { return max(log2(size.y * k / u.size.y), 0.0); }
fn frame(at: Place) -> f32 { let d = abs(at.q - 0.5) - 0.5; return max(d.x * u.photo.x, d.y); }
fn soft(t: texture_2d<f32>, a: f32, uv: vec2f, level: f32) -> vec3f {
  let r = ratio(); let s = select(vec2f(1.0, a / r), vec2f(r / a, 1.0), a > r) * 0.9; var c = vec3f(0.0);
  for (var i = 0; i < 8; i++) {
    let k = f32(i) * 0.785; let o = vec2f(cos(k), sin(k)) * exp2(level) * 0.9 / vec2f(textureDimensions(t));
    c += textureSampleLevel(t, smp, (uv - 0.5) * s + 0.5 + o, level).rgb;
  }
  return c / 8.0;
}
fn blurry(uv: vec2f, level: f32) -> vec3f {
  let e = relay(); if (e >= 1.0) { return soft(now, u.photo.x, uv, level); }
  return mix(soft(before, u.photo.y, uv, level), soft(now, u.photo.x, uv, level), e);
}
// Changement sans couture : dans un décor qui continue, l'image d'avant cède la place à la nouvelle.
// `relay` en donne l'avancement (1 : c'est fait), `aspect` les proportions du moment.
fn relay() -> f32 { return select(1.0, slip(0.0, 1.0, u.look.w), u.look.w < 1.0 && u.drift.w > 5.5); }
fn aspect() -> f32 { return mix(u.photo.y, u.photo.x, relay()); }
fn at_now(at: Place, uv: vec2f) -> vec3f {
  let c = textureSampleLevel(now, smp, at.q, lod(vec2f(textureDimensions(now)), at.k)).rgb;
  let d = frame(at) / at.k * u.size.y;
  if (d < -1.0 || u.photo.x > ratio() * 0.62) { return c; }
  return mix(c, blurry(uv, 5.0) * 0.45 * (1.0 - 0.5 * exp(-max(d, 0.0) * 0.03)), smoothstep(-1.0, 0.0, d));
}
fn contour(at: Place) -> vec4f {
  let q = clamp(at.q, vec2f(0.0), vec2f(1.0)); var f = textureSampleLevel(outline, smp, q, 0.0);
  f.x += length((at.q - q) * vec2f(u.photo.x, 1.0)); f.x = f.x / at.k; return f;
}
fn inside(f: vec4f) -> f32 { return u.subject.z * smoothstep(0.0025, -0.0025, f.x); }
fn turn(f: vec4f) -> f32 { return fract(atan2(f.z, f.y) / TAU + 1.0); }
fn edges(at: Place, wide: f32) -> f32 {
  let l = lod(vec2f(textureDimensions(now)), at.k) + wide; let e = exp2(l) / vec2f(textureDimensions(now)); let w = vec3f(0.3, 0.59, 0.11);
  let a = dot(textureSampleLevel(now, smp, at.q + vec2f(e.x, 0.0), l).rgb - textureSampleLevel(now, smp, at.q - vec2f(e.x, 0.0), l).rgb, w);
  let b = dot(textureSampleLevel(now, smp, at.q + vec2f(0.0, e.y), l).rgb - textureSampleLevel(now, smp, at.q - vec2f(0.0, e.y), l).rgb, w);
  return length(vec2f(a, b)) * step(frame(at), -0.004);
}
fn sparkle(uv: vec2f) -> vec3f {
  let kind = i32(u.drift.z + 0.5); if (kind == 0) { return vec3f(0.0); }
  let p = uv * vec2f(ratio(), 1.0); var c = vec3f(0.0); let push = 1.0 + 0.6 * u.bass;
  for (var l = 0; l < 5; l++) {
    let k = f32(l); let z = 0.5 + 0.28 * k; var n = 5.0 + 3.0 * k; var move_ = vec2f(0.0); var s = 0.0;
    if (kind == 1) { move_ = vec2f(0.012 * sin(u.time * 0.2 + k), 0.012) * u.time * z; s = 0.0016; }
    if (kind == 2) { move_ = vec2f(0.02 * sin(u.time * 0.3 + k * 2.0), -0.10 * z) * u.time; s = 0.0030; n = 6.0 + 4.0 * k; }
    if (kind == 4) { move_ = vec2f(0.03 * sin(u.time * 0.5 + k), 0.12 * z) * u.time; s = 0.0020; }
    if (kind == 5) { move_ = vec2f(0.01, 0.006) * u.time * z; s = 0.0022; }
    if (kind == 3) {
      let q = (p + vec2f(uv.y * 0.10, 0.0)) * vec2f(38.0 + 14.0 * k, 1.3 + 0.2 * k) + vec2f(k * 7.0, -u.time * (1.9 + 0.5 * k));
      let h = hash(floor(q)); let f = fract(q) - 0.5;
      c += vec3f(0.75, 0.85, 1.0) * step(0.72, h) * smoothstep(0.10, 0.0, abs(f.x)) * smoothstep(0.32, 0.0, abs(f.y)) * 0.16; continue;
    }
    let q = (p + move_) * n + k * 17.3; let id = floor(q); let h = hash(id); if (h < 0.35) { continue; } let g = hash(id + 4.0);
    let o = (vec2f(h, g) - 0.5) * 0.6; let d = length(fract(q) - 0.5 - o) / n; let r = s * (0.5 + g) * z * push;
    // Presque tout l'écran est loin d'un grain : rien à y calculer.
    if (d > r * 9.0) { continue; } let v = smoothstep(r * 1.3, r * 0.3, d) + 0.35 * exp(-d / r * 0.55);
    if (kind == 4) { c += mix(vec3f(1.0, 0.45, 0.12), u.accent.rgb, 0.25) * v * (0.5 + 1.2 * band(g)) * (0.3 + uv.y); }
    else if (kind == 5) { c += u.accent.rgb * v * pow(0.5 + 0.5 * sin(u.time * (1.0 + 2.0 * g) + h * 40.0), 3.0) * (0.6 + 1.6 * band(g)); }
    else { c += vec3f(1.0) * v * select(0.34, 0.75, kind == 2); }
  }
  return c;
}
// Traînée lumineuse d'une barre : pleine au pied, douce au bout.
fn bars(d: f32, s: f32, n: f32, tall: f32, thick: f32) -> vec2f {
  let id = floor(s * n); let v = loopband((id + 0.5) / n + 0.25); let h = 0.006 + tall * v * v;
  let side = abs(fract(s * n) - 0.5); return vec2f(smoothstep(0.36, 0.26, side) * smoothstep(h, h - 0.004, d) * step(thick, d), v);
}
fn glitch(uv: vec2f, force: f32) -> vec2f {
  let t = floor(u.time * 14.0); let y = floor(uv.y * (8.0 + 30.0 * hash(vec2f(t, 1.0)))); let h = hash(vec2f(y, t));
  return uv + vec2f((h - 0.5) * step(1.0 - 0.5 * force, hash(vec2f(y, t + 5.0))) * 0.22 * force, 0.0);
}
// L'image affichée, à cet endroit de l'écran, et sa version très floue.
fn shot(v: View, uv: vec2f) -> vec3f { return at_now(place(uv, u.photo.x, v.zoom, v.shift), uv); }
fn far(uv: vec2f) -> vec3f { return blurry(uv, 5.0); }
// L'image suivante ; tant qu'elle n'est pas arrivée, celle de l'écran la remplace.
fn coming(uv: vec2f, zoom: f32) -> vec3f {
  let at = place(uv, u.ground.x, zoom, vec2f(0.0)); let size = vec2f(textureDimensions(after)); let q = clamp(at.q, vec2f(0.0), vec2f(1.0));
  let out_ = smoothstep(0.0, 0.002, length(at.q - q)); let c = textureSampleLevel(after, smp, q, mix(lod(size, at.k), 6.0, out_)).rgb * (1.0 - 0.6 * out_);
  if (u.ground.z >= 1.0) { return c; }
  let b = place(uv, u.photo.x, zoom, vec2f(0.0)); return mix(textureSampleLevel(now, smp, b.q, lod(vec2f(textureDimensions(now)), b.k)).rgb, c, u.ground.z);
}
// Une vignette du dossier. `tall` : sa hauteur à l'écran, l'écran entier valant 1.
fn tile(i: f32, q: vec2f, tall: f32) -> vec3f {
  let k = i32(abs(i) + 0.5) % 16; let l = max(log2(px() / max(tall, 0.001)) + 10.0, 0.0);
  if (f32(k) >= u.ground.y) { let a = u.photo.x; return textureSampleLevel(now, smp, (q - 0.5) * min(vec2f(1.0 / a, a), vec2f(1.0)) + 0.5, l + 1.0).rgb; }
  return textureSampleLevel(pile, smp, q, k, l).rgb;
}
// Une note de jeu : secondes avant elle, et ce qu'elle est.
fn gem(i: i32) -> vec2f { let c = i / 2; var v = u.view[c % 4]; if (c > 3) { v = u.before[c - 4]; } return select(v.zw, v.xy, i % 2 == 0); }
// Clarté moyenne de l'image.
fn mean_() -> f32 { return luma(textureSampleLevel(now, smp, vec2f(0.5), 16.0).rgb); }
// Milieu du sujet, sinon un peu au-dessus du centre.
fn heart() -> vec2f { return select(vec2f(0.5, 0.44), u.subject.xy / vec2f(u.photo.x, 1.0), u.subject.z > 0.5); }
// Morceau de l'image dans un cadre : `q` de −0,5 à 0,5, `shape` sa largeur sur sa hauteur, `mid` et
// `span` la part visée, `tall` la hauteur du cadre à l'écran.
fn cut_(t: texture_2d<f32>, a: f32, q: vec2f, shape: f32, mid: vec2f, span: f32, tall: f32) -> vec3f {
  let cut = vec2f(min(shape / a, 1.0), min(a / shape, 1.0)) * span; let at = clamp(mid, cut * 0.5, 1.0 - cut * 0.5) + q * cut;
  return textureSampleLevel(t, smp, at, lod(vec2f(textureDimensions(t)), cut.y / max(tall, 0.001))).rgb;
}
fn crop(q: vec2f, shape: f32, mid: vec2f, span: f32, tall: f32) -> vec3f {
  let e = relay(); let c = cut_(now, u.photo.x, q, shape, mid, span, tall); if (e >= 1.0) { return c; }
  // Un trait de lumière passe d'un bord à l'autre et laisse la nouvelle image derrière lui.
  let d = e * 1.3 - 0.15 - (q.x + 0.5) - 0.10 * q.y; let old = cut_(before, u.photo.y, q, shape, mid, span, tall);
  return mix(old, c, smoothstep(-0.02, 0.02, d)) + mix(u.accent.rgb, vec3f(1.0), 0.5) * exp(-abs(d) * 34.0) * 0.7;
}
// L'image à une place fixe, plus ou moins floue : `level` 0 la rend nette.
fn held(t: texture_2d<f32>, aspect: f32, uv: vec2f, level: f32) -> vec3f {
  let at = place(uv, aspect, 1.06 + (0.012 * u.bass + 0.010 * u.beat) * u.look.y, vec2f(0.0)); let size = vec2f(textureDimensions(t)); let l = lod(size, at.k); if (level < 0.15) { return textureSampleLevel(t, smp, at.q, l).rgb; }
  // Huit prises en cercle : le flou reste rond, sans carrés.
  let reach = exp2(level) * 0.95 / size; var c = vec3f(0.0); for (var i = 0; i < 8; i++) { let a = f32(i) * 0.785 + 0.4; c += textureSampleLevel(t, smp, at.q + vec2f(cos(a), sin(a)) * reach * select(0.55, 1.0, i % 2 == 0), max(l, level)).rgb; } return c / 8.0;
}
// Une photo en hauteur se pose sur son propre flou, comme partout.
fn whole(t: texture_2d<f32>, aspect: f32, uv: vec2f, level: f32) -> vec3f {
  let c = held(t, aspect, uv, level); let r = ratio(); if (aspect > r * 0.62) { return c; }
  let half_ = 0.5 * aspect / r * 1.06; let d = (abs(uv.x - 0.5) - half_) * r; let soft_ = 0.0015 + 0.030 * min(level, 1.0); if (d < -soft_) { return c; } return mix(c, soft(t, aspect, uv, 5.0) * 0.45, smoothstep(-soft_, soft_, d));
}
// Ce qu'un effet reçoit : la photo en place, le contour du sujet et sa couleur.
struct View { uv0: vec2f, uv: vec2f, at: Place, f: vec4f, m: f32, col: vec3f, zoom: f32, shift: vec2f, force: f32 };
fn view(uv0: vec2f, uv: vec2f) -> View {
  let age = u.look.z; let force = u.look.y;
  let zoom = 1.07 + 0.05 * min(age * 0.06, 1.0) + (0.020 * u.bass + 0.014 * u.beat) * force;
  let shift = u.drift.xy * 0.028 * (min(age * 0.05, 1.5) - 0.5);
  let at = place(uv, u.photo.x, zoom, shift); let f = contour(at);
  let col = mix(u.accent.rgb, u.second.rgb, 1.0 - abs(turn(f) * 2.0 - 1.0));
  return View(uv0, uv, at, f, inside(f), col, zoom, shift, force);
}
fn scene(uv: vec2f) -> vec3f { return effect(view(uv, uv)); }
fn earlier(uv: vec2f, zoom: f32) -> vec3f {
  // L'écran d'avant porte déjà l'ombre des bords : elle est retirée ici, puisqu'elle revient à la fin.
  if (u.ground.w > 0.5) { let q = (uv - 0.5) * 1.12 / zoom + 0.5; return textureSampleLevel(before, smp, q, 0.0).rgb / vignette(q, 0.35); }
  let at = place(uv, u.photo.y, zoom, vec2f(0.0));
  return textureSampleLevel(before, smp, at.q, lod(vec2f(textureDimensions(before)), at.k)).rgb * step(max(abs(at.q.x - 0.5), abs(at.q.y - 0.5)), 0.5);
}
// Changement dans le noir : la lumière baisse, l'image change, la lumière revient.
fn turn_off() -> f32 { if (u.look.w >= 1.0 || u.drift.w < 5.5) { return 0.0; } return smoothstep(0.0, 0.8, 1.0 - abs(u.look.w * 2.0 - 1.0)); }
fn scene_(v: View) -> vec3f { if (u.look.w < 0.5 && u.drift.w > 5.5) { return earlier(v.uv, 1.12); } return shot(v, v.uv); }
// L'effet n'est calculé qu'à un endroit du code : le shader reste petit et vite construit.
@fragment fn fs(in: Out) -> @location(0) vec4f {
  let t = u.look.w; let e = t * t * (3.0 - 2.0 * t); let k = sin(t * 3.14159); let uv = in.uv;
  let kind = select(-1, i32(u.drift.w + 0.5), t < 1.0); var q = uv;
  if (kind == 1) { q = (uv - 0.5) * (1.0 + 0.5 * (1.0 - e)) + 0.5; }
  if (kind == 2) { q = glitch(uv, k); }
  var c = scene(q);
  if (kind >= 0) {
    let old = earlier(select(uv, q, kind == 2), select(1.12, 1.12 + e * 0.9, kind == 1));
    switch kind {
      case 1: { c = mix(old, c, smoothstep(0.35, 0.75, e)); }
      case 2: { c = select(old, c, hash(vec2f(floor(q.y * 18.0), floor(u.time * 16.0))) < e) + u.accent.rgb * k * 0.12; }
      case 3: { let n = fbm(uv * vec2f(ratio(), 1.0) * 5.0 + u.photo.w) * 1.15; let d = e * 1.2 - 0.1 - n; c = mix(old, c, smoothstep(-0.01, 0.01, d)) + u.accent.rgb * exp(-abs(d) * 45.0) * 1.2; }
      case 5: {
        // Le spectre monte et découvre la nouvelle image.
        let n = 56.0; let x = (floor(uv.x * n) + 0.5) / n; let b = band(abs(x * 2.0 - 1.0) * 0.9); let d = uv.y - 1.06 + e * 1.16 + k * (0.50 * b - 0.12) + 0.03 * k * hash(vec2f(x * 90.0, 2.0));
        c = mix(old, c, clamp(d * u.size.y, 0.0, 1.0)) + tint(x) * exp(-abs(d) * 70.0) * k * 0.9;
      }
      case 4: { let d = e * 1.2 - 0.1 - uv.x * 0.8 - uv.y * 0.2; c = mix(old, c, smoothstep(-0.02, 0.02, d)) + mix(u.accent.rgb, vec3f(1.0), 0.4) * exp(-abs(d) * 30.0) * 0.8; }
      case 6: {}
      default: { c = mix(old, c, e); }
    }
  }
  c += sparkle(uv) * select(1.0, e, u.ground.w > 0.5 && kind >= 0 && kind != 6); return dither(c * vignette(uv, 0.35), uv);
}
