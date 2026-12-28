// Miroirs tournants : un cran par temps fort, l'autre image toutes les huit pulsations.
fn effect(v: View) -> vec3f {
  let force = v.force; let p = (v.uv - 0.5) * vec2f(ratio(), 1.0); let eight = notch(8.0); let stage = floor(eight); let turned = eight - stage;
  // Le nombre de miroirs change avec l'image ; le passage se fait du centre vers les bords.
  let r0 = length(p); let new_ = r0 < turned * 1.3; let k0 = stage + select(0.0, 1.0, new_); let n = 6.0 + 2.0 * (f32(i32(k0) % 3));
  let k = TAU / n; let spin = u.time * 0.06 + notch(1.0) * 0.13 * min(force, 1.5); let a = abs(fract((atan2(p.y, p.x) + spin) / k) - 0.5) * k; let r = r0 * (0.86 - (0.10 * u.bass + 0.05 * u.beat) * force);
  let q = rot(u.time * 0.05 + k0) * (r * vec2f(cos(a), sin(a))) + vec2f(0.12 * sin(u.time * 0.11), 0.10 * cos(u.time * 0.13)); let w = abs(fract((q + 0.5) * 0.5) * 2.0 - 1.0);
  var c: vec3f; if (i32(k0) % 2 == 0) { c = textureSampleLevel(now, smp, w, lod(vec2f(textureDimensions(now)), 1.0)).rgb; }
  else { c = mix(textureSampleLevel(now, smp, w, 1.0).rgb, textureSampleLevel(after, smp, w, lod(vec2f(textureDimensions(after)), 1.0)).rgb, u.ground.z); }
  let light = max(c.r, max(c.g, c.b)); let glow = 1.0 - 0.75 * light; let seam = exp(-min(a, k * 0.5 - a) * r0 * u.size.y * 0.22);
  c = c * mix(1.0, 0.72, light) * (0.80 + 0.6 * glow * band(clamp(r * 1.3, 0.0, 1.0))) + tint(r) * exp(-abs(r - (1.0 - u.beat) * 0.7) * 14.0) * u.beat * 0.4 * glow * force;
  return c + tint(a / k * 2.0) * seam * (0.04 + 0.30 * u.level1.z) * glow + tint(0.8) * exp(-abs(r0 - turned * 1.3) * 26.0) * sin(turned * 3.14159) * 0.7;
}
