// Le jeu « Glisse » : sol, route, pièces et ciel, puis halo.

struct Globals {
    view: mat4x4<f32>,
    eye: vec4<f32>,      // place, puis secondes
    right: vec4<f32>,    // vers la droite de l'image
    up: vec4<f32>,
    ahead: vec4<f32>,    // devant, puis intensité du morceau
    size: vec4<f32>,     // largeur, hauteur, décor, finesse
    music: vec4<f32>,    // graves, médiums, aigus, battement
    ship: vec4<f32>,     // place du véhicule, puis distance parcourue
    low: vec4<f32>,      // ciel à l'horizon, puis densité de la brume
    high: vec4<f32>,     // ciel au zénith, puis demi-largeur de la route
    sun: vec4<f32>,
    sun_dir: vec4<f32>,  // puis part de lumière ambiante
    soil: vec4<f32>,     // puis part de la nuit
    soil2: vec4<f32>,    // puis nuages
    trip: vec4<f32>,     // décor suivant, place du passage, part de son ciel, longueur du passage
    next: vec4<f32>,     // sol du décor suivant
    next2: vec4<f32>,
};
@group(0) @binding(0) var<uniform> g: Globals;

const SPACE = 1; const NEON = 2; const OCEAN = 3; const CITY = 4;
const PEAKS = 5; const DESERT = 6; const DEEP = 7; const VOLCANO = 8;

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
        mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    let r = mat2x2(1.6, 1.2, -1.2, 1.6);
    let q = r * p;
    return noise(p) * 0.55 + noise(q) * 0.29 + noise(r * q) * 0.16;
}

/// Du froid au chaud, comme les couleurs des blocs.
fn warm(h: f32) -> vec3<f32> {
    let k = clamp(h, 0.0, 1.0) * 5.0;
    let c = array(vec3(0.36, 0.08, 0.95), vec3(0.04, 0.32, 1.0), vec3(0.03, 0.80, 0.34),
        vec3(1.0, 0.80, 0.06), vec3(1.0, 0.36, 0.02), vec3(1.0, 0.05, 0.08));
    let i = min(i32(k), 4);
    return mix(c[i], c[i + 1], k - f32(i));
}

// --- Ciel ----------------------------------------------------------------------------------

/// L'horizon accompagne la pente : dans une longue descente, le sol fuit sous l'horizontale.
fn level(d: vec3<f32>) -> vec3<f32> {
    return normalize(vec3(d.x, d.y - g.sun.w, d.z));
}

fn haze(way: vec3<f32>) -> vec3<f32> {
    let d = level(way);
    let h = smoothstep(-0.06, 0.6, d.y);
    let s = max(dot(d, g.sun_dir.xyz), 0.0);
    return mix(g.low.rgb, g.high.rgb, h) + g.sun.rgb * (pow(s, 6.0) * 0.16 + pow(s, 40.0) * 0.25);
}

fn stars(d: vec3<f32>, many: f32) -> vec3<f32> {
    // Trois plans, choisis selon la direction dominante : pas de pincement au zénith.
    let a = abs(d);
    var uv = d.xy / a.z;
    if a.x > a.y && a.x > a.z { uv = d.yz / a.x; } else if a.y > a.z { uv = d.xz / a.y; }
    let p = uv * 55.0;
    let i = floor(p);
    let r = hash(i + 7.0);
    if r > many { return vec3(0.0); }
    let c = fract(p) - 0.5 - (vec2(hash(i + 1.0), hash(i + 2.0)) - 0.5) * 0.7;
    let w = 0.75 + 0.25 * sin(g.eye.w * (1.0 + r * 60.0) + r * 900.0);
    return mix(vec3(0.7, 0.8, 1.0), vec3(1.0, 0.85, 0.7), hash(i + 3.0)) * exp(-dot(c, c) * 420.0 * (0.4 + r / many)) * w * 2.2;
}

