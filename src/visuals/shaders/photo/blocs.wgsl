fn relief(uv: vec2f, zoom: f32, shift: vec2f) -> vec3f {
  // Mur de blocs éclairé, chaque bloc avançant avec sa bande.
  let n = vec2f(floor(26.0 * ratio()), 26.0); let p = (uv - 0.5) * vec2f(ratio(), 1.0);
  let ro = vec3f(0.35 * sin(u.time * 0.21), 0.22 * cos(u.time * 0.17), -1.25);
  let rd = normalize(vec3f(p - ro.xy * 0.75, 1.12)); let cell = vec2f(ratio() / n.x, 1.0 / n.y);
  var t = 0.90 / rd.z; var c = vec3f(0.0); let stepz = 0.0105;
  // Un bloc n'est calculé qu'une fois, quand le rayon y entre.
  var last = vec2f(-999.0); var g = vec3f(0.0); var high = 0.0;
  for (var i = 0; i < 34; i++) {
    let q = ro + rd * t; let id = floor(q.xy / cell);
    if (any(id != last)) {
      last = id; let mid = (id + 0.5) * cell; let at = place(mid / vec2f(ratio(), 1.0) + 0.5, u.photo.x, zoom, shift);
      g = textureSampleLevel(now, smp, clamp(at.q, vec2f(0.0), vec2f(1.0)), 5.0).rgb; let ring = u.beat * exp(-abs(length(mid) - u.shape.w * 1.5) * 9.0) * u.look.y;
      let lum = dot(g, vec3f(0.3, 0.59, 0.11)); high = min(0.02 + 0.10 * lum + 0.17 * band(fract(hash(id + 3.0))) * (0.35 + lum) + 0.09 * ring, 0.34);
    }
    if (q.z > -high) {
      let f = abs(q.xy / cell - id - 0.5); let e = max(f.x, f.y); let front = select(0.0, 1.0, q.z < -high + stepz * 1.6);
      let fine = place(q.xy / vec2f(ratio(), 1.0) + 0.5, u.photo.x, zoom, shift); let tex = at_now(fine, q.xy / vec2f(ratio(), 1.0) + 0.5);
      c = mix(g * 0.30, tex * (0.75 + 2.0 * high) + u.accent.rgb * smoothstep(0.40, 0.49, e) * (0.10 + high), front); break;
    }
    t += stepz / rd.z;
  }
  return c;
}
fn effect(v: View) -> vec3f {
  let uv = v.uv; let zoom = v.zoom; let shift = v.shift;
  return relief(uv, zoom, shift);
}
