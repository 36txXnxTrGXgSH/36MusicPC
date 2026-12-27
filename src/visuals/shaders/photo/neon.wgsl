fn effect(v: View) -> vec3f {
  let uv = v.uv; let at = v.at; let force = v.force;
  let still = at_now(at, uv); let e = edges(at, 0.6); let g = edges(at, 2.4); let y = dot(still, vec3f(0.33));
  let run = band(fract(abs(at.q.x - 0.5) * 1.6)); let k = tint(at.q.y + 0.25 * sin(u.time * 0.3)); let bright = smoothstep(0.25, 0.7, dot(blurry(uv, 6.0), vec3f(0.33)));
  let trace = pow(smoothstep(0.025, mix(0.15, 0.55, bright), e), 1.0 + 0.4 * bright) * (0.30 + 1.5 * run) + g * (0.6 + 2.4 * run) * (1.0 - 0.7 * bright);
  return still * (0.30 + 0.12 * u.bass) * (1.0 - 0.65 * bright) + k * min(trace, 1.35) * force + y * 0.04;
}
