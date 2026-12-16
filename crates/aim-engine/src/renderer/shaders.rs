use glow::HasContext;

pub(super) const MESH_VERT_SRC: &str = r#"#version 300 es
precision highp float;

layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_normal;

uniform mat4 u_mvp;
uniform mat4 u_model;

out vec3 v_world_pos;
out vec3 v_normal;

void main() {
    vec4 world = u_model * vec4(a_pos, 1.0);
    v_world_pos = world.xyz;
    v_normal = normalize(mat3(u_model) * a_normal);
    gl_Position = u_mvp * vec4(a_pos, 1.0);
}
"#;

pub(super) const MESH_FRAG_SRC: &str = r#"#version 300 es
precision highp float;

in vec3 v_world_pos;
in vec3 v_normal;

uniform vec3 u_color;
uniform vec3 u_eye;
uniform float u_rim;
uniform float u_emissive;
uniform float u_alpha;

uniform vec3 u_fog_color;
uniform float u_fog_density;

uniform vec3 u_grid_color;
uniform float u_grid_minor;
uniform float u_grid_major;
uniform float u_grid_intensity;
uniform vec2 u_grid_fade;

out vec4 frag_color;

float grid_line(vec2 uv, float scale, float width) {
    vec2 coord = uv / scale;
    vec2 delta = max(fwidth(coord), vec2(1e-5));
    vec2 grid = abs(fract(coord - 0.5) - 0.5) / delta;
    float line = min(grid.x, grid.y);
    return 1.0 - smoothstep(0.0, width, line);
}

void main() {
    vec3 n = normalize(v_normal);
    vec3 light_dir = normalize(vec3(0.45, 0.85, 0.55));
    // Cool fill from the opposite side so the right-hand walls do not go
    // pitch black and the scene keeps its volume.
    vec3 fill_dir = normalize(vec3(-0.55, 0.35, -0.50));
    float diff = max(dot(n, light_dir), 0.0);
    float fill = max(dot(n, fill_dir), 0.0);
    float hemi = 0.5 + 0.5 * n.y;
    float height = clamp(v_world_pos.y / 8.5, 0.0, 1.0);
    vec3 ambient = mix(
        vec3(0.16, 0.19, 0.25),
        vec3(0.34, 0.40, 0.50),
        clamp(hemi * 0.60 + height * 0.40, 0.0, 1.0)
    );

    vec3 view_dir = normalize(u_eye - v_world_pos);
    float fresnel = pow(1.0 - max(dot(n, view_dir), 0.0), 2.4) * u_rim;

    vec3 lit = u_color * (ambient + diff * 0.55 + fill * 0.22)
        + vec3(1.0, 0.92, 0.88) * fresnel * 0.35;
    lit = mix(lit, u_color, clamp(u_emissive, 0.0, 1.0));

    float dist = length(u_eye - v_world_pos);

    if (u_grid_intensity > 0.001 && n.y > 0.5) {
        float fade = 1.0 - smoothstep(u_grid_fade.x, u_grid_fade.y, dist);
        float minor = grid_line(v_world_pos.xz, u_grid_minor, 1.0);
        float major = grid_line(v_world_pos.xz, u_grid_major, 1.35);
        lit += u_grid_color * (minor * 0.50 + major * 0.85) * u_grid_intensity * fade;
    }

    float fog = 1.0 - exp(-pow(dist * u_fog_density, 2.0));
    lit = mix(lit, u_fog_color, clamp(fog, 0.0, 1.0));

    frag_color = vec4(lit, u_alpha);
}
"#;

pub(super) const BG_VERT_SRC: &str = r#"#version 300 es
precision highp float;

layout(location = 0) in vec2 a_pos;
out vec2 v_ndc;

void main() {
    v_ndc = a_pos;
    gl_Position = vec4(a_pos, 0.0, 1.0);
}
"#;

pub(super) const BG_FRAG_SRC: &str = r#"#version 300 es
precision highp float;

in vec2 v_ndc;

uniform mat4 u_inv_vp;
uniform vec3 u_eye;
uniform vec3 u_top;
uniform vec3 u_horizon;
uniform vec3 u_glow;

out vec4 frag_color;

float hash12(vec2 p) {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}

void main() {
    vec4 far = u_inv_vp * vec4(v_ndc, 1.0, 1.0);
    vec3 dir = normalize(far.xyz / far.w - u_eye);
    float h = dir.y;

    float t = smoothstep(0.16, 0.72, max(h, 0.0));
    vec3 col = mix(u_horizon, u_top, t);

    // Wide, low-intensity haze: fades up into the night sky instead of
    // reading as a lit strip above the back wall.
    float haze = exp(-pow((h - 0.30) / 0.28, 2.0));
    col += u_glow * haze;

    // Dithering keeps the dark gradient free of visible banding.
    col += (hash12(gl_FragCoord.xy) - 0.5) * (1.5 / 255.0);

    frag_color = vec4(col, 1.0);
}
"#;

pub(super) unsafe fn compile_program(
    gl: &glow::Context,
    vert_src: &str,
    frag_src: &str,
) -> Result<glow::Program, String> {
    let program = gl
        .create_program()
        .map_err(|e| format!("create_program: {e}"))?;
    let vs = compile_shader(gl, glow::VERTEX_SHADER, vert_src)?;
    let fs = compile_shader(gl, glow::FRAGMENT_SHADER, frag_src)?;
    gl.attach_shader(program, vs);
    gl.attach_shader(program, fs);
    gl.link_program(program);
    if !gl.get_program_link_status(program) {
        let err = gl.get_program_info_log(program);
        gl.delete_program(program);
        return Err(format!("Program link error: {err}"));
    }
    gl.detach_shader(program, vs);
    gl.detach_shader(program, fs);
    gl.delete_shader(vs);
    gl.delete_shader(fs);
    Ok(program)
}

unsafe fn compile_shader(
    gl: &glow::Context,
    shader_type: u32,
    src: &str,
) -> Result<glow::Shader, String> {
    let shader = gl
        .create_shader(shader_type)
        .map_err(|e| format!("create_shader: {e}"))?;
    gl.shader_source(shader, src);
    gl.compile_shader(shader);
    if !gl.get_shader_compile_status(shader) {
        let err = gl.get_shader_info_log(shader);
        gl.delete_shader(shader);
        return Err(format!("Shader compile error: {err}"));
    }
    Ok(shader)
}
