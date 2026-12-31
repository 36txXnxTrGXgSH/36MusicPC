@group(1) @binding(0) var old: texture_2d<f32>;
@group(1) @binding(1) var now: texture_2d<f32>;
@group(1) @binding(2) var smp: sampler;
@group(2) @binding(0) var g0: texture_2d<f32>;
@group(2) @binding(1) var g1: texture_2d<f32>;
@group(2) @binding(2) var g2: texture_2d<f32>;
@group(2) @binding(3) var g3: texture_2d<f32>;

fn wide(t: texture_2d<f32>, uv: vec2f) -> vec3f {
  let e = 0.5 / vec2f(textureDimensions(t));
  return (textureSampleLevel(t, smp, uv + e, 0.0).rgb + textureSampleLevel(t, smp, uv - e, 0.0).rgb
        + textureSampleLevel(t, smp, uv + vec2f(e.x, -e.y), 0.0).rgb + textureSampleLevel(t, smp, uv + vec2f(-e.x, e.y), 0.0).rgb) * 0.25;
}
// Fondu entre l'ancienne scène et la nouvelle, puis halo, lumière et couleurs du moment (u.look).
@fragment fn fs(in: Out) -> @location(0) vec4f {
  let uv = (in.uv - 0.5) / u.look.z + 0.5;
  let t = u.layer.y; var c = textureSampleLevel(now, smp, uv, 0.0).rgb;
  if (t < 1.0) { c = mix(textureSampleLevel(old, smp, uv, 0.0).rgb, c, t * t * (3.0 - 2.0 * t)); }
  if (u.shape.x > 0.0) {
    let g = wide(g0, uv) * 0.30 + wide(g1, uv) * 0.30 + wide(g2, uv) * 0.25 + wide(g3, uv) * 0.20;
    c = 1.0 - (1.0 - min(c, vec3f(1.0))) * (1.0 - min(g * u.shape.x * 1.3, vec3f(1.0)));
  }
  if (u.look.x != 1.0 || u.look.y != 1.0) {
    let l = dot(c, vec3f(0.3, 0.59, 0.11)); c = max(mix(vec3f(l), c, u.look.y), vec3f(0.0)) * u.look.x;
  }
  return dither(c, in.uv);
}
