// L'image devient liquide : une onde par temps fort, un courant lent, et le relief de l'image
// suivante qui la bosselle. Les couleurs se séparent sur les pentes.
fn effect(v: View) -> vec3f {
  let r = vec2f(ratio(), 1.0); let p = v.uv * r; var bend = vec2f(0.0); let gap = 60.0 / clamp(u.go.z, 60.0, 180.0); var crest = 0.0;
  for (var i = 0; i < 3; i++) {
    let k = f32(i); let age = u.shape.w + k * gap; let at = hash2(vec2f(u.subject.w - k, 5.0)) * 0.7 + 0.15;
    let o = p - at * r; let l = length(o) + 0.0001; let w = l - age * 0.75; let much = exp(-age * 1.9 - w * w * 130.0) * smoothstep(0.0, 0.06, l);
    bend += o / l * cos(w * 46.0) * much; crest += much * max(sin(w * 46.0), 0.0);
  }
  let t = u.time * 0.30; let flow = vec2f(noise(p * 2.6 + vec2f(t, 3.0)), noise(p * 2.6 + vec2f(9.0, -t))) - 0.5;
  // Relief grossier de l'image suivante.
  let g = vec3f(0.3, 0.59, 0.11); let h = 0.02; let here = dot(textureSampleLevel(after, smp, v.uv, 5.0).rgb, g);
  var slope_ = vec2f(dot(textureSampleLevel(after, smp, v.uv + vec2f(h, 0.0), 5.0).rgb, g), dot(textureSampleLevel(after, smp, v.uv + vec2f(0.0, h), 5.0).rgb, g)) - here; slope_ = clamp(slope_, vec2f(-0.25), vec2f(0.25));
  let shift = (bend * 0.040 + flow * (0.018 + 0.075 * u.level1.y) + slope_ * 0.22 * u.level1.x + 0.0016 * u.level1.z * sin(p.yx * 80.0 + u.time * 7.0)) * v.force / r;
  let split = 0.08 + 0.30 * u.onset.z; let mid = shot(v, v.uv + shift); var c = mid;
  if (u.side.w > 0.5 && dot(shift, shift) > 0.000004) { c = vec3f(shot(v, v.uv + shift * (1.0 + split)).r, mid.g, shot(v, v.uv + shift * (1.0 - split)).b); }
  let shine = dot(bend * 1.6 + flow * 0.5 + slope_ * 0.9, vec2f(-0.55, -0.83));
  return c * (1.0 + 0.55 * shine) + tint(0.7) * crest * (0.10 + 0.25 * u.bass) + min(pow(max(shine, 0.0), 4.0) * 0.4, 0.35);
}
