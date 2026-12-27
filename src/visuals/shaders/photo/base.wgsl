@group(1) @binding(0) var now: texture_2d<f32>;
@group(1) @binding(1) var before: texture_2d<f32>;
@group(1) @binding(2) var outline: texture_2d<f32>;
@group(1) @binding(3) var smp: sampler;

// Repère d'une photo : elle remplit l'écran ; une photo en hauteur se pose sur son propre flou.
struct Place { q: vec2f, k: f32 };
fn place(uv: vec2f, aspect: f32, zoom: f32, shift: vec2f) -> Place {
  let p = (uv - 0.5) / zoom + shift; let r = ratio();
  if (aspect > r || aspect < r * 0.62) { return Place(vec2f(p.x * r / aspect, p.y) + 0.5, 1.0 / zoom); }
  return Place(vec2f(p.x, p.y * aspect / r) + 0.5, aspect / r / zoom);
}
fn lod(size: vec2f, k: f32) -> f32 { return max(log2(size.y * k / u.size.y), 0.0); }
fn frame(at: Place) -> f32 { let d = abs(at.q - 0.5) - 0.5; return max(d.x * u.photo.x, d.y); }
fn blurry(uv: vec2f, level: f32) -> vec3f {
  let a = u.photo.x; let r = ratio(); let s = select(vec2f(1.0, a / r), vec2f(r / a, 1.0), a > r) * 0.9;
  var c = vec3f(0.0);
  for (var i = 0; i < 8; i++) {
    let t = f32(i) * 0.785; let o = vec2f(cos(t), sin(t)) * exp2(level) * 0.9 / vec2f(textureDimensions(now));
    c += textureSampleLevel(now, smp, (uv - 0.5) * s + 0.5 + o, level).rgb;
  }
  return c / 8.0;
}
fn at_now(at: Place, uv: vec2f) -> vec3f {
  let c = textureSampleLevel(now, smp, at.q, lod(vec2f(textureDimensions(now)), at.k)).rgb;
  let d = frame(at) / at.k * u.size.y;
  if (d < -1.0 || u.photo.x > ratio() * 0.62) { return c; }
  return mix(c, blurry(uv, 5.0) * 0.45 * (1.0 - 0.5 * exp(-max(d, 0.0) * 0.03)), smoothstep(-1.0, 0.0, d));
}
fn contour(at: Place) -> vec4f {
  let q = clamp(at.q, vec2f(0.0), vec2f(1.0)); var f = textureSampleLevel(outline, smp, q, 0.0);
  f.x += length((at.q - q) * vec2f(u.photo.x, 1.0)); f.x = f.x / at.k; return f;
}
fn inside(f: vec4f) -> f32 { return u.subject.z * smoothstep(0.0025, -0.0025, f.x); }
fn turn(f: vec4f) -> f32 { return fract(atan2(f.z, f.y) / TAU + 1.0); }
fn edges(at: Place, wide: f32) -> f32 {
  let l = lod(vec2f(textureDimensions(now)), at.k) + wide; let e = exp2(l) / vec2f(textureDimensions(now)); let w = vec3f(0.3, 0.59, 0.11);
  let a = dot(textureSampleLevel(now, smp, at.q + vec2f(e.x, 0.0), l).rgb - textureSampleLevel(now, smp, at.q - vec2f(e.x, 0.0), l).rgb, w);
  let b = dot(textureSampleLevel(now, smp, at.q + vec2f(0.0, e.y), l).rgb - textureSampleLevel(now, smp, at.q - vec2f(0.0, e.y), l).rgb, w);
  return length(vec2f(a, b)) * step(frame(at), -0.004);
}
fn sparkle(uv: vec2f) -> vec3f {
  let kind = i32(u.drift.z + 0.5); if (kind == 0) { return vec3f(0.0); }
  let p = uv * vec2f(ratio(), 1.0); var c = vec3f(0.0); let push = 1.0 + 0.6 * u.bass;
  for (var l = 0; l < 5; l++) {
    let k = f32(l); let z = 0.5 + 0.28 * k; var n = 5.0 + 3.0 * k; var move_ = vec2f(0.0); var s = 0.0;
    if (kind == 1) { move_ = vec2f(0.012 * sin(u.time * 0.2 + k), 0.012) * u.time * z; s = 0.0016; }
    if (kind == 2) { move_ = vec2f(0.02 * sin(u.time * 0.3 + k * 2.0), -0.10 * z) * u.time; s = 0.0030; n = 6.0 + 4.0 * k; }
    if (kind == 4) { move_ = vec2f(0.03 * sin(u.time * 0.5 + k), 0.12 * z) * u.time; s = 0.0020; }
    if (kind == 5) { move_ = vec2f(0.01, 0.006) * u.time * z; s = 0.0022; }
    if (kind == 3) {
      let q = (p + vec2f(uv.y * 0.10, 0.0)) * vec2f(38.0 + 14.0 * k, 1.3 + 0.2 * k) + vec2f(k * 7.0, -u.time * (1.9 + 0.5 * k));
      let h = hash(floor(q)); let f = fract(q) - 0.5;
      c += vec3f(0.75, 0.85, 1.0) * step(0.72, h) * smoothstep(0.10, 0.0, abs(f.x)) * smoothstep(0.32, 0.0, abs(f.y)) * 0.16; continue;
    }
    let q = (p + move_) * n + k * 17.3; let id = floor(q); let h = hash(id); let g = hash(id + 4.0);
    let o = (vec2f(h, g) - 0.5) * 0.6; let d = length(fract(q) - 0.5 - o) / n; let r = s * (0.5 + g) * z * push;
    var v = smoothstep(r * 1.3, r * 0.3, d) + 0.35 * exp(-d / r * 0.55); v *= step(0.35, h);
    if (kind == 4) { c += mix(vec3f(1.0, 0.45, 0.12), u.accent.rgb, 0.25) * v * (0.5 + 1.2 * band(g)) * (0.3 + uv.y); }
    else if (kind == 5) { c += u.accent.rgb * v * pow(0.5 + 0.5 * sin(u.time * (1.0 + 2.0 * g) + h * 40.0), 3.0) * (0.6 + 1.6 * band(g)); }
    else { c += vec3f(1.0) * v * select(0.34, 0.75, kind == 2); }
  }
  return c;
}
// Traînée lumineuse d'une barre : pleine au pied, douce au bout.
fn bars(d: f32, s: f32, n: f32, tall: f32, thick: f32) -> vec2f {
  let id = floor(s * n); let v = loopband((id + 0.5) / n + 0.25); let h = 0.006 + tall * v * v;
  let side = abs(fract(s * n) - 0.5); return vec2f(smoothstep(0.36, 0.26, side) * smoothstep(h, h - 0.004, d) * step(thick, d), v);
}
fn glitch(uv: vec2f, force: f32) -> vec2f {
  let t = floor(u.time * 14.0); let y = floor(uv.y * (8.0 + 30.0 * hash(vec2f(t, 1.0)))); let h = hash(vec2f(y, t));
  return uv + vec2f((h - 0.5) * step(1.0 - 0.5 * force, hash(vec2f(y, t + 5.0))) * 0.22 * force, 0.0);
}
// Ce qu'un effet reçoit : la photo en place, le contour du sujet et sa couleur.
struct View { uv0: vec2f, uv: vec2f, at: Place, f: vec4f, m: f32, col: vec3f, zoom: f32, shift: vec2f, force: f32 };
fn view(uv0: vec2f, uv: vec2f) -> View {
  let age = u.look.z; let force = u.look.y;
  let zoom = 1.07 + 0.05 * min(age * 0.06, 1.0) + (0.020 * u.bass + 0.014 * u.beat) * force;
  let shift = u.drift.xy * 0.028 * (min(age * 0.05, 1.5) - 0.5);
  let at = place(uv, u.photo.x, zoom, shift); let f = contour(at);
  let col = mix(u.accent.rgb, u.second.rgb, 1.0 - abs(turn(f) * 2.0 - 1.0));
  return View(uv0, uv, at, f, inside(f), col, zoom, shift, force);
}
fn scene(uv: vec2f) -> vec3f { return effect(view(uv, uv)); }
fn earlier(uv: vec2f, zoom: f32) -> vec3f {
  let at = place(uv, u.photo.y, zoom, vec2f(0.0));
  return textureSampleLevel(before, smp, at.q, lod(vec2f(textureDimensions(before)), at.k)).rgb * step(max(abs(at.q.x - 0.5), abs(at.q.y - 0.5)), 0.5);
}
// L'effet n'est calculé qu'à un endroit du code : le shader reste petit et vite construit.
@fragment fn fs(in: Out) -> @location(0) vec4f {
  let t = u.look.w; let e = t * t * (3.0 - 2.0 * t); let k = sin(t * 3.14159); let uv = in.uv;
  let kind = select(-1, i32(u.drift.w + 0.5), t < 1.0); var q = uv;
  if (kind == 1) { q = (uv - 0.5) * (1.0 + 0.5 * (1.0 - e)) + 0.5; }
  if (kind == 2) { q = glitch(uv, k); }
  var c = scene(q);
  if (kind >= 0) {
    let old = earlier(select(uv, q, kind == 2), select(1.12, 1.12 + e * 0.9, kind == 1));
    switch kind {
      case 1: { c = mix(old, c, smoothstep(0.35, 0.75, e)); }
      case 2: { c = select(old, c, hash(vec2f(floor(q.y * 18.0), floor(u.time * 16.0))) < e) + u.accent.rgb * k * 0.12; }
      case 3: { let n = fbm(uv * vec2f(ratio(), 1.0) * 5.0 + u.photo.w) * 1.15; let d = e * 1.2 - 0.1 - n; c = mix(old, c, smoothstep(-0.01, 0.01, d)) + u.accent.rgb * exp(-abs(d) * 45.0) * 1.2; }
      case 4: { let d = e * 1.2 - 0.1 - uv.x * 0.8 - uv.y * 0.2; c = mix(old, c, smoothstep(-0.02, 0.02, d)) + mix(u.accent.rgb, vec3f(1.0), 0.4) * exp(-abs(d) * 30.0) * 0.8; }
      default: { c = mix(old, c, e); }
    }
  }
  c += sparkle(uv); return dither(c * vignette(uv, 0.35), uv);
}
