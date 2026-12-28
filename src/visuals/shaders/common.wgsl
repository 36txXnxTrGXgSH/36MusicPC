struct Uniforms {
  size: vec2f, time: f32, beat: f32,
  energy: f32, bass: f32, left: f32, right: f32,
  accent: vec4f, second: vec4f, back: vec4f,
  // variante, intensité, âge de la photo, avancement de la transition
  look: vec4f,
  // proportions de la photo et de la précédente, longueur du contour, tirage au sort
  photo: vec4f,
  // direction de la caméra, particules, type de transition
  drift: vec4f,
  // centre du sujet, vrai si un contour existe, temps forts cumulés
  subject: vec4f,
  bands: array<vec4f, 16>,
  wave: array<vec4f, 64>,
  // Pose de la couche : mélange, opacité, décalage, agrandissement
  layer: vec4f,
  // symétrie, inversion, part des détails permise, temps depuis le dernier temps fort
  shape: vec4f,
  // graves, médiums, aigus, intensité du passage (0 calme, 1 montée, 2 plein, 3 relâche)
  level1: vec4f,
  // sub-bass, bass, bas médiums, médiums ; hauts médiums, présence, brillance, nouveauté
  level2: array<vec4f, 2>,
  // attaques des graves, médiums, aigus ; couleur du son
  onset: vec4f,
  notes: array<vec4f, 3>,
  // avancement dans le temps, la mesure, la section ; secondes avant la suivante
  place: vec4f,
  // graine du morceau, tonalité (−1 inconnue), force du passage, part de bruit
  track: vec4f,
  // position dans le morceau, mesure, section, vrai si la carte est prête
  walk: vec4f,
  // crêtes du spectre, qui retombent lentement
  peaks: array<vec4f, 16>,
  // Mondes 3D : chemin parcouru, durée de l'image, tempo, élan de la caméra
  go: vec4f,
  // Mondes : première rangée, son décalage, première rangée à écrire, vrai s'il faut tout recommencer
  ground: vec4f,
  // œil et distance de netteté ; droite, haut et avant de l'image
  eye: vec4f, side: vec4f, up: vec4f, ahead: vec4f,
  view: mat4x4f, before: mat4x4f,
  // Heure (0 à minuit, 0,5 à midi), nuages, pluie, dernier éclair (numéro, puis son âge sur 64)
  sky: vec4f,
  // Lieu quitté, lieu suivant, secondes avant d'y entrer, sol mouillé
  land: vec4f,
};
@group(0) @binding(0) var<uniform> u: Uniforms;

struct Out { @builtin(position) pos: vec4f, @location(0) uv: vec2f };

@vertex fn vs(@builtin(vertex_index) i: u32) -> Out {
  let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
  return Out(vec4f(p * 2.0 - 1.0, 0.0, 1.0), vec2f(p.x, 1.0 - p.y));
}

fn band(x: f32) -> f32 {
  let f = clamp(x, 0.0, 1.0) * 63.0;
  let i = u32(f); let j = min(i + 1u, 63u);
  return mix(u.bands[i / 4u][i % 4u], u.bands[j / 4u][j % 4u], fract(f));
}
fn peak(x: f32) -> f32 {
  let i = u32(clamp(x, 0.0, 1.0) * 63.0); return u.peaks[i / 4u][i % 4u];
}
fn wave(x: f32) -> f32 {
  let f = clamp(x, 0.0, 1.0) * 255.0;
  let i = u32(f); let j = min(i + 1u, 255u);
  return mix(u.wave[i / 4u][i % 4u], u.wave[j / 4u][j % 4u], fract(f));
}
// Hachage entier : exact d'une case à l'autre, contrairement aux variantes à base de sinus.
fn hash(p: vec2f) -> f32 {
  let q = bitcast<vec2u>(vec2i(floor(p * 16.0)));
  var h = q.x * 1597334677u ^ q.y * 3812015801u;
  h = (h ^ (h >> 16u)) * 2246822519u;
  h = (h ^ (h >> 13u)) * 3266489917u;
  return f32(h ^ (h >> 16u)) / 4294967295.0;
}
fn noise(p: vec2f) -> f32 {
  let i = floor(p); let f = fract(p); let s = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2f(1.0, 0.0)), s.x),
             mix(hash(i + vec2f(0.0, 1.0)), hash(i + vec2f(1.0, 1.0)), s.x), s.y);
}
fn fbm(q: vec2f) -> f32 {
  var p = q; var v = 0.0; var a = 0.5;
  // Le dernier détail se perd dans une image réduite.
  let n = select(4, 3, u.shape.z < 0.7);
  for (var i = 0; i < n; i++) { v += a * noise(p); p = p * 2.03 + vec2f(17.0, 9.0); a *= 0.5; }
  return v;
}
fn hue(h: f32) -> vec3f {
  return clamp(abs(fract(vec3f(h, h + 0.6667, h + 0.3333)) * 6.0 - 3.0) - 1.0, vec3f(0.0), vec3f(1.0));
}
// Trame légère contre les bandes de couleur dans les dégradés sombres.
fn dither(c: vec3f, uv: vec2f) -> vec4f {
  return vec4f(c + (hash(uv * u.size + u.time) - 0.5) / 255.0, 1.0);
}

const TAU: f32 = 6.2831853;
fn variant() -> i32 { return i32(u.look.x + 0.5); }
fn rot(a: f32) -> mat2x2f { return mat2x2f(cos(a), sin(a), -sin(a), cos(a)); }
fn ratio() -> f32 { return u.size.x / u.size.y; }
fn tint(t: f32) -> vec3f { return mix(u.second.rgb, u.accent.rgb, clamp(t, 0.0, 1.0)); }
// Position repliée : une bande de spectre qui se referme sans couture.
fn loopband(s: f32) -> f32 { return band(1.0 - abs(fract(s) * 2.0 - 1.0)); }
fn film(c: vec3f) -> vec3f { return 1.0 - exp(-max(c, vec3f(0.0)) * 1.3); }
fn vignette(uv: vec2f, k: f32) -> f32 { return 1.0 - k * pow(distance(uv, vec2f(0.5)) * 1.35, 2.0); }
fn note(i: i32) -> f32 { let k = u32((i % 12 + 12) % 12); return u.notes[k / 4u][k % 4u]; }
fn sub(i: i32) -> f32 { let k = u32(clamp(i, 0, 6)); return u.level2[k / 4u][k % 4u]; }
// Tirage fixe pour un morceau donné.
fn luck(k: f32) -> f32 { return hash(vec2f(u.track.x * 61.0 + k, k * 3.0 + 1.0)); }
// Couleur de la tonalité : les douze notes font le tour du cercle des teintes, par quintes.
fn keyhue() -> f32 { let k = u.track.y; if (k < 0.0) { return fract(u.track.x); } return fract(k * 7.0 / 12.0); }
// Repère centré, au rapport de l'image.
fn centre(uv: vec2f) -> vec2f { return (uv - 0.5) * vec2f(ratio(), 1.0); }
