#import bevy_pbr::forward_io::VertexOutput

struct SkyUniforms {
    top_color: vec4<f32>,
    horizon_color: vec4<f32>,
    sun_dir: vec4<f32>,
    params: vec4<f32>, // x = time, y = night_factor, z = flare_factor, w = unused
};

@group(2) @binding(0)
var<uniform> u: SkyUniforms;

fn hash31(p: vec3<f32>) -> f32 {
    let q = fract(p * 0.1031);
    let d = dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * d);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dir = normalize(in.world_position.xyz);
    let h = clamp(dir.y, 0.0, 1.0);

    // Dégradé atmosphérique zénith -> horizon
    var col = mix(u.horizon_color.rgb, u.top_color.rgb, pow(h, 0.52));

    // Disque solaire + halo de diffusion atmosphérique (HDR pour le Bloom)
    let sun_dir = normalize(u.sun_dir.xyz);
    let sdot = max(dot(dir, sun_dir), 0.0);
    let halo = pow(sdot, 12.0) * (0.45 + u.params.z * 0.55);
    let disc = smoothstep(0.9965, 0.9992, sdot) * (3.2 + u.params.z * 2.5);
    col += vec3<f32>(1.0, 0.78, 0.48) * halo + vec3<f32>(1.2, 0.95, 0.72) * disc;

    // Étoiles nocturnes scintillantes
    let night = u.params.y;
    if (night > 0.02 && dir.y > 0.05) {
        let cell = floor(dir * 260.0);
        let rnd = hash31(cell);
        if (rnd > 0.992) {
            let twinkle = 0.65 + 0.35 * sin(u.params.x * 3.0 + rnd * 120.0);
            col += vec3<f32>(0.85, 0.94, 1.15) * twinkle * night * smoothstep(0.05, 0.25, dir.y) * 1.6;
        }
    }

    return vec4<f32>(col, 1.0);
}