/// Une planète : couleur, puis part couverte.
fn planet(d: vec3<f32>, at: vec3<f32>, radius: f32, a: vec3<f32>, b: vec3<f32>) -> vec4<f32> {
    let c = normalize(at);
    let k = dot(d, c);
    let side = length(d - c * k) / radius;
    if k < 0.0 || side > 1.25 { return vec4(0.0); }
    let n = normalize((d - c * k) / radius - c * sqrt(max(1.0 - side * side, 0.0)));
    let bands = fbm(vec2(n.y * 5.0 + fbm(n.xz * 3.0) * 0.8, n.x * 1.2));
    let light = max(dot(n, g.sun_dir.xyz), 0.0) + 0.03;
    let body = smoothstep(1.0, 0.985, side);
    let air = exp(-max(side - 1.0, 0.0) * 18.0) * (1.0 - body) * 0.35;
    return vec4(mix(a, b, bands) * light * body + b * air * light, body);
}

fn sky(way: vec3<f32>) -> vec3<f32> {
    let c = sky_of(way, i32(g.size.z), g.soil2.rgb);
    if g.trip.z <= 0.0 { return c; }
    return mix(c, sky_of(way, i32(g.trip.x), g.next2.rgb), g.trip.z);
}

fn sky_of(way: vec3<f32>, place: i32, rocks: vec3<f32>) -> vec3<f32> {
    var c = haze(way);
    let d = level(way);
    let night = g.soil.w;
    let s = dot(d, g.sun_dir.xyz);
    let around = atan2(d.x, d.z);
    let t = g.eye.w;
    switch place {
        case SPACE: {
            let cloud = fbm(d.xy * 2.4 + d.z * 1.7);
            let far = fbm(d.zy * 3.1 + d.x * 2.0 + 9.0);
            c += (vec3(0.26, 0.05, 0.42) * pow(cloud, 4.0) + vec3(0.02, 0.16, 0.36) * pow(far, 4.0)) * (0.8 + g.music.y * 0.6);
            c += stars(d, 0.30);
            var p = planet(d, vec3(-0.75, 0.32, 1.0), 0.30, vec3(0.75, 0.30, 0.14), vec3(1.0, 0.72, 0.45));
            // Anneau, devant puis derrière la planète.
            let q = d - normalize(vec3(-0.75, 0.32, 1.0));
            let e = length(vec2(q.x * 0.94 + q.y * 0.34, (q.y * 0.94 - q.x * 0.34) * 4.2));
            let ring = smoothstep(0.37, 0.39, e) * smoothstep(0.62, 0.58, e) * (0.45 + 0.55 * noise(vec2(e * 90.0, 1.0)));
            let front = f32(q.y * 0.94 - q.x * 0.34 < 0.0);
            c = mix(c, p.rgb, p.a) + p.rgb * (1.0 - p.a);
            c = mix(c, vec3(0.62, 0.48, 0.36), ring * max(front, 1.0 - p.a) * 0.8);
            p = planet(d, vec3(1.0, 0.16, 0.7), 0.09, vec3(0.10, 0.25, 0.62), vec3(0.55, 0.85, 1.0));
            c = mix(c, p.rgb, p.a) + p.rgb * (1.0 - p.a);
        }
        case NEON: {
            // Soleil rayé, plus grand sur les graves.
            let flat_dir = normalize(vec3(g.sun_dir.x, 0.0, g.sun_dir.z));
            let u = vec2(dot(d, normalize(cross(vec3(0.0, 1.0, 0.0), flat_dir))), d.y - 0.17);
            let r = length(u) / (0.23 + g.music.x * 0.025);
            let gap = smoothstep(0.0, 0.03, abs(fract(d.y * 22.0 - t * 0.15) - 0.5) - clamp(0.30 - d.y * 1.1, 0.0, 0.3));
            let disc = smoothstep(1.0, 0.985, r) * gap * f32(dot(d, flat_dir) > 0.0);
            c = mix(c, mix(vec3(1.0, 0.08, 0.42), vec3(1.0, 0.78, 0.16), smoothstep(0.0, 0.36, d.y)) * 1.5, disc);
            c += stars(d, 0.10) * smoothstep(0.1, 0.5, d.y);
        }
        case OCEAN, PEAKS, DESERT: {
            let clear = 1.0 - g.soil2.w;
            c += g.sun.rgb * smoothstep(0.9993, 0.9997, s) * 6.0 * (1.0 - smoothstep(0.55, 0.95, night));
            if night > 0.02 {
                c += stars(d, 0.16) * smoothstep(0.03, 0.35, d.y) * night * clear;
                let m = planet(d, g.sun_dir.xyz + vec3(0.0, 0.03, 0.0), 0.045, vec3(0.80, 0.84, 0.96), vec3(1.0));
                c = mix(c, vec3(0.80, 0.86, 1.0) * (0.75 + 0.35 * m.g), smoothstep(0.75, 1.0, night) * m.a * (0.25 + 0.75 * clear));
            }
            if d.y > 0.015 {
                let p = d.xz / (d.y + 0.12);
                let k = smoothstep(0.50 - 0.22 * g.soil2.w, 0.82 - 0.16 * g.soil2.w, fbm(p * 0.9 + t * 0.012)) * smoothstep(0.015, 0.2, d.y);
                c = mix(c, mix(g.low.rgb * 0.8, vec3(1.0, 0.95, 0.9) * (1.0 - 0.9 * night) * (1.0 - 0.45 * g.soil2.w), 0.55) * (0.6 + 0.5 * max(s, 0.0)), k * 0.75);
            }
            if place != OCEAN {
                // Reliefs lointains : arêtes vives en montagne, plateaux au désert.
                for (var i = 0; i < 3; i++) {
                    let f = f32(i);
                    var h = fbm(vec2(around * (7.0 + f * 5.0) + f * 31.0, f)) * (0.20 - f * 0.055);
                    if place == DESERT { h = smoothstep(0.35, 0.55, h / (0.20 - f * 0.055)) * (0.085 - f * 0.02); }
                    // Le pied des reliefs se perd dans la brume.
                    let cover = smoothstep(0.0, 0.004, h - d.y - 0.004) * smoothstep(-0.03, 0.035, d.y);
                    let snow = f32(place == PEAKS) * smoothstep(0.02, 0.09, d.y + noise(vec2(around * 60.0, d.y * 90.0)) * 0.03);
                    let rock = mix(rocks * 0.5, vec3(0.62, 0.70, 0.82), snow) * (1.0 - 0.82 * night);
                    c = mix(c, mix(rock, g.low.rgb, 0.72 - f * 0.18), cover);
                }
            }
        }
        case CITY: {
            c += stars(d, 0.05) * smoothstep(0.15, 0.5, d.y);
            let m = planet(d, vec3(0.5, 0.42, 1.0), 0.06, vec3(0.75, 0.78, 0.9), vec3(1.0, 0.98, 0.9));
            c = mix(c, m.rgb * 1.3, m.a) + m.rgb * (1.0 - m.a);
            for (var i = 0; i < 2; i++) {
                let f = f32(i);
                let x = around * (20.0 + f * 12.0) + f * 11.0;
                let h = (0.045 + 0.15 * pow(hash(vec2(floor(x), f)), 2.2)) * (1.0 - f * 0.35);
                let lit = f32(hash(floor(vec2(x * 5.0, d.y * 150.0))) > 0.72) * smoothstep(0.3, 0.45, fract(d.y * 150.0));
                let body = mix(g.low.rgb * 0.35, vec3(1.0, 0.72, 0.38) * 0.55, lit * 0.6);
                c = mix(c, mix(body, g.low.rgb, 0.55 - f * 0.25), f32(d.y < h) * smoothstep(-0.04, 0.03, d.y));
            }
        }
        case DEEP: {
            // Rais de lumière venus de la surface.
            let p = d.xz / max(d.y + 0.35, 0.05);
            let ray = fbm(vec2(atan2(p.x, p.y) * 9.0, t * 0.25)) * smoothstep(0.0, 0.9, d.y + 0.15);
            c += vec3(0.10, 0.45, 0.50) * pow(ray, 2.0) * (0.9 + g.music.x * 0.6);
        }
        case VOLCANO: {
            let smoke = fbm(d.xz / (abs(d.y) + 0.25) * 1.3 + vec2(t * 0.03, 0.0));
            c = mix(c, vec3(0.022, 0.014, 0.018), smoothstep(0.35, 0.75, smoke) * 0.8);
            // Le volcan, au bout de la route.
            let x = abs(atan2(d.x * g.sun_dir.z - d.z * g.sun_dir.x, d.x * g.sun_dir.x + d.z * g.sun_dir.z));
            let h = 0.30 - x * 0.62 + noise(vec2(around * 40.0, 0.0)) * 0.012;
            let cone = smoothstep(0.0, 0.005, min(h, 0.235) - d.y) * smoothstep(-0.04, 0.05, d.y);
            let run = pow(1.0 - abs(noise(vec2(around * 34.0, d.y * 9.0 + t * 0.12)) * 2.0 - 1.0), 9.0);
            let lava = vec3(1.0, 0.22, 0.03) * run * smoothstep(0.02, 0.22, d.y) * (1.2 + g.music.x * 2.0);
            c = mix(c, vec3(0.03, 0.018, 0.02) + lava, cone);
            c += vec3(1.0, 0.28, 0.06) * exp(-length(vec2(x * 1.4, d.y - 0.27)) * 9.0) * (0.55 + g.music.x);
        }
        default: {}
    }
    return c;
}

