// Lettres dessinées au trait, sur une grille de trois points par cinq. Le titre et l'artiste arrivent en
// lignes de seize, déjà coupées et centrées par le programme.
var<private> GLYPHS: array<vec2u, 64> = array<vec2u, 64>(vec2u(0xffffffffu, 0xffffffffu), vec2u(0xe551133cu, 0xffffff86u), vec2u(0x755110c0u, 0xcddbb767u), vec2u(0xd9933115u, 0xffffffbdu), vec2u(0xb55110c0u, 0xffffcddbu), vec2u(0x76ecc002u, 0xffffffffu), vec2u(0xff76c002u, 0xffffffffu), vec2u(0xd9933115u, 0xff788bbdu), vec2u(0xff86e2c0u, 0xffffffffu), vec2u(0xffffffd1u, 0xffffffffu), vec2u(0xff9ddbb2u, 0xffffffffu), vec2u(0xffe662c0u, 0xffffffffu), vec2u(0xffffecc0u, 0xffffffffu), vec2u(0xe227700cu, 0xffffffffu), vec2u(0xff2ee00cu, 0xffffffffu), vec2u(0xbdd99331u, 0xffff155bu), vec2u(0x7551100cu, 0xffffff67u), vec2u(0xbdd99331u, 0xffea155bu), vec2u(0x7551100cu, 0xffffe767u), vec2u(0xdbb33115u, 0xffffff9du), vec2u(0xffffd120u, 0xffffffffu), vec2u(0x2bbdd990u, 0xffffffffu), vec2u(0xffff2dd0u, 0xffffffffu), vec2u(0x2ee77cc0u, 0xffffffffu), vec2u(0xffffc2e0u, 0xffffffffu), vec2u(0xffd77270u, 0xffffffffu), vec2u(0xffecc220u, 0xffffffffu), vec2u(0xbdd99331u, 0xffff155bu), vec2u(0xffecd113u, 0xffffffffu), vec2u(0xecc55113u, 0xffffffffu), vec2u(0xb7755113u, 0xffff9ddbu), vec2u(0xffe28661u, 0xffffffffu), vec2u(0xb7766002u, 0xffffcddbu), vec2u(0xd9933115u, 0xff677bbdu), vec2u(0xffffd220u, 0xffffffffu), vec2u(0x15577331u, 0x7bbdd997u), vec2u(0x155bbdd9u, 0xff877331u), vec2u(0xffffff86u, 0xffffffffu), vec2u(0xffffff41u, 0xffffffffu), vec2u(0xffffffddu, 0xffffffffu), vec2u(0x9551133eu, 0xffffbdd9u), vec2u(0xffffdd71u, 0xffffffffu), vec2u(0xa7755113u, 0xffffffddu), vec2u(0xffffffc2u, 0xffffffffu), vec2u(0xffffaa44u, 0xffffffffu), vec2u(0xffd99331u, 0xffffffffu), vec2u(0xffdbb551u, 0xffffffffu), vec2u(0xffffa486u, 0xffffffffu), vec2u(0xffffffcau, 0xffffffffu), vec2u(0xffffffffu, 0xffffffffu), vec2u(0xffffffffu, 0xffffffffu), vec2u(0xffffffffu, 0xffffffffu), vec2u(0xffffffffu, 0xffffffffu), vec2u(0xffffffffu, 0xffffffffu), vec2u(0xffffffffu, 0xffffffffu), vec2u(0xffffffffu, 0xffffffffu), vec2u(0xffffffffu, 0xffffffffu), vec2u(0xffffffffu, 0xffffffffu), vec2u(0xffffffffu, 0xffffffffu), vec2u(0xffffffffu, 0xffffffffu), vec2u(0xffffffffu, 0xffffffffu), vec2u(0xffffffffu, 0xffffffffu), vec2u(0xffffffffu, 0xffffffffu), vec2u(0xffffffffu, 0xffffffffu));
// Distance au trait d'une lettre : `p` de (0, 0) en haut à gauche à (2, 4) en bas à droite.
fn glyph(code: u32, p: vec2f) -> f32 {
  let g = GLYPHS[code & 63u]; var d = 9.0;
  for (var i = 0u; i < 8u; i++) {
    let s = (select(g.x, g.y, i > 3u) >> ((i % 4u) * 8u)) & 0xffu; if (s == 0xffu) { break; }
    let a = vec2f(f32((s & 15u) % 3u), f32((s & 15u) / 3u)); let b = vec2f(f32((s >> 4u) % 3u), f32((s >> 4u) / 3u)); let e = b - a; let q = p - a;
    d = min(d, length(q - e * clamp(dot(q, e) / max(dot(e, e), 1e-4), 0.0, 1.0)));
  }
  return d;
}
fn spelled(which: i32, col: i32, row: i32) -> u32 {
  let i = row * 16 + col; let k = i / 16; let j = (i / 4) % 4; let f = u32(select(u.view[k][j], u.before[k % 2][j], which == 1)); return (f >> u32((i % 4) * 6)) & 63u;
}
// Lignes et largeur du titre (0) ou de l'artiste (1). Zéro ligne : rien d'écrivable.
fn rows_of(which: i32) -> f32 { return select(u.before[2].x, u.before[2].y, which == 1); }
fn wide_of(which: i32) -> f32 { return select(u.before[2].z, u.before[2].w, which == 1); }
// Distance au texte, trois unités par lettre et six par ligne, depuis le coin en haut à gauche.
fn written(which: i32, p: vec2f) -> f32 {
  let c = floor(vec2f((p.x + 0.5) / 3.0, (p.y + 1.0) / 6.0)); if (c.x < 0.0 || c.y < 0.0 || c.x >= wide_of(which) || c.y >= rows_of(which)) { return 9.0; }
  return glyph(spelled(which, i32(c.x), i32(c.y)), p - c * vec2f(3.0, 6.0));
}
// Le même texte dans un cadre : `q` centré, `half_` ses demi-dimensions. Rend la distance dans l'unité de `q`.
fn fitted(which: i32, q: vec2f, half_: vec2f) -> f32 {
  let n = vec2f(wide_of(which) * 3.0 - 1.0, rows_of(which) * 6.0 - 2.0); if (n.y < 1.0) { return 9.0; } let k = min(2.0 * half_.x / n.x, 2.0 * half_.y / n.y); return written(which, q / k + n * 0.5) * k;
}
// Quelques mots fixes, cinq lettres par nombre : `n` lettres, trois unités chacune.
fn phrase(w: vec4u, n: i32, p: vec2f) -> f32 {
  let i = i32(floor((p.x + 0.5) / 3.0)); if (i < 0 || i >= n || p.y < -1.0 || p.y > 5.0) { return 9.0; } return glyph((w[i / 5] >> u32((i % 5) * 6)) & 63u, p - vec2f(f32(i) * 3.0, 0.0));
}
fn centred(w: vec4u, n: i32, q: vec2f, tall: f32) -> f32 { let k = tall / 4.0; return phrase(w, n, q / k + vec2f(f32(n) * 1.5 - 0.5, 2.0)) * k; }
