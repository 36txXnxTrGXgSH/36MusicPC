// Éteint entre deux basses ; chacune le rallume d'une autre couleur, flou et tremblant.
fn decor(uv: vec2f) -> vec3f { return room(uv) * 0.6; }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(2.4); let t = floor(u.time * 30.0); let shake = (vec2f(hash(vec2f(t, 1.0)), hash(vec2f(t, 2.0))) - 0.5) * 0.07 * kick(5.0);
  let h = word(p + shake); let old = bright_(hit() - 1.0); var c = bright_(hit()); c = mix(c, one(), 0.25);
  let blur = 0.012 + 0.16 * kick(4.0); let fill_ = soft_(h.d, blur * 2.0);
  let body = c * fill_ * (0.10 + 1.25 * k) + c * exp(-max(h.d, 0.0) / (0.06 + 0.34 * k)) * 0.95 * k + vec3f(0.6) * soft_(h.d + 0.05, blur) * k * k;
  let edge = mix(old, c, 0.7) * exp(-abs(h.d) / 0.010) * (0.30 + 0.5 * k); return upon(vec4f(body + edge, fill_ * (0.30 + 0.5 * k)), dusk(h.d, 0.5, 0.5 * (0.4 + k)));
}
