// Mots animés par les basses. Un effet reçoit `p`, sa position en cadratins depuis le milieu du mot (y
// vers le bas), et rend une couleur déjà multipliée par sa part opaque : la lumière seule s'ajoute.
// Seules les basses comptent ici : jamais u.beat, u.bands ni le reste du spectre.
struct Glyph { at: vec4f, source: vec4f };
struct Words {
  // lettres du mot, lettres en réserve, largeur et hauteur en cadratins
  size: vec4f,
  // centre (0 à 1), hauteur d'un cadratin en hauteurs d'image, part visible
  place: vec4f,
  // secondes depuis l'arrivée, tirage au sort, numéro du mot, lignes
  life: vec4f,
  // basses : nombre, secondes depuis la dernière, sa force, niveau
  low: vec4f,
  // usage (0 scène, 1 écran, 2 photo), vrai derrière le sujet, intensité, basses reçues par ce mot
  mode: vec4f,
  // par ligne : milieu, demi-hauteur, bord gauche, colonnes par cadratin ; puis la lettre de chacune
  rows: array<vec4f, 3>,
  cols: array<vec4u, 12>,
  glyphs: array<Glyph, 40>,
};
@group(1) @binding(0) var sheet: texture_2d<f32>;
@group(1) @binding(1) var smp: sampler;
@group(1) @binding(2) var<uniform> w: Words;
@group(1) @binding(3) var outline: texture_2d<f32>;

// --- Basses
// Vaut la force de la basse quand elle frappe, puis retombe, d'autant plus vite que `k` est grand.
fn kick(k: f32) -> f32 { return exp(-w.low.y * k) * (0.5 + 0.5 * w.low.z) * w.mode.z; }
fn level() -> f32 { return w.low.w; }
fn hit() -> f32 { return w.low.x; }
// Compteur de basses qui glisse vers sa nouvelle valeur au lieu de sauter.
fn steps(k: f32) -> f32 { return w.low.x + 1.0 - exp(-w.low.y * k); }
fn count() -> i32 { return i32(w.size.x); }
// Tirages au sort : fixe pour ce mot, ou nouveau à chaque basse.
fn fate(k: f32) -> f32 { return hash(vec2f(w.life.y * 911.0 + k, w.life.z)); }
fn dice(k: f32) -> f32 { return hash(vec2f(hit() + 0.5, k)); }

// --- Couleurs : celles choisies, toujours assez vives pour briller
fn lively(c: vec3f) -> vec3f { return c / max(max(c.r, max(c.g, c.b)), 0.02); }
fn one() -> vec3f { return lively(u.accent.rgb); }
fn two() -> vec3f { return lively(u.second.rgb); }
// Une couleur franche par basse.
fn bright_(k: f32) -> vec3f { let c = hue(fract(k * 0.381966)); return mix(c, vec3f(1.0), 0.30 * c.b * (1.0 - c.g)); }

// --- Lettres
fn px() -> f32 { return 1.0 / (u.size.y * w.place.z); }
fn letter(i: i32, q: vec2f) -> f32 {
  let g = w.glyphs[i]; let c = clamp(q, -g.at.zw, g.at.zw); let e = 0.5 / vec2f(textureDimensions(sheet));
  let t = clamp(g.source.xy + (c / g.at.zw * 0.5 + 0.5) * g.source.zw, g.source.xy + e, g.source.xy + g.source.zw - e);
  return textureSampleLevel(sheet, smp, t, 0.0).r + length(q - c);
}
// Distance au mot, lettre la plus proche, position dans cette lettre. `pose` déplace chaque lettre :
// décalage, rotation, agrandissement.
struct Hit { d: f32, i: i32, q: vec2f };
fn word(p: vec2f) -> Hit { return within(p, 100.0); }
// La même, sans rien lire des lettres plus loin que `far` : pour les effets qui y regardent souvent.
fn within(p: vec2f, far: f32) -> Hit {
  var best = Hit(far, 0, vec2f(9.0));
  // La ligne la plus proche d'abord, puis dans chacune la lettre de cette colonne et ses voisines.
  let n = i32(w.life.w); var first = 0; for (var r = 1; r < n; r++) { if (abs(p.y - w.rows[r].x) < abs(p.y - w.rows[first].x)) { first = r; } }
  for (var l = 0; l < n; l++) {
    let row = (first + l) % n; let r = w.rows[row]; if (abs(p.y - r.x) - r.y - 0.2 >= best.d) { continue; }
    let e = column(row, p.x);
    for (var t = 0; t < 3; t++) {
      let i = e + (t & 1) - (t >> 1u); if (i < 0 || i >= count()) { continue; }
      let g = w.glyphs[i].at; let s = pose(i); let q = rot(-s.z) * (p - g.xy - s.xy) / s.w;
      if (length(max(abs(q) - g.zw, vec2f(0.0))) * s.w >= best.d) { continue; }
      let d = letter(i, q) * s.w; if (d < best.d) { best = Hit(d, i, q); }
    }
  }
  return best;
}
fn column(row: i32, x: f32) -> i32 {
  let r = w.rows[row]; let c = row * 64 + clamp(i32((x - r.z) * r.w), 0, 63);
  return i32((w.cols[c / 16][(c / 4) % 4] >> u32((c % 4) * 8)) & 255u);
}
// Lueur large de toutes les lettres à la fois : `a` par lettre, sans couture entre deux voisines.
fn near(p: vec2f, i: i32, r: f32) -> f32 { let g = w.glyphs[i].at; return exp(-length(max(abs(p - g.xy) - g.zw + 0.16, vec2f(0.0))) / r); }
// Une lettre de réserve à la place de la lettre `i`.
fn swapped(p: vec2f, i: i32, k: f32) -> f32 {
  let n = max(i32(w.size.y), 1); let j = count() + i32(k * f32(n)) % n;
  return letter(j, p - w.glyphs[i].at.xy);
}

