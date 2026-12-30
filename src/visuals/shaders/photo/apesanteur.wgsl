// « Apesanteur » : les photos flottent devant la grande vitre d'une station, avec la Terre derrière.
fn sun_() -> vec3f { let a = u.time * 0.040 + 0.7; return normalize(vec3f(0.42, sin(a), cos(a))); }
fn sunny() -> f32 { return smoothstep(-0.20, 0.35, sun_().y); }
// Avancement du changement : 9 quand il n'y en a pas.
fn change() -> f32 { return select(9.0, u.look.w * 1.8, u.look.w < 1.0 && u.drift.w > 5.5); }
fn half_of(a: f32) -> vec2f { let y = min(0.355, ratio() * 0.385 / a); return vec2f(y * a, y); }
struct Print { at: vec3f, half_: vec2f, tilt: vec3f }
// Rencontre d'un tirage : place dans la photo (de −1 à 1 au bord), distance au bord et face éclairée.
fn meet(rd: vec3f, k: Print) -> vec4f { let x = rz(ry(rx(vec3f(1.0, 0.0, 0.0), k.tilt.x), k.tilt.y), k.tilt.z); let y = rz(ry(rx(vec3f(0.0, 1.0, 0.0), k.tilt.x), k.tilt.y), k.tilt.z); let n = cross(x, y); let s = dot(rd, n); if (abs(s) < 0.05) { return vec4f(0.0, 0.0, 9.0, 0.0); } let t = dot(k.at, n) / s; if (t < 0.2) { return vec4f(0.0, 0.0, 9.0, 0.0); } let e = rd * t - k.at; let q = vec2f(dot(e, x), dot(e, y)); let z = t * rd.z; return vec4f(q / k.half_, box(q, k.half_, 0.004) / z * 1.5, n.z); }
// Papier brillant : le reflet de la vitre glisse dessus quand le tirage tourne.
fn gloss(q: vec2f, k: Print) -> f32 { let s = (q.x + q.y * 0.5) * 0.7 + k.tilt.y * 3.4 + k.tilt.x * 2.0 - 0.9; return exp(-s * s * 9.0) * 0.16 + exp(-pow(s * 4.0 + 1.6, 2.0)) * 0.07; }
fn paper_(q: vec2f, d: f32, k: Print, c: vec3f, light: vec3f) -> vec3f { let rim = 0.020 / k.half_; let e = max(abs(q.x) - 1.0 + rim.x, abs(q.y) - 1.0 + rim.y); let white = vec3f(0.95, 0.95, 0.93) * (0.62 + 0.38 * light); return mix(c, white, smoothstep(-0.002, 0.002, e)) + gloss(q, k) * light; }
fn drawn(which: bool, q: vec2f, half_: vec2f) -> vec3f { let z = q / (1.0 - 0.020 / half_) * vec2f(0.5, -0.5) + 0.5; if (which) { return textureSampleLevel(now, smp, z, lod(vec2f(textureDimensions(now)), 0.5 / half_.y)).rgb; } return textureSampleLevel(before, smp, z, lod(vec2f(textureDimensions(before)), 0.5 / half_.y)).rgb; }
fn hung(half_: vec2f) -> Print { let t = u.time; let kick_ = exp(-u.shape.w * 5.0) * u.look.y; return Print(vec3f(0.020 * sin(t * 0.23), 0.014 * sin(t * 0.31), 1.5 - 0.035 * kick_ - 0.03 * u.bass), half_, vec3f(0.050 * sin(t * 0.27) + 0.02 * kick_, 0.085 * sin(t * 0.19), 0.018 * sin(t * 0.17))); }
fn effect(v: View) -> vec3f {
  let p = vec2f(v.uv0.x - 0.5, 0.5 - v.uv0.y) * vec2f(ratio(), 1.0); let f = px(); let t = u.time; let rd = normalize(vec3f(p, 1.5)); let light = mix(vec3f(0.30, 0.34, 0.46) + tint(0.5) * 0.10, vec3f(1.0, 0.98, 0.94), sunny()); let far_ = change(); var c = vec3f(0.0); var top = false;
  // Le tirage en place et celui qui s'en va.
  let a = u.photo.x; var k = hung(half_of(a)); var old = hung(half_of(u.photo.y)); if (far_ < 1.8) { let e = slip(0.25, 1.75, far_); k.at += vec3f(1.0, -0.25, 0.5) * (1.0 - e) * (ratio() * 0.75 + 0.5); k.tilt += vec3f(0.5, 1.5, -0.35) * (1.0 - e) * (1.0 - e); let g = slip(0.0, 1.35, far_); old.at += vec3f(-0.9, 0.35, 0.9) * g * (ratio() * 0.75 + 0.6); old.tilt += vec3f(0.4, -1.3, 0.5) * g; } else if (u.look.z < 1.5 && u.eye.w < 0.5) { let e = 1.0 - slip(0.0, 1.5, u.look.z); k.at.z += e * 1.2; k.tilt += vec3f(0.3, 0.7, -0.2) * e; }
  let m = meet(rd, k); if (m.z < f) { c = paper_(m.xy, m.z, k, drawn(true, m.xy, k.half_), light); top = m.z < -f; }
  if (!top) {
    // Dehors, puis le montant de la vitre et la lumière de bord.
    let glass = box(p, vec2f(ratio() * 0.5 - 0.030, 0.462), 0.085); var b = vec3f(0.0); if (glass < f) { b = film(outside(normalize(vec3f(rot(-0.07 + 0.02 * sin(t * 0.06)) * p, 0.92)), vec3f(0.10, -0.930, 0.690), 1.0, sun_(), t * 0.0125 + u.go.x * 0.0010, 6) * 1.25) * (1.0 - 0.6 * smoothstep(-0.020, 0.0, glass)); } if (glass > -f) { let up = 0.6 + 0.4 * p.y; let v2 = loopband(atan2(p.y * 1.8, p.x) / TAU); var w = vec3f(0.34, 0.36, 0.40) * light * up * (0.92 + 0.1 * noise(p * 190.0)); w = mix(w, tint(v2) * (0.15 + 1.4 * v2), smoothstep(f, -f, abs(glass - 0.013) - 0.0018)); w += tint(v2) * exp(-abs(glass - 0.013) * 70.0) * 0.18 * v2; b = mix(b, w, covered(-glass)); }
    // Les autres images du dossier dérivent, chacune poussée par sa bande.
    for (var i = 0; i < 8; i++) { let n = f32(i); let h = hash2(vec2f(n, 7.0)); let way = select(-1.0, 1.0, i % 2 == 0); let x = (fract(t * (0.010 + 0.008 * h.x) + h.y + n * 0.125) * 2.0 - 1.0) * way * (ratio() * 0.62 + 0.25); let y = (fract(n * 0.382 + 0.2) - 0.5) * 0.92 + 0.03 * sin(t * 0.3 + n); let deep = 1.75 + 0.9 * h.y; let q = Print(vec3f(x * deep / 1.5, y * deep / 1.5, deep - 0.10 * band(n / 9.0) * u.look.y), vec2f(0.150, 0.105), vec3f(0.55 * sin(t * 0.17 + n * 2.0), 0.75 * sin(t * 0.13 + n * 1.3), 0.6 * sin(t * 0.07 + n) + 0.3 * sin(n * 9.0))); let e = meet(rd, q); if (e.z > 0.03) { continue; } if (e.z < f) { let pic = tile(n + 3.0, e.xy * vec2f(0.53, -0.53) + 0.5, 0.18); b = mix(b, paper_(e.xy, e.z, q, pic, light) * (0.50 + 0.50 * light) * (0.72 + 0.28 * abs(e.w)), covered(e.z)); } }
    if (far_ < 1.5) { let o = meet(rd, old); if (o.z < f) { b = mix(b, paper_(o.xy, o.z, old, drawn(false, o.xy, old.half_), light), covered(o.z)); } }
    b *= 1.0 - 0.45 * smoothstep(0.045, 0.0, m.z) * step(0.0, m.z); c = mix(b, c, covered(m.z));
  }
  // Gouttes d'eau : elles renvoient la photo à l'envers.
  for (var i = 0; i < 3; i++) { let n = f32(i); let at = vec2f((0.36 + 0.07 * n) * ratio() * select(-1.0, 1.0, i == 1) + 0.03 * sin(t * 0.21 + n * 2.0), 0.24 * sin(t * 0.11 + n * 2.1) - 0.08); let r = 0.020 + 0.007 * n; let e = (p - at) / (r * (1.0 + 0.07 * sin(atan2(p.y - at.y, p.x - at.x) * 2.0 + t * 2.4 + n) * (0.5 + 1.2 * u.bass))); let l = length(e); if (l < 1.0) { let q = clamp(0.5 - e * vec2f(0.42, -0.42), vec2f(0.0), vec2f(1.0)); let s = textureSampleLevel(now, smp, q, 4.0).rgb * 0.8 + light * 0.10; c = mix(c, mix(s, light * 0.75, smoothstep(0.70, 1.0, l) * 0.6) + smoothstep(0.22, 0.10, length(e - vec2f(-0.35, 0.42))) * light, covered((l - 1.0) * r)); } }
  return c;
}
