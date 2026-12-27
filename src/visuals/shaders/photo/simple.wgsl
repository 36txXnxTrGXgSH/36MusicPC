fn effect(v: View) -> vec3f {
  let uv = v.uv; let at = v.at;
  return at_now(at, uv);
}