fn fogged(c: vec3<f32>, at: vec3<f32>) -> vec3<f32> {
    let away = at - g.eye.xyz;
    let k = length(away) * g.low.w;
    return mix(haze(away / max(length(away), 0.001)), c, exp(-k * k));
}

struct SkyOut { @builtin(position) at: vec4<f32>, @location(0) uv: vec2<f32> };

@vertex
fn vs_sky(@builtin(vertex_index) i: u32) -> SkyOut {
    let uv = vec2(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    // Tout au fond : seuls les pixels que rien ne couvre sont calculés.
    return SkyOut(vec4(uv, 1.0, 1.0), uv);
}

@fragment
fn fs_sky(v: SkyOut) -> @location(0) vec4<f32> {
    let d = normalize(g.ahead.xyz + g.right.xyz * v.uv.x + g.up.xyz * v.uv.y);
    return vec4(sky(d), 1.0);
}

// --- Route et sol --------------------------------------------------------------------------

struct Skin {
    @location(0) at: vec3<f32>,
    /// Écart au milieu de la route, en mètres.
    @location(1) side: f32,
    @location(2) run: f32,
    @location(3) heat: f32,
    @location(4) beat: f32,
    @location(5) up: vec3<f32>,
};

struct SkinOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) track: vec4<f32>,
    @location(2) normal: vec3<f32>,
};

