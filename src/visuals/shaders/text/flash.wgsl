// Éteint entre deux basses ; chacune le rallume d'une autre couleur, flou et tremblant, avec la traînée
// horizontale d'un objectif de cinéma.
fn decor(uv: vec2f) -> vec3f { return room(uv) * 0.6; }
fn effect(p: vec2f, uv: vec2f) -> vec4f {
  let k = kick(2.4); let t = floor(u.time * 30.0); let shake = (vec2f(hash(vec2f(t, 1.0)), hash(vec2f(t, 2.0))) - 0.5) * 0.07 * kick(5.0);
  let h = word(p + shake); let old = bright_(hit() - 1.0); var c = bright_(hit()); c = mix(c, one(), 0.25);
  let blur = 0.012 + 0.16 * kick(4.0); let fill_ = soft_(h.d, blur * 2.0); let hot = exp(-max(h.d + 0.075, 0.0) / 0.020);
  var body = c * fill_ * (0.10 + 1.05 * k) * (0.65 + 0.35 * smoothstep(-0.09, 0.0, h.d)) + c * (0.75 * exp(-max(h.d, 0.0) / 0.045) + 0.42 * exp(-max(h.d, 0.0) / (0.10 + 0.34 * k))) * k * (1.0 - 0.6 * fill_) + vec3f(0.75) * hot * k * k;
  // Éteint, le caisson reste lisible : verre dépoli et liseré.
  let n = bevel(h, 0.035); let idle = (vec3f(0.05) + old * 0.05 + vec3f(0.35) * gloss(n, eye(p), lamp(), 0.35)) * ink(h.d) * (1.0 - k); let edge = mix(old, c, 0.7) * exp(-abs(h.d) / 0.010) * (0.30 + 0.5 * k);
  let reach = w.size.z * 0.5 + 0.2; let streak = (exp(-abs(p.y) / 0.014) + 0.22 * exp(-abs(p.y) / 0.09)) * smoothstep(reach + 1.2, 0.0, abs(p.x)) * pow(k, 2.2);
  body += mix(c, vec3f(0.35, 0.60, 1.0), 0.35) * streak * 0.75; return upon(vec4f(body + edge + idle, fill_ * (0.55 + 0.3 * k)), dusk(h.d, 0.5, 0.5 * (0.4 + k)));
}
