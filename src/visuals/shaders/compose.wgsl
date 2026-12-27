@group(1) @binding(0) var below: texture_2d<f32>;
@group(1) @binding(1) var above: texture_2d<f32>;
@group(1) @binding(2) var smp: sampler;

fn luma(c: vec3f) -> f32 { return dot(c, vec3f(0.3, 0.59, 0.11)); }

// Décalage, agrandissement et symétrie de la couche.
fn fold(uv: vec2f) -> vec2f {
  var p = uv - 0.5; let kind = i32(u.shape.x + 0.5);
  p.x -= u.layer.z * 0.5; p /= max(u.layer.w, 0.05);
  if (kind == 1 || kind == 3) { p.x = abs(p.x) * 2.0 - 0.5; }
  if (kind == 2 || kind == 3) { p.y = 0.5 - abs(p.y) * 2.0; }
  if (kind == 4) {
    let q = p * vec2f(ratio(), 1.0); let k = TAU / 8.0;
    let a = abs(fract(atan2(q.y, q.x) / k + 0.5) - 0.5) * k;
    p = length(q) * vec2f(cos(a), sin(a)) / vec2f(ratio(), 1.0);
  }
  return p + 0.5;
}
fn top(uv: vec2f) -> vec3f {
  let c = textureSampleLevel(above, smp, fold(uv), 0.0).rgb;
  return select(c, 1.0 - c, u.shape.y > 0.5);
}

@fragment fn blend(in: Out) -> @location(0) vec4f {
  let kind = i32(u.layer.x + 0.5); let o = u.layer.y;
  if (kind == 6) {
    // La pente de la lumière pousse l'image du dessous.
    let e = 6.0 / u.size;
    let d = vec2f(luma(top(in.uv + vec2f(e.x, 0.0))) - luma(top(in.uv - vec2f(e.x, 0.0))),
                  luma(top(in.uv + vec2f(0.0, e.y))) - luma(top(in.uv - vec2f(0.0, e.y))));
    let push = d * o * 0.22; let s = push * 0.18;
    return vec4f(textureSampleLevel(below, smp, in.uv + push + s, 0.0).r,
                 textureSampleLevel(below, smp, in.uv + push, 0.0).g,
                 textureSampleLevel(below, smp, in.uv + push - s, 0.0).b, 1.0);
  }
  let b = textureSampleLevel(below, smp, in.uv, 0.0).rgb; let c = top(in.uv); var r = c;
  switch kind {
    case 1: { r = b + c * o; }
    case 2: { r = 1.0 - (1.0 - b) * (1.0 - c * o); }
    case 3: { r = b * mix(vec3f(1.0), c, o); }
    case 4: { r = mix(b, c, smoothstep(0.03, 0.35, max(c.r, max(c.g, c.b))) * o); }
    case 5: { r = b * mix(1.0, smoothstep(0.04, 0.55, luma(c)), o); }
    default: { r = mix(b, c, o); }
  }
  return dither(min(r, vec3f(1.0)), in.uv);
}

// Première réduction du halo : seules les zones claires passent.
@fragment fn bright(in: Out) -> @location(0) vec4f {
  let e = 1.0 / vec2f(textureDimensions(below)); var c = vec3f(0.0);
  for (var i = 0; i < 4; i++) {
    let o = vec2f(f32(i & 1) * 2.0 - 1.0, f32(i >> 1u) * 2.0 - 1.0) * e;
    c += mix(textureSampleLevel(below, smp, in.uv + o, 0.0).rgb, textureSampleLevel(above, smp, in.uv + o, 0.0).rgb, u.layer.y);
  }
  c *= 0.25; let l = max(c.r, max(c.g, c.b));
  return vec4f(c * smoothstep(0.45, 0.95, l), 1.0);
}
@fragment fn soften(in: Out) -> @location(0) vec4f {
  let e = 1.3 / vec2f(textureDimensions(below)); var c = textureSampleLevel(below, smp, in.uv, 0.0).rgb * 2.0;
  for (var i = 0; i < 8; i++) { let a = f32(i) * TAU / 8.0; c += textureSampleLevel(below, smp, in.uv + vec2f(cos(a), sin(a)) * e * 1.6, 0.0).rgb; }
  return vec4f(c / 10.0, 1.0);
}
