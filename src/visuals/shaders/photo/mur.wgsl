// Vos images tapissent un mur qui défile ; celle du moment se tient devant.
fn effect(v: View) -> vec3f {
  let p = (v.uv - 0.5) * vec2f(ratio(), 1.0); let a = clamp(u.photo.x, 0.62, 2.1);
  let half_ = vec2f(a, 1.0) * 0.30 * min(1.0, ratio() / a * 0.92) * (1.0 + (0.035 * u.beat + 0.05 * u.level1.x) * v.force); let d = box(p, half_, 0.012);
  var c = vec3f(0.0);
  if (d > -1.5 * px()) {
    let yaw = 0.62 * sin(u.time * 0.11 + u.photo.w); let out_ = normalize(vec3f(sin(yaw), 0.22 * cos(u.time * 0.09), -cos(yaw)));
    let right = normalize(vec3f(-out_.z, 0.0, out_.x)); let down = cross(out_, right); let rd = normalize(vec3f(p.x, p.y, 1.0));
    let s = dot(vec3f(0.0, 0.0, 1.15), out_) / min(dot(rd, out_), -0.05); let o = rd * s - vec3f(0.0, 0.0, 1.15);
    let w = vec2f(dot(o, right), dot(o, down)) * 3.4 + vec2f(u.go.x * 0.05, u.time * 0.05); let row = floor(w.y);
    let q0 = vec2f(w.x + 0.5 * f32(i32(row) & 1), w.y); let id = floor(q0); let h = hash(id + 3.0); let b = band(h * 0.9);
    let grow = 0.86 + 0.13 * b; let q = (q0 - id - 0.5) / grow; let far_ = s * 3.4 * px() / max(-dot(rd, out_), 0.2);
    let k = tint(h); let near = max(abs(q.x), abs(q.y)) - 0.5; let pic = tile(floor(h * 16.0), q + 0.5, px() / far_ * 1.3);
    let shade = 0.22 + 0.95 * b * b * v.force + 0.25 * u.beat;
    c = mix(k * 0.10 * b, pic * min(shade, 1.15), smoothstep(far_, -far_, near)) * exp(-max(s - 1.0, 0.0) * 0.55);
    // Ombre portée de l'image de devant.
    c *= 1.0 - 0.75 * exp(-max(box(p - vec2f(0.0, 0.022), half_, 0.02), 0.0) * 13.0);
  }
  let cut = min(vec2f(half_.x / half_.y / u.photo.x, half_.y / half_.x * u.photo.x), vec2f(1.0));
  let front = textureSampleLevel(now, smp, p / half_ * 0.5 * cut + 0.5, lod(vec2f(textureDimensions(now)), cut.y * 0.5 / half_.y)).rgb;
  let rim = mix(tint(v.uv.x), vec3f(1.0), 0.4) * exp(-abs(d) * u.size.y * 0.32) * (0.45 + 0.8 * u.level1.z);
  return mix(c, front, covered(d)) + rim;
}
