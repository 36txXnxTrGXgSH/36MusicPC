// L'image se révèle comme une page de bande dessinée : les cases s'ouvrent une à une, la page tourne,
// puis la pleine page arrive en couleur.
struct Case_ { r: vec4f, way: vec2f, mid: vec2f, span: f32, other: bool };
fn case_(i: i32) -> Case_ {
  let h = heart();
  switch i {
    case 0: { return Case_(vec4f(0.0, 0.0, 1.0, 0.33), vec2f(1.0, 0.0), h, 0.62, false); }
    case 1: { return Case_(vec4f(0.0, 0.35, 0.47, 0.66), vec2f(-1.0, 0.0), h + vec2f(-0.16, 0.10), 0.36, false); }
    case 2: { return Case_(vec4f(0.49, 0.35, 1.0, 0.66), vec2f(0.0, 1.0), vec2f(0.5, 0.45), 0.80, true); }
    case 3: { return Case_(vec4f(0.0, 0.68, 1.0, 1.0), vec2f(-1.0, 0.0), vec2f(0.5, 0.72), 0.94, false); }
    case 4: { return Case_(vec4f(0.0, 0.0, 0.56, 0.47), vec2f(0.0, -1.0), h, 0.46, false); }
    case 5: { return Case_(vec4f(0.58, 0.0, 1.0, 0.47), vec2f(1.0, 0.0), h + vec2f(0.18, -0.06), 0.40, false); }
    default: { return Case_(vec4f(0.0, 0.49, 1.0, 1.0), vec2f(1.0, 0.0), vec2f(0.5, 0.5), 1.0, false); }
  }
}
// Une case annonce l'image suivante, dès qu'elle est chargée.
fn beyond(q: vec2f, shape: f32, mid: vec2f, span: f32, tall: f32) -> vec3f {
  let b = crop(q, shape, mid, span * 0.7, tall); if (u.ground.z <= 0.0) { return b; }
  let a = u.ground.x; let cut = vec2f(min(shape / a, 1.0), min(a / shape, 1.0)) * span; let at = clamp(mid, cut * 0.5, 1.0 - cut * 0.5) + q * cut;
  return mix(b, textureSampleLevel(after, smp, at, lod(vec2f(textureDimensions(after)), cut.y / tall)).rgb, u.ground.z);
}
// Noir et blanc de manga : encre, gris de trame, papier.
fn manga(c: vec3f, p: vec2f) -> vec3f {
  let g = luma(c); let q = rot(0.785) * p / 0.0068; let dot_ = length(fract(q) - 0.5); let tone = smoothstep(0.10, 0.75, g); let r = sqrt(1.0 - tone) * 0.70; let s = px() / 0.0068;
  let ink = smoothstep(r + s, r - s, dot_) * step(0.03, r); let v_ = mix(mix(1.0, 0.10, ink), smoothstep(0.03, 0.80, g), 0.50); return vec3f(0.95, 0.935, 0.90) * v_ + 0.02;
}
fn effect(v: View) -> vec3f {
  let own = i32(u.eye.w + 0.5); let t = since(); let f = v.force; let full = own >= 7; let two = own >= 4; let p = centre(v.uv);
  let paper = vec3f(0.80, 0.785, 0.745) * (0.96 + 0.04 * noise(p * 210.0)) * (0.94 + 0.06 * u.beat);
  // La première page se referme d'un coup sec quand la seconde s'ouvre.
  let turn_ = select(1.0, slip(0.0, 0.20, t), own == 4); let old = two && v.uv.x + (v.uv.y - 0.5) * 0.10 > turn_ * 1.12 - 0.06; let first = select(select(0, 4, two), 0, old); let last = select(select(min(own, 3), min(own, 6), two), 3, old);
  let border = vec2f(0.026, 0.026 * ratio()); let q = (v.uv - border) / (1.0 - 2.0 * border); var c = paper;
  let whole = select(0.0, slip(0.0, 0.42, t) , own == 7) + select(0.0, 1.0, own > 7);
  for (var i = first; i <= last; i++) {
    let k = case_(i); var r = k.r; let grow = select(0.0, whole, i == 6);
    // La dernière case s'agrandit jusqu'à remplir l'écran.
    r = mix(r, vec4f(-border / (1.0 - 2.0 * border), 1.0 + border / (1.0 - 2.0 * border)), grow); let half_ = (r.zw - r.xy) * 0.5; let mid = (r.xy + r.zw) * 0.5; let o = q - mid;
    let size = half_ * (1.0 - 2.0 * border) * vec2f(ratio(), 1.0); var w = o * (1.0 - 2.0 * border) * vec2f(ratio(), 1.0);
    // Gouttières un peu penchées, comme dans les scènes d'action.
    let lean = select(0.05, -0.05, i % 2 == 1) * (1.0 - grow) * f32(i != 0 && i != 3 && i != 6); w.x += w.y * lean; let d = max(abs(w.x) - size.x, abs(w.y) - size.y);
    let age = select(9.0, t, i == own && !old); let open = slip(0.0, 0.26, age); let edge = dot(w / size, k.way) * 0.5 + 0.5 - open * 1.02; if (d > px() * 3.0 || edge > 0.004) { continue; }
    let rate = f32(i) * 1.7; let pan = vec2f(sin(u.time * 0.35 + rate), cos(u.time * 0.28 + rate)) * 0.030; let near = k.span * (1.0 - 0.05 * u.beat * f) * (1.0 + 0.10 * exp(-age * 5.0)); let at = w / size * 0.5; let shape = size.x / size.y; var pic: vec3f;
    if (k.other) { pic = beyond(at, shape, k.mid + pan, near, size.y * 2.0); }
    else { pic = crop(at, shape, mix(k.mid, vec2f(0.5), grow) + pan * (1.0 - grow), mix(near, 0.96, grow), size.y * 2.0); }
    if (grow >= 1.0) { pic = shot(v, v.uv); }
    let color = select(0.0, 1.0, i > 3); let toned = manga(pic, p); pic = mix(toned, pic, color * select(0.88, mix(0.88, 1.0, grow), i == 6));
    // Traits de vitesse dans la case qui vient de s'ouvrir.
    let lines = step(0.80, hash(vec2f(floor((w.y + w.x * 0.12) * 130.0), f32(i)))) * exp(-age * 5.0); pic = mix(pic, vec3f(0.04), lines * 0.85);
    let rim = smoothstep(-0.0052, -0.0038, d) * (1.0 - grow); pic = mix(pic, vec3f(0.03, 0.028, 0.035), rim); c = mix(c, pic, clamp(0.5 - d * u.size.y, 0.0, 1.0) * clamp(-edge * 240.0, 0.0, 1.0));
  }
  if (own == 4 && !old) { c = mix(c, vec3f(0.03), smoothstep(0.012, 0.0, abs(v.uv.x + (v.uv.y - 0.5) * 0.10 - turn_ * 1.12 + 0.06)) * 0.7); }
  if (full) {
    // Pleine page : un trait d'encre léger, et des rayons à chaque frappe forte.
    let line = smoothstep(0.08, 0.17, edges(v.at, 0.3)) * 0.55 * whole; c = mix(c, vec3f(0.05, 0.04, 0.07), line); let e = p - (heart() - 0.5) * vec2f(min(u.photo.x, ratio()), 1.0); let l = length(e);
    let a = atan2(e.y, e.x) / TAU + 0.5; let g = hash2(vec2f(floor(a * 120.0), floor(u.time * 12.0))); let ray = step(abs(fract(a * 120.0) - 0.5), 0.42 * g.y * slip(0.50 + 0.3 * g.x, 1.0, l)); c = mix(c, vec3f(0.03), ray * exp(-t * 3.0) * whole * (1.0 - v.m) * 0.8 * min(f, 1.0));
  }
  return c;
}
