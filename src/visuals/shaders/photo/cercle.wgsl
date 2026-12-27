fn effect(v: View) -> vec3f {
  let uv = v.uv; let force = v.force;
  let p = (uv - 0.5) * vec2f(ratio(), 1.0) / min(ratio(), 1.0); let r = length(p); let a = fract(atan2(p.x, p.y) / TAU + 1.0);
  let R = 0.235 + 0.020 * u.beat * force; var c = blurry(uv, 4.5) * (0.55 + 0.15 * u.bass);
  let n = 128.0; let b = bars(r - R - 0.012, a, n, 0.21 * force, 0.0); let k = mix(u.accent.rgb, u.second.rgb, abs(a * 2.0 - 1.0));
  c *= 1.0 - 0.5 * exp(-max(r - R, 0.0) * 9.0); c = mix(c, mix(k, vec3f(1.0), 0.30), b.x); c += k * exp(-max(r - R, 0.0) * 13.0) * (0.10 + 0.45 * u.bass);
  let asp = u.photo.x; let focus = select(vec2f(0.5), u.subject.xy / vec2f(asp, 1.0), u.subject.z > 0.5); let span = min(asp, 1.0) * 0.86;
  let half_ = span * 0.5 / vec2f(asp, 1.0); let ctr = clamp(focus, half_, 1.0 - half_);
  let disc = textureSampleLevel(now, smp, ctr + p / R * half_, lod(vec2f(textureDimensions(now)), span * 0.5 / R)).rgb;
  c = mix(c, disc, smoothstep(R, R - 0.003, r)); return c + mix(k, vec3f(1.0), 0.5) * smoothstep(0.004, 0.0, abs(r - R) - 0.002);
}
