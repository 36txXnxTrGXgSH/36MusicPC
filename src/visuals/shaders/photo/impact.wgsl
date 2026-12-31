// « Impact dessiné » : élan, éclair sur le sujet, image d'impact à deux tons, arrêt, puis éclat, traits de
// vitesse et bouffée de fumée, comme un coup de dessin animé.
fn effect(v: View) -> vec3f {
  let t = since(); let f = min(v.force, 1.3); let n = u.eye.x; let hard = 0.6 + 0.4 * max(u.ahead.y, u.ahead.z); let first = u.eye.w < 0.5; let stop = 3.0 + 6.0 * hard; let run = hitstop(t, stop) ; let h = hash2(vec2f(n, 5.0));
  let own = u.subject.z > 0.5; let mid = select(vec2f(0.34 + 0.32 * h.x, 0.36 + 0.24 * h.y), (heart() - 0.5) * vec2f(min(u.photo.x / ratio(), 1.0), min(ratio() / u.photo.x, 1.0)) + 0.5, own) + (h - 0.5) * vec2f(0.10, 0.16);
  // L'élan : cinq images où tout se resserre.
  let load_ = slip(5.0 / CEL, 0.0, until()); let on_ = select(1.0, 0.0, first); let push = (0.13 * exp(-run * 5.0) * hard * on_ - 0.045 * load_ + 0.03 * min(run, 3.0)) * f; let shake = jolt(t, 5.0) * 0.040 * hard * f * on_; let uv = mid + (v.uv - mid) / (1.0 + push) + shake / vec2f(ratio(), 1.0);
  let at = place(uv, u.photo.x, v.zoom, v.shift); let e = contour(at); let m = inside(e); let p = (v.uv - mid) * vec2f(ratio(), 1.0); let l = length(p); let frame_ = floor(t * CEL);
  var c = shot(v, uv); c *= 1.0 - 0.45 * load_;
  let paint = mix(tint(0.85), hue(fract(n * 0.381)), 0.35); let pale = mix(paint, vec3f(1.0), 0.62) * 0.90;
  if (load_ > 0.0) { c = mix(c, vec3f(0.02, 0.02, 0.04), needles(p, 90.0, 0.95 - 0.35 * load_, floor(u.time * CEL)) * load_ * (1.0 - 0.9 * m)); }
  if (t < 0.9 && !first) {
    // Traits de vitesse dans l'axe du coup, au pinceau sec.
    let way = rot(-(h.x - 0.5) * 1.6) * p; let far_ = smoothstep(0.10, 0.45, l) * (1.0 - 0.95 * m); let dash = streaks(vec2f(abs(way.x) * 0.8 - 0.05 - run * 0.9, way.y + 0.5), 34.0, n + floor(run * 12.0), 0.35); c = mix(c, pale, dash * far_ * smoothstep(0.75, 0.15, run) * step(0.09, t) * f * 0.85);
    // L'éclat, cinq images, puis la bouffée au même endroit.
    let k = (t - 2.0 / CEL) / (5.0 / CEL); c = mix(c, vec3f(0.03, 0.02, 0.05), splat(p, 0.60 * hard * f, k, n + 3.0)); c = mix(c, mix(pale, vec3f(1.0), 0.5), splat(p, 0.50 * hard * f, k * 1.05, n + 3.0));
  }
  if (!first) { let light = normalize(vec2f(-0.5, 0.8)); let k = tones(mix(vec3f(0.62), mean3(), 0.45), paint); let q = vec2f(p.x, -p.y); let s = puff(vec4f(0.0), q, vec2f(0.0, -0.02), 0.20 * (0.7 + 0.5 * hard) * f, run - 0.06, n, light, k); let s2 = puff(s, q, vec2f(0.22 * (h.y - 0.5), -0.05), 0.12 * f, run - 0.20, n + 5.0, light, k); c = mix(c, s2.rgb, s2.a * 0.94 * (1.0 - 0.75 * m)); }
  if (t < 3.0 / CEL && !first && f > 0.25) {
    let lum = luma(shot(v, uv)); let cut = clamp(mean_() * 1.25 + 0.03, 0.06, 0.80); let lines = smoothstep(0.05, 0.10, edges(at, 0.8)); let dark = vec3f(0.025, 0.015, 0.045);
    if (frame_ < 0.5) {
      // L'éclair : le sujet devient un aplat clair, une seule image.
      let flat_ = select(two_tone(lum, cut), m, own); c = mix(c * 0.16, pale, flat_);
    } else if (frame_ < 1.5) {
      // Image d'impact : fond noir, contours clairs, aiguilles de couleur.
      let ray = needles(p, 120.0, 0.20, n + 1.0); let rim = select(0.0, ink(abs(e.x) - 0.0035, px()), own); c = mix(dark, paint, ray * (1.0 - m)); c = mix(c, pale, max(max(rim, lines * 0.9), two_tone(lum, cut * 1.7) * m));
    } else {
      // Puis l'inverse : papier teinté, le sujet et les aiguilles à l'encre.
      let ray = needles(p, 84.0, 0.30, n + 2.0); let body = select(1.0 - two_tone(lum, cut), m * (1.0 - two_tone(lum, cut * 1.35)), own); c = mix(pale, dark, clamp(max(ray * (1.0 - m), body), 0.0, 1.0)); c = mix(c, paint, two_tone(lum, cut * 0.9) * m * 0.55);
    }
  }
  return c;
}
fn mean3() -> vec3f { return textureSampleLevel(now, smp, vec2f(0.5), 16.0).rgb; }
