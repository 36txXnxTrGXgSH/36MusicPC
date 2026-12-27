// Socle des mondes 3D : mémoire, ciel, matière, halo et finition.
// Chaque monde fournit `sky` (ce qui se reflète), `behind` (ce qui se voit derrière), `advance`, `vs3` et `fs3`.
@group(1) @binding(0) var<storage, read_write> made: array<vec4f>;
@group(1) @binding(1) var<storage, read> cells: array<vec4f>;
@group(1) @binding(2) var smp: sampler;
@group(1) @binding(3) var image: texture_2d<f32>;
@group(1) @binding(4) var deep: texture_depth_multisampled_2d;
@group(1) @binding(5) var b0: texture_2d<f32>;
@group(1) @binding(6) var b1: texture_2d<f32>;
@group(1) @binding(7) var b2: texture_2d<f32>;
@group(1) @binding(8) var b3: texture_2d<f32>;

const NEAR: f32 = 0.1;
const FAR: f32 = 400.0;

struct Point {
  @builtin(position) clip: vec4f, @location(0) at: vec3f, @location(1) n: vec3f,
  @location(2) uv: vec2f, @location(3) @interpolate(flat) tone: vec4f, @location(4) mix_: vec4f,
};
fn point(at: vec3f, n: vec3f, uv: vec2f, tone: vec4f, m: vec4f) -> Point { return Point(u.view * vec4f(at, 1.0), at, n, uv, tone, m); }
// Sommet rejeté : le triangle disparaît.
fn nothing() -> Point { return Point(vec4f(0.0, 0.0, -9.0, 1.0), vec3f(0.0), vec3f(0.0, 1.0, 0.0), vec2f(0.0), vec4f(0.0), vec4f(0.0)); }

fn corner(i: u32) -> vec2f { var c = array<vec2f, 6>(vec2f(0.0, 0.0), vec2f(1.0, 0.0), vec2f(0.0, 1.0), vec2f(0.0, 1.0), vec2f(1.0, 0.0), vec2f(1.0, 1.0)); return c[i % 6u]; }
struct Side { p: vec3f, n: vec3f, uv: vec2f };
// Boîte d'un mètre de côté, posée sur le sol et centrée.
fn box(i: u32) -> Side {
  let c = corner(i) - 0.5; let f = (i / 6u) % 6u; let s = select(-1.0, 1.0, f % 2u == 0u); var p: vec3f; var n: vec3f;
  if (f < 2u) { n = vec3f(0.0, s, 0.0); p = vec3f(c.x, 0.5 * s, c.y); } else if (f < 4u) { n = vec3f(s, 0.0, 0.0); p = vec3f(0.5 * s, c.y, c.x); } else { n = vec3f(0.0, 0.0, s); p = vec3f(c.x, c.y, 0.5 * s); }
  return Side(p + vec3f(0.0, 0.5, 0.0), n, c);
}
// Les trois faces tournées vers l'œil : les trois autres ne se voient jamais.
fn faced(i: u32, eye: vec3f) -> Side {
  let axis = (i / 6u) % 3u; let e = select(select(eye.z, eye.x, axis == 1u), eye.y, axis == 0u);
  return box(i % 6u + 6u * (2u * axis + select(1u, 0u, e > 0.0)));
}

// Mémoire du spectre : 128 instants de 64 bandes, un tous les soixantièmes de seconde.
const PAST: i32 = 128;
fn keep(g: vec3u) {
  let now = i32(u.ground.x); let row = now - i32(g.y); if (row < i32(u.ground.z) && u.ground.w < 0.5) { return; }
  let at = ((row % PAST) + PAST) % PAST; made[u32(at) * 16u + g.x] = select(u.bands[g.x], vec4f(0.0), u.ground.w > 0.5 && g.y > 0u);
}
fn told(age: i32, b: i32) -> f32 {
  let row = i32(u.ground.x) - clamp(age, 0, PAST - 2); let at = ((row % PAST) + PAST) % PAST; let k = clamp(b, 0, 63); return cells[u32(at * 16 + k / 4)][u32(k % 4)];
}
// Niveau d'une bande il y a `age` soixantièmes de seconde.
fn past(age: f32, x: f32) -> f32 {
  let a = max(age + u.ground.y, 0.0); let i = i32(floor(a)); let b = clamp(x, 0.0, 1.0) * 63.0; let k = i32(floor(b));
  return mix(mix(told(i, k), told(i, k + 1), fract(b)), mix(told(i + 1, k), told(i + 1, k + 1), fract(b)), fract(a));
}

