// « Buée » : derrière la vapeur, une salle de bains aux couleurs du morceau. Ses tubes de néon suivent
// le spectre ; la main ou le doigt rend la vue plus nette.

// La pièce reflétée, plus ou moins floue : une seule formule donne le net et le trouble.
fn room(p: vec2f, blur: f32) -> vec3f {
  let far_ = 0.5 - p.y; let wall = p * vec2f(1.0, 1.0); var c = mix(u.back.rgb * 0.55 + vec3f(0.010, 0.012, 0.018), u.second.rgb * 0.16, clamp(0.35 + 0.8 * p.y, 0.0, 1.0));
  // Carrelage, à peine visible une fois la vue nette.
  let g = abs(fract(wall * vec2f(5.0, 10.0) + vec2f(0.5 * floor(wall.y * 10.0 + 100.0) % 1.0, 0.0)) - 0.5); let joint = smoothstep(0.47, 0.5, max(g.x * 1.02, g.y)); c *= 1.0 - 0.35 * joint * (1.0 - blur);
  let soft_ = mix(0.0022, 0.060, blur); let half_ = ratio() * 0.5;
  // Quinze tubes : hauts comme leur bande.
  let n = 15.0; let gap = half_ * 1.72 / n; let near = round(p.x / gap);
  for (var i = -2; i <= 2; i++) {
    let k = near + f32(i); if (abs(k) > 7.0) { continue; } let b = band(abs(k) / 7.6); let tall = 0.045 + 0.30 * b * u.look.y; let e = vec2f(p.x - k * gap, max(abs(p.y + 0.02) - tall, 0.0)); let d = length(e) - 0.0075; let col = mix(tint(0.5 + k / 15.0), hue(fract(0.5 + k * 0.045 + u.time * 0.01)), 0.25);
    let core = smoothstep(soft_, -soft_, d) * mix(1.15, 0.42, blur); c += col * core * (0.55 + 0.75 * b) + col * exp(-max(d, 0.0) / (0.030 + 0.05 * blur)) * 0.26 * (0.35 + b) + vec3f(0.9) * smoothstep(0.0, -0.0055, d) * (1.0 - blur) * (0.35 + 0.65 * b);
  }
  // Lampes rondes au fond, une par région du son.
  for (var i = 0; i < 9; i++) {
    let k = f32(i); let h = hash2(vec2f(k, 3.0)); let g_ = hash2(vec2f(k, 9.0)); let at = vec2f((h.x - 0.5) * ratio() * 1.05 + 0.05 * sin(u.time * 0.13 + k), -0.34 + 0.72 * h.y + 0.03 * cos(u.time * 0.17 + k * 2.0));
    let b = band(k / 10.0); let r = (0.012 + 0.030 * g_.x) * (0.9 + 0.25 * b); let l = length(p - at) - r - blur * 0.030; c += tint(g_.y) * smoothstep(soft_ * 0.7, -soft_ * 0.7, l) * mix(0.95, 0.24, blur) * (0.35 + 0.9 * b) + tint(g_.y) * exp(-max(l, 0.0) * mix(26.0, 13.0, blur)) * 0.10 * b;
  }
  // Rampe lumineuse au-dessus du miroir ; elle bat la mesure.
  let bar = length(vec2f(max(abs(p.x) - half_ * 0.62, 0.0), p.y + 0.455)) - 0.006; c += vec3f(1.0, 0.90, 0.76) * (smoothstep(soft_, -soft_, bar) * mix(1.0, 0.30, blur) + exp(-max(bar, 0.0) * mix(16.0, 7.0, blur)) * 0.16) * (0.55 + 0.65 * u.beat);
  return c;
}
fn seg(p: vec2f, a: vec2f, b: vec2f) -> f32 { let e = b - a; return length(p - a - e * clamp(dot(p - a, e) / dot(e, e), 0.0, 1.0)); }
// Un dessin du doigt : distance au trait, et moment où le doigt y passe (0 à 1).
fn doodle(q: vec2f, what: i32) -> vec2f {
  let a = fract(atan2(q.x, -q.y) / TAU + 1.0);
  switch what {
    case 0: { let x = abs(q.x); let y = 0.62 - q.y; var d: f32; if (x + y > 1.0) { d = sqrt(dot(vec2f(x - 0.25, y - 0.75), vec2f(x - 0.25, y - 0.75))) - 0.3535; } else { let k = 0.5 * max(x + y, 0.0); d = sqrt(min(dot(vec2f(x, y - 1.0), vec2f(x, y - 1.0)), dot(vec2f(x - k, y - k), vec2f(x - k, y - k)))) * sign(x - y); } return vec2f(abs(d), a); }
    case 1: { let head = abs(length((q - vec2f(-0.30, 0.42)) * vec2f(1.0, 1.25)) - 0.12); let head2 = abs(length((q - vec2f(0.34, 0.30)) * vec2f(1.0, 1.25)) - 0.12); let stem = min(seg(q, vec2f(-0.19, 0.40), vec2f(-0.19, -0.42)), seg(q, vec2f(0.45, 0.28), vec2f(0.45, -0.54))); let beam = min(seg(q, vec2f(-0.19, -0.42), vec2f(0.45, -0.54)), seg(q, vec2f(-0.19, -0.29), vec2f(0.45, -0.41)));
      return vec2f(min(min(head, head2), min(stem, beam)), clamp(q.x * 0.75 + 0.45 - q.y * 0.15, 0.0, 1.0)); }
    case 2: { let ring = abs(length(q) - 0.52); let eye = min(abs(length((q - vec2f(-0.18, -0.14)) * vec2f(1.3, 0.8)) - 0.035), abs(length((q - vec2f(0.18, -0.14)) * vec2f(1.3, 0.8)) - 0.035)); let e = q - vec2f(0.0, 0.02); let smile = select(9.0, abs(length(e) - 0.30), e.y > 0.08); if (ring < min(eye, smile)) { return vec2f(ring, a * 0.6); } return vec2f(min(eye, smile), 0.66 + 0.3 * clamp(q.x + 0.5, 0.0, 1.0)); }
    case 3: { let k = TAU / 5.0; let f = abs(fract(a * 5.0) - 0.5) * k; let l = length(q); let v = l * vec2f(cos(f), sin(f)); let d = seg(v, 0.56 * vec2f(cos(k * 0.5), sin(k * 0.5)), vec2f(0.235, 0.0)); return vec2f(d, a); }
    case 4: { let l = length(q); let turn = l / 0.17 - fract(a); let k = round(turn); return vec2f(select(9.0, abs(turn - k) * 0.17, l < 0.60 && k >= 0.0), clamp(l / 0.60, 0.0, 1.0)); }
    default: { let x = clamp(q.x, -0.95, 0.95); let y = 0.42 * wave(0.5 + x * 0.30); return vec2f(length(vec2f(q.x - x, (q.y - y) * 0.72)), x * 0.5 + 0.5); }
  }
}
@fragment fn fs(in: Out) -> @location(0) vec4f {
  let v = variant(); let r = ratio(); let p = in.uv * vec2f(r, 1.0); let t = since(); let turn = u.eye.x; var w = Wet(vec2f(0.0), 0.0, 0.0, 0.0); var clear = 0.0; var rim = 0.0;
  let fog = veil(p);
  if (v == 0) {
    // Rien n'efface le miroir : la condensation perle, sans découvrir la pièce.
    beads(p, 15.0, 0.42, 1.0, &w); if (w.cover <= 0.0) { beads(p, 34.0, 0.50, 2.0, &w); } if (w.cover <= 0.0) { beads(p, 72.0, 0.45, 3.0, &w); } runs(p, 8.0, 4.0, 0.45, &w); w.trail *= 0.30;
  } else {
    beads(p, 24.0, 0.30, 1.0, &w); if (w.cover <= 0.0) { beads(p, 60.0, 0.42, 2.0, &w); } runs(p, 7.0, 4.0, 0.62, &w);
    if (v == 1) {
      let m = wiped(p, t, turn, vec2f(r * 0.5, 0.50)); clear = m.clear; rim = m.rim;
      if (i32(turn) % 3 == 2) { let x = (p.x - r * 0.5) * 0.78; if (abs(x) < 0.32) { drip(p, 0.50 + sqrt(0.1156 - x * x), t - 2.0, turn, &w); } }
    } else {
      // Trois dessins par événement, l'un après l'autre.
      for (var i = 0; i < 3; i++) {
        let k = f32(i); let h = hash2(vec2f(turn * 3.0 + k, 7.0)); let size = 0.34 + 0.10 * h.y; let at = vec2f(r * (0.20 + 0.30 * k) + 0.10 * (h.x - 0.5), 0.46 + 0.18 * (h.y - 0.5)); let q = rot((h.x - 0.5) * 0.4) * (p - at) / size; let what = (i32(turn) + i * 2 + i32(hash(vec2f(turn, 1.0)) * 3.0)) % 6;
        if (max(abs(q.x), abs(q.y)) > 1.15) { continue; } let o = doodle(q, what); let ago = t - k * 1.15 - o.y * 1.0; let d = o.x * size - 0.0135; if (ago < 0.0) { continue; }
        let ragged = d + 0.004 * (noise(p * 60.0) - 0.5); let gone = smoothstep(HOLD + 1.4, BACK + 1.0, ago + 1.2 * (noise(p * 6.0) - 0.5)); clear = max(clear, smoothstep(0.003, -0.004, ragged) * (1.0 - gone)); rim = max(rim, exp(-abs(ragged) * 170.0) * (1.0 - gone));
        if (h.y > 0.25) { drip(p, at.y + size * select(0.50, 0.62, what == 0), ago - 0.6, turn + k, &w); if (abs(p.x - at.x) > size * 0.45) { w.trail *= 0.0; } }
      }
    }
  }
  clear = max(clear, w.trail * 0.85); let grain = dew(p); let blur = fog * (1.0 - clear) * (1.0 - w.cover); let q = p - vec2f(r * 0.5, 0.5) + w.off * w.cover + (hash2(p * 700.0) - 0.5) * 0.010 * blur;
  var c = room(q, clamp(blur, 0.0, 1.0)); let thick = blur * mix(0.50, 0.62, select(1.0, 0.0, v == 0));
  // La vapeur prend la couleur de ce qu'elle diffuse.
  let glow_ = tint(in.uv.x) * (0.10 + 0.16 * band(abs(in.uv.x * 2.0 - 1.0) * 0.8)) * smoothstep(-0.2, 1.1, in.uv.y); let steam = mix(vec3f(0.27, 0.30, 0.34), u.second.rgb * 0.42, 0.22) * (0.65 + 0.35 * u.energy) + glow_ * 1.3 + c * 0.75; c = mix(c, steam, thick); c *= 1.0 + (grain - 0.12) * 0.20 * blur;
  c += vec3f(0.85, 0.92, 1.0) * rim * 0.13 * (0.6 + 0.8 * u.beat); c += w.shine * vec3f(0.9, 0.95, 1.0) * 0.42 * (0.55 + 0.9 * u.level1.z); return dither(film(c * 1.35) * vignette(in.uv, 0.40), in.uv);
}
