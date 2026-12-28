// Papiers déchirés et ruban adhésif : à chaque temps fort, un morceau est recollé ailleurs.
struct Piece { at: vec2f, half_: vec2f, turn: f32, who: f32, way: f32, lift: f32 };
fn piece(i: i32) -> Piece {
  let n = 7.0; let k = f32(i); let beat = u.subject.w; let turnn = floor((beat + n - k) / n); let fresh = (beat + n - k) - turnn * n < 0.5; let h = hash2(vec2f(k * 3.0 + u.photo.w, turnn)); let g = hash2(vec2f(k + 9.0, turnn * 3.0 + 1.0));
  let lift = select(0.0, exp(-u.shape.w * 9.0), fresh); let x = (fract((k * 3.0 + 0.5) / n) - 0.5) * 0.86 * ratio() + (h.x - 0.5) * 0.18;
  let s = 0.155 + 0.085 * g.x + 0.018 * band((k + 0.5) / n) * u.look.y; if (i == 6) { return Piece(vec2f((h.x - 0.5) * 0.30, (h.y - 0.5) * 0.12), vec2f(clamp(u.photo.x, 0.75, 1.6), 1.0) * (0.27 + 0.012 * u.beat), (g.x - 0.5) * 0.18, -1.0, 0.0, lift); }
  return Piece(vec2f(x, (h.y - 0.5) * 0.66), vec2f(s * mix(0.8, 1.35, g.y), s), (g.x - 0.5) * 0.7, floor(h.x * 16.0), floor(g.y * 3.0), lift);
}
fn print(p: Piece, q: vec2f, uv: vec2f) -> vec3f {
  let big = max(p.half_.x, p.half_.y); var c: vec3f;
  if (p.who < 0.0) { let a = p.half_.x / p.half_.y; let cut = min(vec2f(a / u.photo.x, u.photo.x / a), vec2f(1.0)); c = textureSampleLevel(now, smp, q / p.half_ * 0.5 * cut + 0.5, lod(vec2f(textureDimensions(now)), cut.y * 0.5 / p.half_.y)).rgb; }
  else { c = tile(p.who, q / big * 0.5 + 0.5, big * 2.0); }
  if (p.way < 0.5) { return c; }
  // Contraste mesuré sur la vignette entière : une image sombre reste lisible une fois photocopiée.
  let g = vec3f(0.3, 0.59, 0.11); let mean = dot(tile(p.who, vec2f(0.5), 0.002), g); let l = clamp(dot(c, g) / (mean + 0.04) * 0.46, 0.0, 1.0); let ink = mix(u.accent.rgb, u.second.rgb, step(1.5, p.way)) * 0.35;
  if (p.way < 1.5) { return mix(ink * 0.4, vec3f(0.88, 0.86, 0.80), smoothstep(0.28, 0.62, l + 0.10 * (hash(uv * u.size * 0.5) - 0.5))); }
  // Trame d'imprimerie : des points d'autant plus gros que l'image est sombre.
  let m = 95.0; let w = rot(0.5) * q * m; let dots = length(fract(w) - 0.5) - 0.62 * sqrt(clamp(1.0 - l, 0.0, 1.0)); return mix(ink, vec3f(0.88, 0.85, 0.78), smoothstep(-0.8, 0.8, dots * u.size.y / m));
}
fn effect(v: View) -> vec3f {
  let p = (v.uv - 0.5) * vec2f(ratio(), 1.0); let grain = noise(p * vec2f(90.0, 260.0)) * 0.5 + noise(p * 34.0) * 0.5;
  var c = mix(vec3f(0.40, 0.35, 0.29), u.back.rgb, 0.45) * (0.72 + 0.30 * grain) + far(v.uv) * 0.10; let start = select(2, 0, u.shape.z > 0.7);
  var shade = 1.0; var top = -1; var q = vec2f(0.0); var d = 9.0; var torn = 0.0;
  for (var i = start; i < 7; i++) {
    let w = piece(i); let o = rot(-w.turn - 0.10 * w.lift) * (p - w.at) / (1.0 + 0.22 * w.lift); let near = box(o, w.half_, 0.004);
    shade *= 1.0 - 0.50 * exp(-max(near - 0.004, 0.0) * mix(34.0, 12.0, w.lift)); if (near > 0.012) { continue; }
    // Le bord déchiré ne se calcule que près du bord.
    var rough = 0.0; if (near > -0.030) { rough = (noise(o * 46.0 + f32(i) * 7.0) - 0.5) * 0.016 + (noise(o * 170.0) - 0.5) * 0.004; }
    if (near + rough < 0.0) { top = i; q = o; d = near + rough; torn = rough; shade = 1.0; }
  }
  if (top >= 0) {
    let w = piece(top); let white = smoothstep(-0.0105, -0.0085, d + torn * 0.8); c = mix(print(w, q, v.uv) * (0.94 + 0.12 * grain), vec3f(0.90, 0.88, 0.83) * (0.84 + 0.2 * grain), white);
    let tape = box(rot(0.75) * (q + w.half_ * vec2f(0.86, 0.88)), vec2f(0.052, 0.014), 0.001); c = mix(c, c * 0.35 + tint(f32(top) / 6.0) * 0.55, covered(tape) * 0.85);
  }
  return c * shade * (0.94 + 0.10 * u.beat);
}
