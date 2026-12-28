// Choc d'un combat d'animé : arrêt à l'encre, lignes de vitesse derrière le sujet, onde et fissures.
fn effect(v: View) -> vec3f {
  let t = since(); let f = v.force; let hard = 0.65 + 0.35 * max(u.ahead.y, u.ahead.z); let n = u.eye.x; let warm = slip(0.55, 0.0, until());
  // Le coup part du sujet, ou d'un point tiré au sort s'il n'y en a pas.
  let h = hash2(vec2f(n, 5.0)); let mid = select(vec2f(0.36 + 0.28 * h.x, 0.36 + 0.24 * h.y), (heart() - 0.5) * vec2f(min(u.photo.x / ratio(), 1.0), min(ratio() / u.photo.x, 1.0)) + 0.5, u.subject.z > 0.5);
  let quake = exp(-t * 6.5) * hard * f; let shake = vec2f(sin(t * 97.0 + n), cos(t * 81.0 + n * 2.0)) * 0.020 * quake;
  let away = (v.uv - mid) * vec2f(ratio(), 1.0); let l = length(away); let dir = away / max(l, 1e-3);
  // Onde de choc : elle pousse l'image devant elle.
  let r = 0.05 + t * 1.75; let wave_ = exp(-pow((l - r) * 13.0, 2.0)) * exp(-t * 2.4) * hard * f; let push = dir * wave_ * 0.055 / vec2f(ratio(), 1.0);
  let zoom = 1.0 + (0.20 * exp(-t * 8.0) * hard + 0.045 * min(t, 3.0) + 0.05 * warm) * f; let uv = mid + (v.uv - mid) / zoom + shake - push;
  // Flou qui file vers le centre, le temps du coup.
  let blur = 0.16 * exp(-t * 9.0) * hard * f; var c = shot(v, uv);
  if (blur > 0.004) { for (var i = 1; i < 7; i++) { c += shot(v, mix(uv, mid, blur * f32(i) / 7.0)); } c /= 7.0; }
  if (u.side.w > 0.5 && wave_ > 0.02) { let s = dir * wave_ * 0.012; c.r = shot(v, uv + s).r; c.b = shot(v, uv - s).b; }
  let at = place(uv, u.photo.x, v.zoom, v.shift); let body = inside(contour(at)); let behind = 1.0 - 0.92 * body;
  // Lignes de vitesse : des aiguilles qui visent le centre, redessinées douze fois par seconde.
  let a = atan2(away.y, away.x) / TAU + 0.5; let beatstep = floor(u.time * 12.0); let rush = clamp(exp(-t * 2.6) * hard * 1.25 + 0.28 * warm + 0.16 * u.energy, 0.0, 1.0) * min(f, 1.2);
  var ink = 0.0; var light = 0.0;
  for (var i = 0; i < 2; i++) {
    let m = select(150.0, 64.0, i == 1); let id = floor(a * m); let g = hash2(vec2f(id + f32(i) * 300.0, beatstep)); let start = mix(0.30, 0.95, g.x) - 0.26 * rush;
    let wide = (0.10 + 0.38 * g.y) * slip(start, start + 0.55, l); let e = abs(fract(a * m) - 0.5) - wide; let soft = px() * m / (TAU * max(l, 0.05)) + 0.02;
    let on = smoothstep(soft, -soft, e) * step(0.45, g.y + 0.25 * rush); if (i == 0) { ink = on; } else { light = on; }
  }
  c = mix(c, vec3f(0.02, 0.02, 0.035), ink * rush * behind * 0.92); c = mix(c, mix(tint(0.8), vec3f(1.0), 0.55), light * rush * behind * 0.80);
  // Aura du sujet, qui monte avant le coup.
  let rim = exp(-abs(contour(at).x) * 34.0) * u.subject.z; let lick = 0.55 + 0.45 * noise(vec2f(turn(contour(at)) * 38.0, u.time * 5.0)); c += tint(0.75) * rim * lick * (0.25 + 1.2 * warm + 0.9 * exp(-t * 3.0) + 0.4 * u.beat) * f * (1.0 - 0.6 * body);
  // Fissures : elles naissent du point d'impact et se referment.
  let crack = exp(-t * 1.5) * hard; let reach = 0.75 * slip(0.0, 0.10, t);
  if (crack > 0.05 && l < reach) {
    let k = 9.0; let bend = zigzag(l * 9.0 + n, 3.0) * 1.0 + zigzag(l * 37.0, n) * 0.45; let s = a * k + bend * (0.4 + l); let id = floor(s); let g = hash(vec2f(id, n));
    let d = abs(fract(s) - 0.5) * TAU * l / k; let w = 0.0050 * (1.0 - l / reach) * step(l, reach * (0.45 + 0.55 * g)); let line = smoothstep(w + px() * 1.5, w * 0.4, d) * step(0.0002, w);
    c = mix(c, vec3f(0.01), line * crack * behind) + mix(tint(0.7), vec3f(1.0), 0.6) * exp(-max(d - w, 0.0) * 260.0) * step(0.0002, w) * crack * 0.40 * behind;
  }
  c += mix(tint(0.6), vec3f(1.0), 0.6) * wave_ * 0.38;
  // Arrêt à l'encre : deux tons, une fois par coup. Le noir domine toujours, le clair reste loin du blanc.
  let stop = step(t, 0.10) * step(0.5, u.eye.w) * min(f, 1.0);
  if (stop > 0.0) {
    let cut = min(mean_() * 1.35 + 0.03, 0.88); let lit = smoothstep(cut * 0.88, cut * 1.12, luma(shot(v, uv)));
    let lines = smoothstep(0.035, 0.09, edges(at, 0.6)); let paper = mix(tint(0.85), vec3f(0.86), 0.40) * 0.88; c = mix(c, mix(vec3f(0.03, 0.02, 0.05), paper, clamp(max(lit, lines) + light * behind - ink * behind, 0.0, 1.0)), stop);
  }
  return c * (1.0 - 0.10 * warm);
}
