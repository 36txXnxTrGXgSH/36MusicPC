fn effect(v: View) -> vec3f {
  let uv = v.uv; let force = v.force;
  let p = (uv - 0.5) * vec2f(ratio(), 1.0); let k = TAU / 8.0; let a = abs(fract((atan2(p.y, p.x) + u.time * 0.08) / k) - 0.5) * k; let r = length(p) * (0.85 - 0.10 * u.bass);
  let q = rot(u.time * 0.05) * (r * vec2f(cos(a), sin(a))) + vec2f(0.12 * sin(u.time * 0.11), 0.10 * cos(u.time * 0.13)); let w = abs(fract((q + 0.5) * 0.5) * 2.0 - 1.0);
  let c = textureSampleLevel(now, smp, w, lod(vec2f(textureDimensions(now)), 1.0)).rgb; let light = max(c.r, max(c.g, c.b)); let glow = 1.0 - 0.75 * light;
  return c * mix(1.0, 0.72, light) * (0.80 + 0.6 * glow * band(clamp(r * 1.3, 0.0, 1.0))) + tint(r) * exp(-abs(r - (1.0 - u.beat) * 0.7) * 14.0) * u.beat * 0.4 * glow * force;
}
