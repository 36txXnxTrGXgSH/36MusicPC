// Double exposition : l'image suivante se développe dans le sujet, ou dans les ombres.
fn effect(v: View) -> vec3f {
  let g = vec3f(0.3, 0.59, 0.11); let a = shot(v, v.uv); let la = dot(a, g); let slow = 0.5 + 0.5 * sin(u.time * 0.21 + u.photo.w);
  let b0 = coming(v.uv + vec2f(0.030 * sin(u.time * 0.17), 0.022 * cos(u.time * 0.13)) + (v.uv - 0.5) * -0.06 * u.level1.x * v.force, 1.14); let lb = dot(b0, g);
  let k = tint(v.uv.y + 0.3 * slow - 0.15); let b = mix(b0, k * lb * 1.5, 0.22 + 0.25 * slow);
  // Avec un sujet net, sa silhouette sert de fenêtre ; sinon, ce sont les zones sombres.
  let body = smoothstep(0.012, -0.035, v.f.x) * u.subject.z; let dark = 1.0 - smoothstep(0.12, 0.62, la); let where_ = mix(dark, body * (0.45 + 0.55 * dark), u.subject.z);
  let force = clamp((0.62 + 0.30 * slow + 0.45 * u.level1.y * where_) * min(v.force, 1.3), 0.0, 1.0);
  let both = 1.0 - (1.0 - a * mix(1.0, 0.78, where_)) * (1.0 - b * force); let calm = a * mix(0.82, 0.92, slow);
  var c = mix(calm, both, clamp(where_ + 0.10, 0.0, 1.0));
  // Fuite de lumière portée par les graves, grain porté par les aigus.
  let leak = exp(-abs(v.uv.x - 0.5 - 0.62 * sin(u.time * 0.19)) * 3.4) * (0.6 + 0.4 * v.uv.y); c += mix(k, vec3f(1.0, 0.55, 0.25), 0.4) * leak * (0.06 + 0.30 * u.bass) * v.force;
  c += (hash(v.uv0 * u.size * 0.5 + floor(u.time * 24.0) * 7.0) - 0.5) * (0.03 + 0.06 * u.level1.z); return c + k * exp(-abs(v.f.x) * 60.0) * u.subject.z * u.beat * 0.30;
}