// --- Encres
fn soft_(d: f32, e: f32) -> f32 { return clamp(0.5 - d / max(e, px()), 0.0, 1.0); }
fn ink(d: f32) -> f32 { return clamp(0.5 - d / px(), 0.0, 1.0); }
fn stroke(d: f32, r: f32) -> f32 { return ink(abs(d) - r); }
fn paint(c: vec3f, a: f32) -> vec4f { return vec4f(c * a, a); }
fn light(c: vec3f) -> vec4f { return vec4f(c, 0.0); }
fn upon(top: vec4f, under: vec4f) -> vec4f { return top + under * (1.0 - top.a); }
// Pénombre autour du mot : il reste lisible sur une image claire.
fn dusk(d: f32, r: f32, k: f32) -> vec4f { return vec4f(0.0, 0.0, 0.0, k * exp(-max(d, 0.0) / r)); }
// Tube de néon : cœur blanc, verre coloré, lueur. `r` : demi-épaisseur du tube.
fn neon(d: f32, r: f32, c: vec3f, power: f32) -> vec4f { return tube(d, r, c, power) + light(halo(d, c, power)); }
// Le tube seul, puis sa lueur au loin : quand une lettre s'éteint, le mur reste éclairé par les autres.
fn tube(d: f32, r: f32, c: vec3f, power: f32) -> vec4f {
  let a = abs(d); let core = smoothstep(r, r * 0.2, a); let glass = smoothstep(r * 1.7, r * 0.8, a); let glow = 0.55 * exp(-a / (r * 2.6));
  return vec4f((c * (glass * 0.9 + glow) + vec3f(0.85) * core * min(power, 1.0)) * power, glass * min(power * 1.4, 1.0));
}
fn halo(d: f32, c: vec3f, power: f32) -> vec3f { let a = abs(d); return c * (0.20 * exp(-a / 0.16) + 0.08 * exp(-a / 0.5)) * power; }
// Tube éteint.
fn dead(d: f32, r: f32) -> vec4f { let a = abs(d); return paint(vec3f(0.16, 0.16, 0.20) + 0.18 * smoothstep(r * 0.7, 0.0, a), 0.75 * ink(a - r * 1.2)); }