// Mélange des deux couleurs sans passer par le gris.
fn vivid(t: f32) -> vec3f { let k = clamp(t, 0.0, 1.0); let c = mix(u.second.rgb, u.accent.rgb, k); let l = dot(c, vec3f(0.3, 0.59, 0.11)); return max(mix(vec3f(l), c, 1.0 + 3.2 * k * (1.0 - k)), vec3f(0.0)); }
fn seeded(k: f32) -> vec2f { return vec2f(luck(k), luck(k + 9.0)) * 400.0; }
fn noise3(p: vec3f) -> f32 { let i = floor(p.z); let f = smoothstep(0.0, 1.0, p.z - i); return mix(noise(p.xy + i * vec2f(37.0, 17.0)), noise(p.xy + (i + 1.0) * vec2f(37.0, 17.0)), f); }

// Matière : lumière directe, reflet du ciel et lumière ambiante.
fn shine(n: vec3f, v: vec3f, l: vec3f, rough: f32, f0: vec3f) -> vec3f {
  let h = normalize(v + l); let a = rough * rough; let nh = max(dot(n, h), 0.0); let d = nh * nh * (a * a - 1.0) + 1.0;
  let nl = max(dot(n, l), 0.0); let nv = max(dot(n, v), 0.02); let k = (rough + 1.0) * (rough + 1.0) / 8.0; let g = 1.0 / ((nl * (1.0 - k) + k) * (nv * (1.0 - k) + k));
  return a * a / (3.14159 * d * d) * g * (f0 + (1.0 - f0) * pow(1.0 - max(dot(h, v), 0.0), 5.0)) * 0.25 * nl;
}
fn around() -> vec3f { return mix(u.back.rgb, u.second.rgb, 0.35) * 0.55; }
fn matter(at: vec3f, n: vec3f, albedo: vec3f, metal: f32, rough: f32, l: vec3f, light: vec3f) -> vec3f {
  let v = normalize(u.eye.xyz - at); let f0 = mix(vec3f(0.04), albedo, metal); let nl = max(dot(n, l), 0.0); let r = reflect(-v, n);
  let fresnel = f0 + (max(vec3f(1.0 - rough), f0) - f0) * pow(1.0 - max(dot(n, v), 0.0), 5.0);
  return albedo * (1.0 - metal) * (light * nl * 0.32 + around() * (0.65 + 0.35 * n.y)) + shine(n, v, l, rough, f0) * light + fresnel * mix(sky(r), around(), rough) * (1.0 - 0.5 * rough);
}
fn mist(c: vec3f, at: vec3f, k: f32) -> vec3f {
  let way = at - u.eye.xyz; let d = length(way); let flat_ = normalize(vec3f(way.x, max(way.y, 0.0) * 0.4 + 0.02 * d, way.z)); return mix(sky(flat_), c, exp(-pow(d * k, 1.5)));
}

@fragment fn heaven(in: Out) -> @location(0) vec4f {
  let q = vec2f(in.uv.x * 2.0 - 1.0, 1.0 - in.uv.y * 2.0); return vec4f(behind(normalize(u.ahead.xyz + u.side.xyz * q.x + u.up.xyz * q.y)), 1.0);
}

