fn tower(id: vec2f) -> f32 {
  let h = hash(id * 1.0 + 11.0);
  if (variant() == 1) {
    let road = step(1.5, abs(id.x));
    return road * (0.35 + 2.3 * h * h + 0.8 * band(h) * (0.3 + h));
  }
  let r = length(id - vec2f(0.0, floor(u.time * 0.0)));
  return 0.08 + 1.9 * loopband(r * 0.045 + 0.02) * (0.65 + 0.35 * h);
}
@fragment fn fs(in: Out) -> @location(0) vec4f {
  let v = variant();
  let p = vec2f((in.uv.x - 0.5) * ratio(), 0.5 - in.uv.y);
  var ro: vec3f; var rd: vec3f;
  if (v == 1) {
    ro = vec3f(0.5 + 0.4 * sin(u.time * 0.2), 1.35 + 0.25 * sin(u.time * 0.15), u.time * 1.1);
    rd = normalize(vec3f(p.x, p.y - 0.12, 0.9));
  } else {
    let a = u.time * 0.12; ro = vec3f(sin(a) * 11.0, 6.4, cos(a) * 11.0);
    let f = normalize(vec3f(0.0, 0.2, 0.0) - ro); let s = normalize(cross(vec3f(0.0, 1.0, 0.0), f));
    rd = normalize(f * 1.35 + s * p.x + cross(f, s) * p.y);
  }
  rd += vec3f(0.00001, 0.00001, 0.00001);
  let sky = mix(u.second.rgb * 0.30, u.back.rgb * 0.22, clamp(rd.y * 2.5 + 0.35, 0.0, 1.0));
  var c = sky; let inv = 1.0 / rd;
  var id = floor(ro.xz); let st = sign(rd.xz);
  var side = (id + 0.5 + 0.5 * st - ro.xz) * inv.xz; var t = 0.0; var halo = vec3f(0.0);
  let w = select(0.36, 0.43, v == 1);
  for (var i = 0; i < i32(64.0 * (0.45 + 0.55 * u.shape.z)); i++) {
    let inside = v == 1 || max(abs(id.x + 0.5), abs(id.y + 0.5)) < 9.0;
    if (inside) {
      let h = tower(id); let ctr = vec3f(id.x + 0.5, h * 0.5, id.y + 0.5); let half_ = vec3f(w, h * 0.5, w);
      let m = (ctr - ro) * inv; let k = abs(inv) * half_;
      let t1 = m - k; let t2 = m + k; let tn = max(max(t1.x, t1.y), t1.z); let tf = min(min(t2.x, t2.y), t2.z);
      let col = tint(select(h * 0.55, hash(id + 2.0), v == 1));
      if (tn < tf && tf > 0.0 && tn > 0.0) {
        let q = ro + rd * tn; let top = t1.y > max(t1.x, t1.z); let lx = t1.x > t1.z;
        let l = q - ctr;
        if (v == 1) {
          let g = vec2f(select(l.x, l.z, lx) * 9.0 + 0.5, q.y * 9.0); let cell = floor(g); let f = abs(fract(g) - 0.5);
          let r = hash(cell + id * 17.0 + select(0.0, 5.0, lx));
          let on = step(0.55, r) * step(max(f.x, f.y), 0.30) * (0.20 + 1.3 * band(fract(r * 7.0)));
          c = u.back.rgb * 0.20 + select(mix(vec3f(1.0, 0.85, 0.55), col, 0.6) * on, vec3f(0.02), top);
          c += col * smoothstep(0.03, 0.0, h - q.y) * (0.7 + u.beat);
        } else {
          let e = min(w - abs(select(l.x, l.z, lx)), h - q.y);
          c = col * select(select(0.30, 0.16, lx) * (0.4 + 0.6 * q.y / h), 0.85, top);
          c += col * select(smoothstep(0.03, 0.0, e), smoothstep(0.05, 0.0, w - max(abs(l.x), abs(l.z))), top) * 0.7;
        }
        t = tn; c = mix(sky, c, exp(-tn * tn * select(0.0012, 0.006, v == 1))); break;
      }
      halo += col * h * 0.004;
    }
    if (side.x < side.y) { t = side.x; side.x += abs(inv.x); id.x += st.x; } else { t = side.y; side.y += abs(inv.z); id.y += st.y; }
    let y = ro.y + rd.y * t;
    if (y < 0.0) {
      let g = ro + rd * (-ro.y * inv.y);
      let grid = min(abs(fract(g.x) - 0.5), abs(fract(g.z) - 0.5));
      let r = length(g.xz);
      c = u.back.rgb * 0.18 + tint(0.5) * (0.05 + 0.35 * exp(-abs(fract(r * 0.12 - u.time * 0.25) - 0.5) * 14.0) * u.bass);
      if (v == 1) { c += u.accent.rgb * smoothstep(0.03, 0.0, abs(g.x - 0.5) - 0.01) * step(0.5, fract(g.z)) + u.second.rgb * smoothstep(0.05, 0.0, abs(abs(g.x - 0.5) - 1.42)) * (0.5 + u.beat); }
      c = mix(sky, c, exp(-dot(g - ro, g - ro) * select(0.0012, 0.006, v == 1)));
      break;
    }
    if (y > 4.2 && rd.y > 0.0) { break; }
  }
  return dither(film((c + halo) * u.look.y * 1.2), in.uv);
}