/// Part du sol suivant, à une distance donnée.
fn passed(run: f32) -> f32 {
    return smoothstep(g.trip.y - g.trip.w * 0.5, g.trip.y + g.trip.w * 0.5, run);
}

fn height(p: vec2<f32>, side: f32, k: f32) -> f32 {
    if k <= 0.0 { return height_of(p, side, i32(g.size.z)); }
    if k >= 1.0 { return height_of(p, side, i32(g.trip.x)); }
    return mix(height_of(p, side, i32(g.size.z)), height_of(p, side, i32(g.trip.x)), k);
}

fn height_of(p: vec2<f32>, side: f32, place: i32) -> f32 {
    let far = smoothstep(9.0, 75.0, abs(side));
    switch place {
        case NEON: { return pow(noise(p * 0.035), 2.0) * 60.0 * far * far; }
        case OCEAN: { return (sin(p.x * 0.16 + g.eye.w * 0.9) + sin(p.y * 0.21 + g.eye.w * 1.2)) * 0.35; }
        case PEAKS: { return (pow(fbm(p * 0.013), 1.6) * 150.0 + noise(p * 0.12) * 3.0) * far - 2.0; }
        case DESERT: { return (1.0 - abs(noise(p * 0.017 + noise(p * 0.03)) * 2.0 - 1.0)) * 17.0 * far; }
        case DEEP: { return (fbm(p * 0.03) * 26.0) * far + noise(p * 0.3) * 0.5; }
        case VOLCANO: { return (abs(fbm(p * 0.028) - 0.5) * 88.0 + noise(p * 0.16) * 2.5) * far; }
        default: { return 0.0; }
    }
}

