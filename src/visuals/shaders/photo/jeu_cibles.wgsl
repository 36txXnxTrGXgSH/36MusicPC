// « Cibles » joué sur l'image : chaque cercle y ouvre une loupe, éclate en mesure et la fait onduler.
// Les autres images du dossier défilent sur les côtés, devant le pays du moment.
const SHOW = 1.05;
fn dye(n: f32) -> vec3f { return mix(tint(fract(n * 0.37)), hue(fract(n * 0.17 + 0.55)), 0.35); }
fn effect(v: View) -> vec3f {
  let f = v.force; let p = centre(v.uv); let r = ratio(); let tall = 0.455 + 0.006 * u.up.x * f; let wide = min(clamp(aspect(), 1.0, 1.9) * tall, r * 0.5 - 0.17); let half_ = vec2f(wide, tall); let d = box(p, half_, 0.014);
  var c = vec3f(0.0);
  // Colonnes de côté.
  if (d > -2.0 * px()) {
    c = vista(vec2f(p.x, 0.17 - p.y), r * 0.5, u.time * 0.020, 0.95) * (0.62 + 0.10 * u.level1.x); c = rained(c, p);
    let room = r * 0.5 - wide; let side = select(-1.0, 1.0, p.x > 0.0); let size = min(room * 0.80, 0.30); let x = (abs(p.x) - wide - room * 0.5) / size; let run = p.y / size / 1.10 + side * u.time * 0.10 + u.go.x * 0.02 * side; let id = floor(run); let y = (fract(run) - 0.5) * 1.10; let h = fract(id * 0.3125 + side * 0.22 + 0.5); let b = band(h * 0.9);
    let q = vec2f(x, y) / (0.90 + 0.10 * b); let e = max(abs(q.x), abs(q.y)) - 0.5; let s = px() / size;
    c = mix(c, tile(floor(h * 16.0), q + 0.5, size) * (0.40 + 0.75 * b * f + 0.25 * u.beat), smoothstep(s, -s, e)) + tint(h) * exp(-abs(e) * 60.0) * (0.15 + 0.6 * b); c *= 1.0 - 0.6 * exp(-max(d, 0.0) * 22.0);
  }
  if (d < 1.5 * px()) {
    // Repère du jeu : 4/3 sur 1, posé sur l'image.
    let grid = vec2f(min(wide / 0.667, tall / 0.5) * 0.90); let lens = 0.060 * grid.y * 2.0 * 0.5; var push = vec2f(0.0); var spot = 0.0;
    // Ondes laissées par les cercles éclatés.
    for (var i = 0; i < 16; i++) {
      let n = gem(i); if (n.x > SHOW) { break; } let xy = vec2f(floor(n.y) % 256.0, floor(n.y / 256.0) % 256.0) / 255.0; let m = (xy - 0.5) * vec2f(1.333, 1.0) * grid; let e = p - m; let l = length(e); let t = -n.x;
      if (t > 0.0) { let w = exp(-pow((l - t * 0.62) * 24.0, 2.0)) * exp(-t * 4.5); push += e / max(l, 1e-3) * w * 0.020 * f; spot = max(spot, w * 0.8); }
      else { let on = slip(-SHOW, -SHOW * 0.55, t); let in_ = smoothstep(lens + 0.004, lens - 0.004, l) * on; push += e * 0.32 * in_; spot = max(spot, in_); }
    }
    let q = (p - push) / half_ * 0.5; let pic = crop(q, wide / tall, vec2f(0.5), 1.0, tall * 2.0); let calm = 0.66 + 0.14 * u.level1.x + 0.16 * u.beat * f; var g = pic * mix(calm, 1.06, clamp(spot, 0.0, 1.0));
    // Cercles, du plus lointain au plus proche, et pointillé vers le suivant.
    for (var i = 15; i >= 0; i--) {
      let n = gem(i); if (n.x > SHOW) { continue; } let what = floor(n.y); let xy = vec2f(what % 256.0, floor(what / 256.0) % 256.0) / 255.0; let m = (xy - 0.5) * vec2f(1.333, 1.0) * grid; let l = length(p - m); let t = n.x; let order = floor(what / 65536.0); let col = dye(order + 3.0 * floor(u.walk.y / 2.0)); let on = slip(SHOW, SHOW * 0.55, t);
      if (i < 15) {
        let o = gem(i + 1); if (o.x < SHOW * 0.9 && t > -0.05 && order > 0.0) {
          let w2 = floor(o.y); let xy2 = vec2f(w2 % 256.0, floor(w2 / 256.0) % 256.0) / 255.0; let m2 = (xy2 - 0.5) * vec2f(1.333, 1.0) * grid; let ab = m2 - m; let len = length(ab); if (len > lens * 2.4) { let k = clamp(dot(p - m, ab) / (len * len), 0.0, 1.0); let e = p - m - ab * k; let along = k * len; let dots = length(vec2f((fract(along / 0.026) - 0.5) * 0.026, length(e))); g = mix(g, vec3f(1.0), smoothstep(0.0036 + px(), 0.0036, dots) * step(lens * 1.1, along) * step(along, len - lens * 1.1) * 0.65 * slip(SHOW * 0.9, SHOW * 0.6, o.x)); }
        }
      }
      if (t > 0.0) {
        let ring = abs(l - lens); g = mix(g, col * 0.30, smoothstep(lens, lens * 0.2, l) * 0.18 * on); g = mix(g, vec3f(1.0), smoothstep(0.0062 + px(), 0.0062 - px(), ring) * on); g = mix(g, col, smoothstep(0.0040 + px(), 0.0040 - px(), abs(l - lens * 0.88)) * on);
        let near = lens * (1.0 + 2.6 * t / SHOW); g = mix(g, mix(col, vec3f(1.0), 0.35), smoothstep(0.0032 + px(), 0.0032 - px(), abs(l - near)) * on * 0.95); g += col * exp(-abs(l - lens) * 55.0) * 0.22 * on;
      } else if (t > -0.5) {
        let k = -t; let e = p - m; let a = atan2(e.y, e.x); g += mix(col, vec3f(1.0), 0.35) * (exp(-abs(l - lens * (1.0 + k * 3.4)) * 90.0) * exp(-k * 6.0) + exp(-l * 16.0) * exp(-k * 9.0) * 0.55) * f;
        let id = floor((a / TAU + 0.5) * 14.0); let h = hash2(vec2f(id, what % 977.0)); let bit = m + vec2f(cos((id + 0.2 + 0.6 * h.x) / 14.0 * TAU - 3.14159), sin((id + 0.2 + 0.6 * h.x) / 14.0 * TAU - 3.14159)) * lens * (0.9 + k * (3.0 + 6.0 * h.y)); g += col * smoothstep(0.0075 * (1.0 - k * 2.0), 0.0, length(p - bit)) * 1.2 * f;
      }
    }
    // Le curseur glisse d'une cible à l'autre.
    let hand = (u.side.xy - vec2f(0.667, 0.5)) * grid; let l = length(p - hand); g = mix(g, vec3f(1.0), smoothstep(0.0105 + px(), 0.0105 - px(), l)); g += mix(tint(0.8), vec3f(1.0), 0.3) * exp(-l * 42.0) * 0.75;
    c = mix(c, g, covered(d));
  }
  return c + mix(tint(v.uv.x), vec3f(1.0), 0.25) * exp(-abs(d) * u.size.y * 0.30) * (0.35 + 0.8 * u.beat);
}
