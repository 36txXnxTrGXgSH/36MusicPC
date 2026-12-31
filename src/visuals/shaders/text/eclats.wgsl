// La basse fait voler le mot en éclats, qui se recollent aussitôt.
const SHARD: f32 = 3.1;
fn cell(q: vec2f) -> vec3f { let s = vec2f(q.x + 0.35 * q.y + 0.10 * sin(q.y * 5.0), q.y - 0.22 * q.x + 0.08 * sin(q.x * 4.0)) * SHARD; let c = floor(s); let f = s - c; return vec3f(c, step(f.x, f.y)); }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = 0.62 * pow(kick(5.2), 1.4); let h0 = word(p); var o = vec4f(0.0);
  if (k < 0.012) { o = shard(p, cell(p), h0.d, 0.0); } else if (h0.d < 1.15 * k + 0.25 * k * w.size.z * 0.5 + 0.1) {
    // Le mot s'écarte dans son ensemble, et chaque éclat file de son côté : on ne cherche que ceux
    // qui ont pu arriver ici.
    let base = floor(cell(p / (1.0 + 0.22 * k)).xy); let r = min(i32(ceil(k * 1.05 * SHARD + 0.2)), 2); let box = w.size.zw * 0.5 + 0.15;
    for (var y = -r; y <= r; y++) { for (var x = -r; x <= r; x++) {
      let n = base + vec2f(f32(x), f32(y)); let a = hash(n) * TAU; let l = hash(n + 7.0); let way = vec2f(cos(a), sin(a)); let go = p - n / SHARD * 0.22 * k;
      for (var z = 0; z < 2; z++) {
        let c = vec3f(n, f32(z)); let v = select(way, vec2f(-way.y, way.x) * 0.8 - way * 0.6, z == 1); let q = go - (v * vec2f(1.0, 0.8) - vec2f(0.0, 0.25)) * (0.15 + 0.85 * fract(l + 0.41 * c.z)) * k;
        if (any(abs(q) > box)) { continue; } if (all(cell(q) == c)) { let d = within(q, px()).d; if (d < px()) { o = upon(shard(q, c, d, k), o); } }
      }
    } }
  }
  return upon(o, dusk(h0.d, 0.3, 0.35 * (1.0 - k))) + light(mix(one(), vec3f(1.0), 0.3) * exp(-max(h0.d, 0.0) / 0.25) * k * 0.9);
}
fn shard(q: vec2f, c: vec3f, d: f32, k: f32) -> vec4f {
  let s = vec2f(q.x + 0.35 * q.y + 0.10 * sin(q.y * 5.0), q.y - 0.22 * q.x + 0.08 * sin(q.x * 4.0)) * SHARD; let f = fract(s); let e = min(min(min(f.x, 1.0 - f.x), min(f.y, 1.0 - f.y)), abs(f.x - f.y)) / SHARD; let tone = hash(c.xy + c.z * 0.5 + 3.0); let facet = 0.45 + 0.60 * fract(tone + steps(5.0) * 0.21 + u.time * 0.05);
  let glass = mix(one(), two(), tone) * facet + vec3f(1.0) * (0.65 * exp(-e / 0.008) * (0.25 + min(k * 3.0, 1.0)) + 0.35 * smoothstep(-0.03, 0.0, d)); return paint(glass, ink(d));
}
