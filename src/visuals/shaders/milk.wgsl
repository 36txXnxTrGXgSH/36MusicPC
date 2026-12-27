@group(1) @binding(0) var past: texture_2d<f32>;
@group(1) @binding(1) var smp: sampler;

// L'image précédente est déformée, atténuée, puis on y dépose l'onde du moment.
@fragment fn fs(in: Out) -> @location(0) vec4f {
  let ratio = u.size.x / u.size.y;
  var p = (in.uv - 0.5) * vec2f(ratio, 1.0);
  let r = length(p);
  let program = u.time * 0.05;
  let spin = 0.012 * sin(program * 1.7) + 0.010 * sin(r * 5.0 - u.time * 0.4) * (0.4 + u.bass);
  let zoom = 0.982 - 0.020 * u.bass - 0.008 * sin(program * 2.3 + r * 3.0);
  var q = mat2x2f(cos(spin), sin(spin), -sin(spin), cos(spin)) * p * zoom;
  q += 0.0025 * vec2f(sin(p.y * 9.0 + u.time * 0.7), cos(p.x * 8.0 - u.time * 0.6));
  let v = variant();
  if (v == 1) {
    let turn = 0.035 + 0.05 * u.bass * (1.0 - r);
    q = rot(turn) * p * (0.970 - 0.015 * u.beat);
  } else if (v == 2) {
    q = p * (0.985 - 0.02 * u.bass) + 0.004 * vec2f(sin(p.y * 22.0 + u.time), cos(p.x * 22.0 + u.time * 0.8));
  } else if (v == 3) {
    let n = vec2f(fbm(p * 3.0 + u.time * 0.10), fbm(p * 3.0 + vec2f(9.0, 4.0) - u.time * 0.08)) - 0.47;
    q = p * 0.997 + n * (0.010 + 0.014 * u.bass) + vec2f(0.0, 0.0022);
  }
  var c = textureSampleLevel(past, smp, q / vec2f(ratio, 1.0) + 0.5, 0.0).rgb;
  c = max(c * 0.972 - 0.0012, vec3f(0.0));

  let tint = mix(hue(u.time * 0.031 + r * 0.25), u.accent.rgb, 0.45);
  let other = mix(hue(u.time * 0.031 + 0.45), u.second.rgb, 0.45);
  let shape = 0.5 + 0.5 * sin(program * 3.0);
  let turn = u.time * 0.11;
  let s = mat2x2f(cos(turn), sin(turn), -sin(turn), cos(turn)) * p;
  // Onde en ligne et onde en cercle se relaient.
  let line = abs(s.y - wave(clamp(s.x / ratio + 0.5, 0.0, 1.0)) * 0.32) * u.size.y;
  let angle = atan2(s.y, s.x) / 6.28318 + 0.5;
  let circle = abs(r - 0.20 - 0.05 * u.beat - wave(angle) * 0.16 * sin(angle * 3.14159)) * u.size.y;
  c += tint * exp(-line * 0.55) * shape * 0.55;
  c += other * exp(-circle * 0.55) * (1.0 - shape) * 0.65;
  let k = band(fract(angle * 2.0));
  c += tint * u.beat * 0.10 * exp(-abs(r - 0.33 - 0.12 * k) * 60.0);
  return vec4f(min(c, vec3f(2.2)), 1.0);
}
