// Réduction de moitié : chaque point est la moyenne des quatre du niveau précédent.
@group(0) @binding(0) var from_: texture_2d<f32>;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  return vec4f(f32((i << 1u) & 2u) * 2.0 - 1.0, f32(i & 2u) * 2.0 - 1.0, 0.0, 1.0);
}
@fragment fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
  let p = vec2i(pos.xy) * 2; let most = vec2i(textureDimensions(from_)) - 1;
  return (textureLoad(from_, min(p, most), 0) + textureLoad(from_, min(p + vec2i(1, 0), most), 0)
        + textureLoad(from_, min(p + vec2i(0, 1), most), 0) + textureLoad(from_, min(p + 1, most), 0)) * 0.25;
}
