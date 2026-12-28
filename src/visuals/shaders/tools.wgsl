// Petits outils des effets du diaporama et des animations dessinées.
// Distance au bord d'un rectangle arrondi ; `covered` : part du point qu'il couvre.
fn px() -> f32 { return 1.0 / u.size.y; }
fn box(p: vec2f, half_: vec2f, r: f32) -> f32 { let q = abs(p) - half_ + r; return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - r; }
fn covered(d: f32) -> f32 { return clamp(0.5 - d * u.size.y, 0.0, 1.0); }
// Deux tirages pour le prix d'un : les deux moitiés du même nombre.
fn hash2(p: vec2f) -> vec2f {
  let q = bitcast<vec2u>(vec2i(floor((p + 0.5) * 16.0))); var h = q.x * 1597334677u ^ q.y * 3812015801u;
  h = (h ^ (h >> 16u)) * 2246822519u; h = (h ^ (h >> 13u)) * 3266489917u; h = h ^ (h >> 16u);
  return vec2f(f32(h & 0xffffu), f32(h >> 16u)) / 65535.0;
}
// Compte un cran tous les `every` temps forts ; chaque cran arrive en douceur.
fn notch(every: f32) -> f32 {
  let i = floor(u.subject.w / every);
  return i - 1.0 + select(1.0, smoothstep(0.0, 0.42, u.shape.w), u.subject.w - i * every < 0.5);
}
// Mise en scène : numéro de l'événement en cours, secondes depuis lui, secondes avant le prochain, et
// rang depuis l'arrivée de l'image.
fn since() -> f32 { return u.eye.y; }
fn until() -> f32 { return u.eye.z; }
// Avance en douceur de 0 à 1 entre deux instants.
fn slip(a: f32, b: f32, x: f32) -> f32 { let t = clamp((x - a) / (b - a), 0.0, 1.0); return t * t * (3.0 - 2.0 * t); }
// Tracé brisé, comme une fissure : droit d'un tirage au suivant.
fn zigzag(x: f32, s: f32) -> f32 { let i = floor(x); return mix(hash(vec2f(i, s)), hash(vec2f(i + 1.0, s)), x - i) - 0.5; }
fn luma(c: vec3f) -> f32 { return dot(c, vec3f(0.3, 0.59, 0.11)); }
