// « Musée » : la galerie est fermée pour la nuit. Un spot va d'un tableau à l'autre sur les passages du
// morceau ; la photo du moment occupe le grand cadre.
fn painting(p: vec2f, half_: vec2f, pic: vec3f, d: f32) -> vec3f {
  let w = 0.030; if (d < 0.0) { return pic; } let e = d / w; let gold = mix(vec3f(0.52, 0.34, 0.12), vec3f(0.98, 0.80, 0.44), 0.5 + 0.5 * sin(e * 9.0 + 0.8)); let q = abs(p) - half_; let carve = 0.86 + 0.22 * noise(vec2f(select(p.x, p.y, q.x > q.y) * 60.0, e * 4.0)); return gold * carve * select(0.78, 1.0, (p.y > p.x * half_.y / half_.x) == (p.y > -p.x * half_.y / half_.x));
}
fn effect(v: View) -> vec3f {
  let f = v.force; let gap = 1.62; let turn_ = u.eye.w; let big = u.look.z < 0.3 && turn_ < 0.5; let mid_ = floor((turn_ + 1.0) * 0.5) * select(-1.0, 1.0, i32(turn_) % 2 == 1); let was = floor(turn_ * 0.5) * select(1.0, -1.0, i32(turn_) % 2 == 1); let s = select(slip(0.0, 1.5, since()), 1.0, turn_ < 0.5);
  // Le regard suit le spot avec un temps de retard.
  let here = clamp(mid_, -2.0, 2.0); let before_ = clamp(was, -2.0, 2.0); let spot_x = mix(before_, here, s) * gap; let look_ = mix(before_, here, slip(0.12, 1.9, since())) * gap * select(1.0, 0.0, big); let far_ = 1.16 + 0.10 * sin(s * 3.14159) * select(1.0, 0.0, turn_ < 0.5); let p0 = vec2f(v.uv0.x - 0.5, 0.5 - v.uv0.y) * vec2f(ratio(), 1.0) * far_; let p = p0 + vec2f(look_, 0.02);
  let floor_ = -0.455; let c = floor((p.x + gap * 0.5) / gap); let x = p.x - c * gap; let dark = 1.0 - turn_off();
  // Le mur : boiserie basse, papier peint damassé.
  let g = p * vec2f(8.0, 8.0); let k = fract(g + vec2f(0.5 * (floor(g.y) % 2.0), 0.0)) - 0.5; let motif = smoothstep(0.02, -0.02, abs(length(k * vec2f(1.3, 0.9)) - 0.27) - 0.05) + smoothstep(0.02, -0.02, length(k) - 0.10); let paper = mix(vec3f(0.17, 0.055, 0.070), tint(0.2) * 0.30, 0.30); var wall = paper * (0.80 + 0.30 * motif) * (0.92 + 0.12 * noise(p * 70.0)); let panel = box(vec2f(abs(fract(p.x * 1.85) - 0.5) / 1.85, p.y + 0.385), vec2f(0.20, 0.045), 0.004); if (p.y < -0.32) { wall = vec3f(0.115, 0.062, 0.036) * (0.8 + 0.5 * noise(p * vec2f(6.0, 90.0))) * (1.0 - 0.45 * smoothstep(0.006, 0.0, abs(panel))) + vec3f(0.05, 0.03, 0.02) * smoothstep(0.004, 0.0, abs(p.y + 0.323)); }
  let light_at = vec2f(spot_x, 0.045); let radius = 0.42 + 0.06 * u.level1.x * f; let l = length((p - light_at) * vec2f(0.80, 1.0)) - radius; let on_ = spot(l, 0.14); let strength = (1.05 + 0.25 * u.beat * f) * dark; let warm = vec3f(1.0, 0.90, 0.72); var ground = 0.0; var o = wall;
  if (p.y < floor_) {
    // Le parquet ciré renvoie la salle.
    let z = 0.16 / (floor_ + 0.012 - p.y); let q = vec2f(p0.x * z * 0.9 + look_ * 1.2, z); let e = fract(q * vec2f(3.0, 1.4)); o = vec3f(0.20, 0.115, 0.060) * (0.7 + 0.5 * hash(floor(q * vec2f(3.0, 1.4)))) * (0.85 + 0.3 * noise(q * vec2f(60.0, 5.0))) * (1.0 - 0.5 * step(0.96, max(e.x, e.y))); ground = 1.0;
  }
  let mir = select(p, vec2f(p.x, 2.0 * floor_ - p.y), ground > 0.5); let main_ = abs(c) < 0.5; let a = select(select(1.25, 0.80, hash(vec2f(c, 7.0)) > 0.5), aspect(), main_); let tall = select(0.225, min(0.300, 0.66 / a), main_); let half_ = vec2f(a, 1.0) * tall; let at = vec2f(x, mir.y - 0.045); let d = box(at, half_, 0.0); 
  let cast_ = box(at - vec2f(clamp((x + c * gap - spot_x) * 0.05, -0.03, 0.03), -0.028), half_ + 0.030, 0.01);
  if (ground < 0.5) { o *= 1.0 - 0.62 * smoothstep(0.030, -0.010, cast_); }
  if (d < 0.031) {
    let uv = at / half_ * vec2f(0.5, -0.5); var pic = vec3f(0.0); if (main_) { pic = crop(uv, a, vec2f(0.5), 1.0, tall * 2.0); } else { pic = tile(c + 8.0 + floor(u.photo.w), (uv) * min(vec2f(a, 1.0 / a), vec2f(1.0)) + 0.5, tall * 2.0 / min(a, 1.0)); } let show = painting(at, half_, pic, d); o = select(show, mix(o, show, 0.20 * exp(-(floor_ - p.y) * 7.0)), ground > 0.5);
  }
  // La plaque, la lampe au-dessus du cadre, et le cône qu'elle fait dans l'air.
  if (ground < 0.5) { let plate = box(at - vec2f(0.0, -half_.y - 0.062), vec2f(0.036, 0.010), 0.002); o = mix(o, vec3f(0.78, 0.62, 0.32) * (0.8 + 0.3 * at.x * 20.0), covered(plate / far_)); }
  let gleam = select(1.0, 0.75, ground > 0.5); var res = lit(o, (warm * (on_.x * 1.0 + on_.y) * strength * gleam + vec3f(0.050, 0.060, 0.095))); let from_ = vec2f(spot_x + 0.10, 0.72); res += warm * beam(p, from_, light_at, 0.012, radius * 0.9) * 0.055 * strength * (0.7 + 0.6 * noise(p * 4.0 - u.time * 0.08)) + warm * motes(p, 15.0) * beam(p, from_, light_at, 0.02, radius * 0.8) * 0.30 * (0.4 + u.level1.z) * strength;
  return res;
}
