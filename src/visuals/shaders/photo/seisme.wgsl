// Tremblement de terre : l'image vibre avec les graves ; une frappe forte la fend et décale ses blocs.
fn jolt(t: f32, k: f32) -> vec2f { let i = floor(t * k); return mix(hash2(vec2f(i, k)), hash2(vec2f(i + 1.0, k)), smoothstep(0.0, 1.0, t * k - i)) * 2.0 - 1.0; }
fn effect(v: View) -> vec3f {
  let t = since(); let f = v.force; let n = u.eye.x; let hard = 0.6 + 0.4 * max(u.ahead.y, u.ahead.z); let hit_ = select(exp(-t * 3.2), 0.0, u.eye.w < 0.5) * hard * f;
  // Secousse : un fond qui gronde avec la basse, un coup sec à chaque frappe.
  let force = 0.0022 * u.bass * f + 0.0085 * u.up.x * f + 0.030 * hit_ + 0.004 * u.beat * f; let shake = (jolt(u.time, 24.0) + 0.5 * jolt(u.time, 49.0)) * force; let roll = jolt(u.time, 19.0).x * force * 0.9;
  let p = rot(roll) * centre(v.uv) / (1.0 + 0.035 + 0.10 * hit_);
  // Failles : trois lignes brisées ; chaque bloc glisse le long de la sienne, puis revient en place.
  let g = hash2(vec2f(n, 3.0)); let lean = (g.x - 0.5) * 1.5; let slide = select(slip(0.0, 0.05, t) * (1.0 - slip(0.55, 1.5, t)), 0.0, u.eye.w < 0.5) * hard * min(f, 1.3); var move_ = vec2f(0.0); var gap = 9.0; var bank = 0.0;
  if (slide > 0.0) { for (var i = 0; i < 3; i++) {
    let k = f32(i); let h = hash2(vec2f(n * 3.0 + k, 8.0)); let a = lean + (h.x - 0.5) * 0.7 + k * 0.9; let dir = vec2f(cos(a), sin(a)); let nor = vec2f(-dir.y, dir.x); let along = dot(p, dir);
    let crooked = zigzag(along * 7.0 + k * 9.0, n) * 0.15 + zigzag(along * 29.0, n + k) * 0.040; let d = dot(p, nor) - (h.y - 0.5) * 0.7 + crooked; let side = select(-1.0, 1.0, d > 0.0); move_ += dir * side * 0.032 * slide + nor * side * 0.012 * slide; let open = abs(d) / (0.35 + 1.3 * hash(vec2f(floor(along * 7.0 + k * 9.0), n + 5.0))); if (open < gap) { gap = open; bank = side; }
  } }
  let q = (p - move_) / vec2f(ratio(), 1.0) + 0.5 + shake; var c = vec3f(0.0); let long = shake * 0.9 + vec2f(0.0, 0.010 * hit_);
  if (length(long) > 0.004) { for (var i = 0; i < 6; i++) { c += shot(v, q + long * (f32(i) / 5.0 - 0.5)); } c /= 6.0; } else { c = shot(v, q); }
  if (u.side.w > 0.5 && force > 0.004) { let s = normalize(shake + 1e-5) * force * 0.35; c.r = mix(c.r, shot(v, q + s).r, 0.8); c.b = mix(c.b, shot(v, q - s).b, 0.8); }
  // Le vide des failles : une ombre d'un côté, une arête claire de l'autre, une lueur au fond.
  if (slide > 0.0) {
  let wide = 0.0125 * slide; let hole = smoothstep(wide + px(), wide - px(), gap) * step(0.001, wide); var glow = vec3f(0.0); if (hole > 0.0) { glow = tint(0.8) * (0.55 + 0.45 * noise(vec2f(p.x * 14.0, p.y * 14.0 - u.time * 3.0))); }
  let deep = gap / max(wide, 1e-4);
  c = mix(c * (1.0 - 0.55 * exp(-gap * 42.0) * slide), vec3f(0.010) + glow * 0.16 * smoothstep(1.0, 0.0, deep), hole); c += (c * 1.6 + 0.10) * exp(-max(gap - wide, 0.0) * 420.0) * (1.0 - hole) * step(0.0, bank) * slide;
  }
  // Gravats et poussière.
  let dust = clamp(hit_ * 1.4 + 0.25 * u.bass * f, 0.0, 1.0);
  if (dust > 0.03) {
    for (var l = 0; l < 3; l++) {
      let k = f32(l); let m = 7.0 + 5.0 * k; let w = (p + vec2f(0.0, -u.time * (0.55 + 0.25 * k))) * m + k * 13.0; let id = floor(w); let h = hash2(id); if (h.x < 0.55) { continue; }
      let o = fract(w) - 0.5 - (hash2(id + 7.0) - 0.5) * 0.5; if (dot(o, o) > 0.019) { continue; } let a = u.time * (h.y - 0.5) * 9.0; let e = abs(rot(a) * o); let d = max(e.x * 0.9 + e.y * 0.5, e.y) - (0.03 + 0.07 * h.y); let near = smoothstep(0.02, -0.02, d); c = mix(c, vec3f(0.07, 0.06, 0.055) + 0.10 * tint(h.y), near * dust * 0.9);
    }
    c = mix(c, vec3f(0.42, 0.37, 0.32) * (0.4 + 0.6 * luma(c)), smoothstep(0.35, 0.95, fbm(p * 3.0 + vec2f(u.time * 0.4, -u.time * 0.2))) * dust * 0.28);
  }
  return c;
}