@vertex
fn vs_ground(v: Skin) -> SkinOut {
    var at = v.at;
    let e = 1.5;
    let k = passed(v.run);
    let h = height(at.xz, v.side, k);
    let n = vec3(h - height(at.xz + vec2(e, 0.0), v.side, k), e, h - height(at.xz + vec2(0.0, e), v.side, k));
    at.y += h;
    return SkinOut(g.view * vec4(at, 1.0), at, vec4(v.side, v.run, v.heat, h), normalize(n));
}

@fragment
fn fs_ground(v: SkinOut) -> @location(0) vec4<f32> {
    let lines = max(fwidth(v.track.xy / 7.0), vec2(0.0001));
    let k = passed(v.track.y);
    // Un sol gagne sur l'autre par plaques ; vers l'espace, il se défait.
    let edge = smoothstep(0.0, 0.22, k * 1.22 - noise(v.at.xz * 0.055) * 0.72 - noise(v.at.xz * 0.23) * 0.28);
    let a = i32(g.size.z);
    let b = i32(g.trip.x);
    if (a == SPACE && edge < 0.5) || (b == SPACE && edge >= 0.5 && k > 0.0) { discard; }
    var c = vec3(0.0);
    if edge < 1.0 && a != SPACE { c = ground_of(v, a, g.soil.rgb, g.soil2.rgb, lines); }
    if edge > 0.0 && b != SPACE {
        let d = ground_of(v, b, g.next.rgb, g.next2.rgb, lines);
        c = mix(c, d, select(edge, 1.0, a == SPACE));
    }
    return vec4(fogged(c, v.at), 1.0);
}