// Réduction de moitié ou du quart : la première ne garde que ce qui déborde de lumière.
@fragment fn down(in: Out) -> @location(0) vec4f {
  let e = 1.0 / vec2f(textureDimensions(image)); var c = vec3f(0.0);
  for (var i = 0; i < 4; i++) { let o = vec2f(f32(i % 2) * 2.0 - 1.0, f32(i / 2) * 2.0 - 1.0); let s = min(textureSampleLevel(image, smp, in.uv + o * e, 0.0).rgb, vec3f(24.0)); c += s / (1.0 + 0.12 * max(s.r, max(s.g, s.b))); }
  return vec4f(c * 0.25, 1.0);
}
fn soft_(t: texture_2d<f32>, uv: vec2f) -> vec3f {
  let e = 0.75 / vec2f(textureDimensions(t));
  return (textureSampleLevel(t, smp, uv + e, 0.0).rgb + textureSampleLevel(t, smp, uv - e, 0.0).rgb + textureSampleLevel(t, smp, uv + vec2f(e.x, -e.y), 0.0).rgb + textureSampleLevel(t, smp, uv + vec2f(-e.x, e.y), 0.0).rgb) * 0.25;
}
fn aces(x: vec3f) -> vec3f { return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3f(0.0), vec3f(1.0)); }

// Finition : traînée de caméra, netteté, frange de couleur, halo, tons et vignette en une passe.
@fragment fn post(in: Out) -> @location(0) vec4f {
  let size = vec2f(textureDimensions(image)); let effects = u.side.w > 0.5; var c = vec3f(0.0);
  if (effects) {
    let d = textureLoad(deep, vec2i(in.uv * size), 0); let z = NEAR * FAR / (FAR - d * (FAR - NEAR)); let q = vec2f(in.uv.x * 2.0 - 1.0, 1.0 - in.uv.y * 2.0);
    let at = u.eye.xyz + (u.ahead.xyz + u.side.xyz * q.x + u.up.xyz * q.y) * z; let was = u.before * vec4f(at, 1.0); var way = vec2f(0.0);
    if (was.w > 0.05) { way = in.uv - vec2f(was.x / was.w * 0.5 + 0.5, 0.5 - was.y / was.w * 0.5); }
    // Un soixantième de seconde d'exposition, quelle que soit la cadence.
    way *= 0.011 / max(u.go.y, 0.002); let l = length(way); way *= min(l, 0.022) / max(l, 1e-5);
    let far_ = clamp(abs(1.0 / max(z, 0.2) - 1.0 / max(u.eye.w, 0.3)) * 1.1, 0.0, 1.0) * 0.0045; let fringe = (in.uv - 0.5) * (0.0012 + 0.011 * u.go.w);
    let n = 12; let turn = hash(in.uv * size) * TAU; var sum = vec3f(0.0);
    for (var i = 0; i < n; i++) {
      let t = (f32(i) + 0.5) / f32(n); let a = f32(i) * 2.39996 + turn; let o = vec2f(cos(a) / ratio(), sin(a)) * sqrt(t) * far_ + way * (t - 0.5); let k = t * 2.0 - 1.0;
      let w = max(vec3f(1.0 - abs(k - 0.7), 1.0 - abs(k), 1.0 - abs(k + 0.7)), vec3f(0.0)); let s = min(textureSampleLevel(image, smp, in.uv - fringe * k + o, 0.0).rgb, vec3f(24.0)); c += s * w; sum += w;
    }
    c /= sum; c = mix(c, soft_(b0, in.uv) * 0.32 + soft_(b1, in.uv) * 0.27 + soft_(b2, in.uv) * 0.23 + soft_(b3, in.uv) * 0.18, 0.13 + 0.05 * u.beat);
  } else { c = textureSampleLevel(image, smp, in.uv, 0.0).rgb; }
  c = aces(c * mix(0.8, 1.15, u.look.y * 0.5) * 1.05); return dither(c * vignette(in.uv, 0.42 - 0.12 * u.beat), in.uv);
}
