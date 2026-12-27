fn effect(v: View) -> vec3f {
  let uv = v.uv; let at = v.at; let force = v.force;
  var c = at_now(at, uv); let n = clamp(floor(u.size.x / 15.0), 24.0, 110.0); let id = floor(uv.x * n); let b = band(abs((id + 0.5) / n * 2.0 - 1.0) * 0.9);
  let base = 0.86; let h = base - uv.y; let s = abs(fract(uv.x * n) - 0.5); let k = mix(tint(uv.x), vec3f(1.0), 0.55);
  c *= mix(1.0, 0.45, smoothstep(0.45, 1.0, uv.y)); let on = smoothstep(0.34, 0.28, s);
  c = mix(c, k, on * step(0.0, h) * step(h, 0.006 + 0.26 * b * b * force) * 0.95);
  return c + k * on * step(h, -0.004) * step(-h, 0.10 * b * b) * 0.28 * (1.0 + h * 9.0) + tint(uv.x) * exp(-abs(h) * 16.0) * b * 0.16;
}