fn ground_of(v: SkinOut, place: i32, soil: vec3<f32>, soil2: vec3<f32>, lines: vec2<f32>) -> vec3<f32> {
    let n = normalize(v.normal);
    let p = v.at.xz;
    let look = normalize(v.at - g.eye.xyz);
    let sun = max(dot(n, g.sun_dir.xyz), 0.0);
    let light = g.sun.rgb * sun + mix(g.low.rgb, g.high.rgb, 0.5 + 0.5 * n.y) * g.sun_dir.w;
    let away = length(v.at - g.eye.xyz);
    let fine = clamp(1.0 - away / 170.0, 0.0, 1.0);
    var c = soil;
    switch place {
        case NEON: {
            let q = abs(fract(vec2(v.track.x, v.track.y) / 7.0 - 0.5) - 0.5) / lines;
            let line = 1.0 - min(min(q.x, q.y) / 1.4, 1.0);
            let wave = 0.5 + 0.5 * sin(v.track.y * 0.05 - g.eye.w * 4.0);
            c = soil + soil2 * line * (0.55 + g.music.x * 1.3 * wave) + soil2 * v.track.w * 0.006;
        }
        case OCEAN: {
            let a = noise(p * 0.55 + g.eye.w * 0.55);
            let b = noise(p * 0.95 - g.eye.w * 0.42 + 9.0);
            let w = normalize(vec3((a - 0.5) * (0.12 + 0.5 * fine), 1.0, (b - 0.5) * (0.12 + 0.5 * fine)));
            let back = reflect(look, w);
            let edge = 0.04 + 0.96 * pow(1.0 - max(dot(-look, w), 0.0), 4.0);
            c = mix(mix(soil, soil2, a * b * 1.6) * (1.0 - 0.72 * g.soil.w), haze(vec3(back.x, abs(back.y), back.z)), edge);
            c += g.sun.rgb * pow(max(dot(back, g.sun_dir.xyz), 0.0), 240.0) * 5.0;
            c += vec3(0.5) * smoothstep(0.62, 0.8, a * b * 1.6 + fine * 0.05) * fine * (1.0 - 0.8 * g.soil.w);
        }
        case CITY: {
            let q = abs(fract(p / 26.0) - 0.5) * 26.0;
            let street = smoothstep(9.3, 9.8, max(q.x, q.y));
            let lamp = pow(max(1.0 - length(fract(p / 13.0) - 0.5) * 3.0, 0.0), 2.0) * street;
            c = mix(soil, soil2, street) + vec3(1.0, 0.55, 0.2) * lamp * 0.8;
        }
        case PEAKS: {
            let snow = smoothstep(0.62, 0.86, n.y + (noise(p * 0.35) - 0.5) * 0.25);
            c = mix(soil2 * (0.6 + noise(p * 0.7) * 0.6), soil, snow) * light;
        }
        case DESERT: {
            let ripple = sin((p.x + noise(p * 0.08) * 26.0) * 1.9) * 0.10 * fine;
            c = mix(soil, soil2, noise(p * 0.05)) * light * (1.0 + ripple);
        }
        case DEEP: {
            let a = noise(p * 0.32 + g.eye.w * 0.35);
            let b = noise(p * 0.41 - g.eye.w * 0.28 + 5.0);
            let web = pow(1.0 - abs(a - b), 14.0) * fine;
            c = mix(soil, soil2, noise(p * 0.09)) * light + vec3(0.25, 0.75, 0.7) * web * (0.5 + g.music.x);
        }
        case VOLCANO: {
            let crack = 1.0 - smoothstep(0.0, 0.032, abs(fbm(p * 0.045) - 0.47));
            let flow = noise(p * 0.22 + g.eye.w * 0.3);
            c = soil * (0.5 + noise(p * 0.6)) * light * 1.6;
            c += mix(vec3(1.0, 0.10, 0.01), vec3(1.0, 0.62, 0.10), flow) * crack * (1.1 + g.music.x * 2.2);
        }
        default: {}
    }
    return c;
}

@vertex
fn vs_road(v: Skin) -> SkinOut {
    return SkinOut(g.view * vec4(v.at, 1.0), v.at, vec4(v.side, v.run, v.heat, v.beat), v.up);
}

fn line(d: f32, half: f32, soft: f32) -> f32 {
    return 1.0 - smoothstep(half, half + soft, abs(d));
}

@fragment
fn fs_road(v: SkinOut) -> @location(0) vec4<f32> {
    let x = abs(v.track.x);
    let color = warm(v.track.z);
    let soft = max(fwidth(v.track.x), 0.01);
    let gap = v.track.y - g.ship.w;
    // Une onde part du véhicule à chaque battement.
    let wave = exp(-pow((gap - (1.0 - g.music.w) * 70.0) / 9.0, 2.0)) * g.music.w;
    var c = vec3(0.012, 0.013, 0.02) + color * (0.035 + 0.05 * wave);
    c += haze(reflect(normalize(v.at - g.eye.xyz), normalize(v.normal))) * 0.10;
    if x < g.high.w {
        // Bords des trois voies ; au-delà, un bas-côté vide et plus sombre.
        let lanes = max(line(x - 1.12, 0.03, soft), line(x - 3.32, 0.04, soft));
        c *= 1.0 - 0.45 * smoothstep(3.32, 3.6, x);
        let step = max(fwidth(v.track.w), 0.0005);
        let beat = abs(v.track.w - round(v.track.w)) / step;
        let bar = abs(v.track.w - round(v.track.w / 4.0) * 4.0) / step;
        let thin = clamp(0.10 / step, 0.0, 1.0);
        c += color * (lanes * 0.75 + (1.0 - min(beat / 1.3, 1.0)) * 0.10 * thin + (1.0 - min(bar / 2.2, 1.0)) * 0.55 * thin);
    } else {
        c += color * (0.9 + g.music.x * 1.6 + wave * 2.5);
    }
    return vec4(fogged(c, v.at), 1.0);
}

