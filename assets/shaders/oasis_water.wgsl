#import bevy_pbr::forward_io::VertexOutput

struct WaterUniforms {
    time: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
    sun_dir: vec4<f32>,
    sky_color: vec4<f32>,
    center: vec4<f32>,
};

@group(2) @binding(0)
var<uniform> u: WaterUniforms;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let wp = in.world_position.xyz;
    let t = u.time;

    // Normales de vagues procédurales multi-fréquences
    let w1 = cos(wp.x * 1.45 + t * 2.2) * 0.11;
    let w2 = -sin(wp.z * 1.75 - t * 1.8) * 0.10;
    let r = length(wp.xz - u.center.xz) / (1.0 + u.center.w * 0.14); // center.w : croissance
    let ripple = cos(r * 2.4 - t * 2.8) * 0.05;
    let N = normalize(vec3<f32>(w1 + ripple, 1.0, w2 + ripple));
    let V = normalize(vec3<f32>(0.35, 0.82, 0.45));

    // Effet Fresnel (reflet du ciel sur les angles rasants)
    let fresnel = pow(1.0 - max(dot(N, V), 0.0), 3.0);

    // Caustiques lumineuses animées
    let p = wp.xz * 0.9;
    let c1 = sin(p.x * 2.6 + t * 1.7) * cos(p.y * 2.6 - t * 1.4);
    let c2 = sin((p.x + p.y) * 3.3 - t * 2.1);
    let caustic = pow(clamp(0.5 + 0.5 * (c1 + c2) * 0.5, 0.0, 1.0), 3.8);

    // Dégradé profondeur (turquoise sombre -> clair sur les bords)
    let deep_col = vec3<f32>(0.02, 0.34, 0.48);
    let shallow_col = vec3<f32>(0.12, 0.82, 0.80);
    let edge = smoothstep(5.0, 6.9, r);
    var col = mix(deep_col, shallow_col, edge * 0.85 + caustic * 0.25);
    col += vec3<f32>(0.22, 1.35, 1.30) * caustic * 0.42;

    // Reflet spéculaire solaire HDR (déclenche le Bloom)
    let sun_dir = normalize(u.sun_dir.xyz);
    let H = normalize(sun_dir + V);
    let spec = pow(max(dot(N, H), 0.0), 80.0);
    col = mix(col, u.sky_color.rgb, fresnel * 0.55) + vec3<f32>(2.4, 2.0, 1.4) * spec;

    // Écume animée sur le rivage
    let angle = atan2(wp.z - u.center.z, wp.x - u.center.x);
    let foam = smoothstep(6.05, 6.95, r + sin(angle * 8.0 + t * 2.2) * 0.22);
    col = mix(col, vec3<f32>(0.95, 1.05, 1.02), foam * 0.7);

    let alpha = mix(0.88, 0.22, smoothstep(6.55, 7.05, r));
    return vec4<f32>(col, alpha);
}