// --- Décors de l'animation « Texte »
fn pool(uv: vec2f) -> f32 { let q = (uv - vec2f(0.5, 0.48)) * vec2f(1.0, 1.25); return exp(-dot(q, q) * 5.0); }
fn room(uv: vec2f) -> vec3f {
  let k = kick(3.0); let g = ground(); let c = u.back.rgb * 0.5 + 0.012;
  if (uv.y > g) { let d = (uv.y - g) / (1.0 - g); return c * (0.55 - 0.3 * d) + two() * 0.035 * exp(-d * 4.0) * (0.6 + k); }
  let mist = fbm(uv * vec2f(ratio(), 1.0) * 2.2 + vec2f(u.time * 0.03, 0.0));
  return c * (0.8 + 0.5 * uv.y) + mix(two(), one(), uv.x) * pool(uv) * (0.045 + 0.09 * k + 0.05 * level()) * (0.5 + mist);
}
fn wall(uv: vec2f) -> vec3f {
  let g = ground(); if (uv.y > g) { return room(uv); }
  let p = uv * vec2f(ratio(), 1.0) * 11.0; let row = floor(p.y * 2.0); let q = vec2f(p.x + 0.5 * (row % 2.0), p.y * 2.0);
  let f = abs(fract(q) - 0.5); let id = floor(q); let e = max(1.6 * 11.0 / u.size.y, 0.02);
  let brick = smoothstep(0.47, 0.47 - e, f.x) * smoothstep(0.44, 0.44 - e * 2.0, f.y); let tone = 0.6 + 0.4 * hash(id) + 0.45 * (fbm(p * vec2f(5.0, 7.0)) - 0.5);
  let base = mix(vec3f(0.030, 0.028, 0.032), mix(vec3f(0.16, 0.075, 0.06), u.back.rgb, 0.25) * tone, brick);
  let lit = pool(uv); return base * (0.35 + 1.5 * lit) + base * mix(two(), one(), uv.x) * lit * (1.2 + 7.0 * kick(3.0) + 2.0 * level());
}
fn stars(uv: vec2f) -> vec3f {
  var c = u.back.rgb * 0.10 + two() * 0.05 * fbm(uv * vec2f(ratio(), 1.0) * 3.0 + 4.0) * (0.6 + 0.8 * level());
  for (var l = 0; l < 3; l++) {
    let n = 14.0 + 16.0 * f32(l); let q = (uv - 0.5) * vec2f(ratio(), 1.0) * n + f32(l) * 7.3; let id = floor(q); let h = hash(id);
    if (h > 0.55) { let o = (vec2f(hash(id + 3.0), hash(id + 9.0)) - 0.5) * 0.7; let d = length(fract(q) - 0.5 - o) / n; c += vec3f(0.8, 0.9, 1.0) * smoothstep(0.0022, 0.0, d) * (0.3 + 0.7 * h); }
  }
  return c;
}
fn paper(uv: vec2f) -> vec3f {
  let c = mix(lively(mix(u.back.rgb, two(), 0.35)), vec3f(1.0), 0.10) * 0.62; let q = rot(0.5) * ((uv - 0.5) * vec2f(ratio(), 1.0)) * 46.0;
  let r = 0.12 + 0.34 * smoothstep(0.1, 0.8, distance(uv, vec2f(0.5))) + 0.05 * kick(4.0); let d = length(fract(q) - 0.5);
  return mix(c, c * 0.72, smoothstep(r + 0.06, r - 0.06, d));
}
fn tube_(uv: vec2f) -> vec3f {
  let lines = 0.72 + 0.28 * sin(uv.y * u.size.y * 0.9); let roll = exp(-abs(fract(uv.y - u.time * 0.08) - 0.5) * 9.0);
  return (u.back.rgb * 0.20 + one() * (0.012 + 0.030 * pool(uv) + 0.012 * roll + 0.05 * kick(5.0) * pool(uv))) * lines;
}

// --- Entrées
fn place_(uv: vec2f) -> vec2f { return (uv - w.place.xy) * vec2f(ratio(), 1.0) / w.place.z; }
// Le mot arrive un peu trop grand et trop clair, puis se pose.
fn shown(uv: vec2f) -> vec4f {
  let t = w.life.x; let pop = 1.0 + 0.16 * exp(-t * 10.0) + 0.06 * (1.0 - w.place.w);
  var c = effect(place_(uv) / pop, uv) * w.place.w * w.place.w; c = vec4f(c.rgb * (1.0 + 0.9 * exp(-t * 7.0)), min(c.a, 1.0));
  // Trop de lumière tend vers le blanc, comme sur une vraie photo.
  let m = max(c.r, max(c.g, c.b)); if (m > 1.0) { c = vec4f(mix(c.rgb / m, vec3f(1.0), 1.0 - exp(-(m - 1.0) * 0.45)), c.a); }
  return c;
}
@fragment fn over(in: Out) -> @location(0) vec4f {
  var c = shown(in.uv); if (max(c.a, max(c.r, max(c.g, c.b))) < 0.002) { discard; }
  if (w.mode.y > 0.5) {
    // Le sujet passe devant ; un peu de lumière déborde sur ses bords.
    let d = textureSampleLevel(outline, smp, in.uv, 0.0).x; let k = smoothstep(-0.0015, 0.0025, d);
    c = vec4f(c.rgb * (k + (1.0 - k) * 0.20 * exp(min(d, 0.0) * 45.0)), c.a * k);
  }
  return vec4f(max(c.rgb + (hash(in.uv * u.size + u.time) - 0.5) / 255.0, vec3f(0.0)), c.a);
}
@fragment fn fs(in: Out) -> @location(0) vec4f {
  let g = ground(); var q = in.uv; var k = 1.0;
  if (q.y > g) {
    // Reflet dans un sol poli, un peu froissé.
    let d = q.y - g; q = vec2f(q.x + (noise(vec2f(q.x * 9.0, q.y * 70.0 - u.time)) - 0.5) * 0.10 * d, g - d * 1.15); k = 0.42 * exp(-d * 6.5);
  }
  var c = decor(in.uv); if (count() > 0) { let i = shown(q); c = c * (1.0 - i.a * k) + i.rgb * k; }
  return dither(min(c, vec3f(1.0)) * vignette(in.uv, 0.30), in.uv);
}