// --- Pièces --------------------------------------------------------------------------------

struct Corner { @location(0) at: vec3<f32>, @location(1) normal: vec3<f32> };
struct Piece {
    @location(2) x: vec4<f32>,
    @location(3) y: vec4<f32>,
    @location(4) z: vec4<f32>,
    /// Couleur, puis matière : 0 mate, 1 bloc, 2 fenêtres, 3 lumière.
    @location(5) color: vec4<f32>,
    /// Éclat, graine, brillance, libre.
    @location(6) more: vec4<f32>,
};
struct PieceOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) here: vec3<f32>,
    @location(3) @interpolate(flat) color: vec4<f32>,
    @location(4) @interpolate(flat) more: vec4<f32>,
    @location(5) @interpolate(flat) scale: vec3<f32>,
};

@vertex
fn vs_piece(c: Corner, p: Piece) -> PieceOut {
    let v = vec4(c.at, 1.0);
    let at = vec3(dot(p.x, v), dot(p.y, v), dot(p.z, v));
    let scale = max(vec3(length(vec3(p.x.x, p.y.x, p.z.x)), length(vec3(p.x.y, p.y.y, p.z.y)),
        length(vec3(p.x.z, p.y.z, p.z.z))), vec3(0.0001));
    let n = c.normal / (scale * scale);
    let normal = vec3(dot(p.x.xyz, n), dot(p.y.xyz, n), dot(p.z.xyz, n));
    return PieceOut(g.view * vec4(at, 1.0), at, normal, c.at, p.color, p.more, scale);
}

@fragment
fn fs_piece(v: PieceOut) -> @location(0) vec4<f32> {
    let n = normalize(v.normal);
    let look = normalize(g.eye.xyz - v.at);
    let sun = max(dot(n, g.sun_dir.xyz), 0.0);
    // Une lampe suit la caméra : rien n'est jamais tout noir, même la nuit.
    let lamp = max(dot(n, look), 0.0);
    let light = g.sun.rgb * sun + mix(g.low.rgb, g.high.rgb, 0.5 + 0.5 * n.y) * g.sun_dir.w + vec3(0.16) * lamp;
    let edge = pow(1.0 - lamp, 3.0);
    let shine = pow(max(dot(reflect(-look, n), g.sun_dir.xyz), 0.0), 40.0) * v.more.z;
    var c = v.color.rgb;
    switch i32(v.color.a) {
        case 1: {
            let a = abs(v.here);
            // La deuxième plus grande coordonnée vaut un sur les arêtes : les bords brillent.
            let rim = smoothstep(0.80, 0.97, max(min(a.x, a.y), min(max(a.x, a.y), a.z)));
            c = c * (light * 0.55 + 0.28 + edge * 0.5) + mix(c, vec3(1.0), 0.25) * rim * (0.7 + v.more.x) + vec3(shine);
            c += v.color.rgb * v.more.x * 0.8;
        }
        case 2: {
            let here = (v.here + vec3(0.0, 1.0, 0.0)) * v.scale;
            let cell = vec2(select(here.x, here.z, abs(n.x) > abs(n.z)) / 1.7, here.y / 2.4);
            let i = floor(cell);
            let f = abs(fract(cell) - 0.5);
            let on = hash(i + v.more.y * 91.0);
            // Les étages s'allument avec la musique.
            let level = f32(v.here.y * 0.5 + 0.5 < 0.15 + g.music.x * 0.9);
            let glass = f32(max(f.x - 0.02, f.y) < 0.30) * f32(abs(n.y) < 0.5);
            let shade = mix(vec3(1.0, 0.70, 0.36), v.more.x * vec3(0.4, 0.9, 1.6), f32(on > 0.93));
            let blur = clamp(1.0 - length(v.at - g.eye.xyz) / 260.0, 0.0, 1.0);
            c = c * light + shade * glass * mix(0.10, f32(on > 0.60) * (0.55 + 0.7 * level), blur);
        }
        case 3: { c = c * (1.0 + v.more.x); }
        default: { c = c * light + vec3(shine) + (g.high.rgb + g.sun.rgb * 0.25) * edge * 0.35 * v.more.z + c * v.more.x; }
    }
    return vec4(fogged(c, v.at), 1.0);
}

