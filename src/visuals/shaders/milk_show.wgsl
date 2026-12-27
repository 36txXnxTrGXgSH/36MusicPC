@group(1) @binding(0) var past: texture_2d<f32>;
@group(1) @binding(1) var smp: sampler;

@fragment fn fs(in: Out) -> @location(0) vec4f {
  var at = in.uv;
  if (variant() == 2) {
    // Six pans de miroir.
    let p = (in.uv - 0.5) * vec2f(ratio(), 1.0);
    let k = TAU / 6.0; let a = abs(fract(atan2(p.y, p.x) / k + 0.5 + u.time * 0.012) - 0.5) * k;
    at = length(p) * vec2f(cos(a), sin(a)) / vec2f(ratio(), 1.0) + 0.5;
  }
  let c = textureSampleLevel(past, smp, at, 0.0).rgb;
  let e = 2.0 / u.size;
  let glow = textureSampleLevel(past, smp, at + e, 0.0).rgb + textureSampleLevel(past, smp, at - e, 0.0).rgb;
  let v = 1.0 - 0.5 * pow(distance(in.uv, vec2f(0.5)) * 1.35, 2.0);
  return dither((1.0 - exp(-(c + glow * 0.25) * 1.3 * u.look.y)) * v + u.back.rgb * 0.10, in.uv);
}