/// Lueur douce : pleine au centre de la forme, nulle au bord.
@fragment
fn fs_glow(v: PieceOut) -> @location(0) vec4<f32> {
    let look = normalize(g.eye.xyz - v.at);
    let k = pow(abs(dot(normalize(v.normal), look)), 2.5);
    let away = length(v.at - g.eye.xyz) * g.low.w;
    return vec4(v.color.rgb * v.more.x * k * exp(-away * away), 0.0);
}

// --- Halo et image finale ------------------------------------------------------------------

@group(1) @binding(0) var smp: sampler;
@group(1) @binding(1) var full: texture_2d<f32>;
@group(1) @binding(2) var bloom_a: texture_2d<f32>;
@group(1) @binding(3) var bloom_b: texture_2d<f32>;
@group(1) @binding(4) var bloom_c: texture_2d<f32>;

struct Flat { @builtin(position) at: vec4<f32>, @location(0) uv: vec2<f32> };

@vertex
fn vs_flat(@builtin(vertex_index) i: u32) -> Flat {
    let uv = vec2(f32((i << 1u) & 2u), f32(i & 2u));
    return Flat(vec4(uv * vec2(2.0, -2.0) + vec2(-1.0, 1.0), 0.0, 1.0), uv);
}

@fragment
fn fs_down(v: Flat) -> @location(0) vec4<f32> {
    let s = 1.0 / vec2<f32>(textureDimensions(full));
    var c = vec3(0.0);
    for (var i = 0; i < 4; i++) {
        let o = vec2(f32(i & 1) * 2.0 - 1.0, f32(i >> 1u) * 2.0 - 1.0) * s;
        c += textureSampleLevel(full, smp, v.uv + o, 0.0).rgb;
    }
    return vec4(min(c * 0.25, vec3(6.0)), 1.0);
}

@fragment
fn fs_show(v: Flat) -> @location(0) vec4<f32> {
    var c = textureSampleLevel(full, smp, v.uv, 0.0).rgb;
    if g.size.w > 0.5 {
        let b = textureSampleLevel(bloom_a, smp, v.uv, 0.0).rgb * 0.4 + textureSampleLevel(bloom_b, smp, v.uv, 0.0).rgb * 0.35
            + textureSampleLevel(bloom_c, smp, v.uv, 0.0).rgb * 0.25;
        c = c * 0.86 + b * 0.30 + max(b - 0.5, vec3(0.0)) * 0.35;
    }
    let e = v.uv - 0.5;
    c *= 1.0 - dot(e, e) * 0.55;
    // Courbe de film : les fortes lumières gardent leur couleur.
    c = clamp(c * (2.51 * c + 0.03) / (c * (2.43 * c + 0.59) + 0.14), vec3(0.0), vec3(1.0));
    let grain = (hash(v.at.xy) - 0.5) / 255.0;
    return vec4(pow(c, vec3(1.0 / 2.2)) + grain, 1.0);
}
