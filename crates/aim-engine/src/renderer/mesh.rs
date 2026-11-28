use std::f32::consts::PI;

use glow::HasContext;

pub(super) struct Mesh {
    pub(super) vao: glow::VertexArray,
    pub(super) _vbo: glow::Buffer,
    pub(super) _ebo: glow::Buffer,
    pub(super) index_count: i32,
}

unsafe fn upload_mesh(
    gl: &glow::Context,
    vertices: &[f32],
    indices: &[u16],
) -> Result<Mesh, String> {
    let vao = gl.create_vertex_array().map_err(|e| format!("vao: {e}"))?;
    let vbo = gl.create_buffer().map_err(|e| format!("vbo: {e}"))?;
    let ebo = gl.create_buffer().map_err(|e| format!("ebo: {e}"))?;

    gl.bind_vertex_array(Some(vao));

    gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
    gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, f32_as_u8(vertices), glow::STATIC_DRAW);

    gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
    gl.buffer_data_u8_slice(
        glow::ELEMENT_ARRAY_BUFFER,
        u16_as_u8(indices),
        glow::STATIC_DRAW,
    );

    let stride = (6 * std::mem::size_of::<f32>()) as i32;
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, stride, 0);
    gl.enable_vertex_attrib_array(1);
    gl.vertex_attrib_pointer_f32(
        1,
        3,
        glow::FLOAT,
        false,
        stride,
        (3 * std::mem::size_of::<f32>()) as i32,
    );

    gl.bind_vertex_array(None);

    Ok(Mesh {
        vao,
        _vbo: vbo,
        _ebo: ebo,
        index_count: indices.len() as i32,
    })
}

pub(super) unsafe fn create_sphere_mesh(
    gl: &glow::Context,
    stacks: u16,
    slices: u16,
) -> Result<Mesh, String> {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();

    for i in 0..=stacks {
        let v = i as f32 / stacks as f32;
        let phi = v * PI;
        for j in 0..=slices {
            let u = j as f32 / slices as f32;
            let theta = u * 2.0 * PI;

            let x = theta.cos() * phi.sin();
            let y = phi.cos();
            let z = theta.sin() * phi.sin();
            vertices.extend_from_slice(&[x, y, z, x, y, z]);
        }
    }

    let ring = slices + 1;
    for i in 0..stacks {
        for j in 0..slices {
            let a = i * ring + j;
            let b = (i + 1) * ring + j;
            let c = (i + 1) * ring + (j + 1);
            let d = i * ring + (j + 1);
            indices.extend_from_slice(&[a, d, b, b, d, c]);
        }
    }

    upload_mesh(gl, &vertices, &indices)
}

pub(super) unsafe fn create_cube_mesh(gl: &glow::Context) -> Result<Mesh, String> {
    #[rustfmt::skip]
    let vertices: [f32; 24 * 6] = [
        -0.5, -0.5,  0.5,  0.0,  0.0,  1.0,
         0.5, -0.5,  0.5,  0.0,  0.0,  1.0,
         0.5,  0.5,  0.5,  0.0,  0.0,  1.0,
        -0.5,  0.5,  0.5,  0.0,  0.0,  1.0,
         0.5, -0.5, -0.5,  0.0,  0.0, -1.0,
        -0.5, -0.5, -0.5,  0.0,  0.0, -1.0,
        -0.5,  0.5, -0.5,  0.0,  0.0, -1.0,
         0.5,  0.5, -0.5,  0.0,  0.0, -1.0,
         0.5, -0.5,  0.5,  1.0,  0.0,  0.0,
         0.5, -0.5, -0.5,  1.0,  0.0,  0.0,
         0.5,  0.5, -0.5,  1.0,  0.0,  0.0,
         0.5,  0.5,  0.5,  1.0,  0.0,  0.0,
        -0.5, -0.5, -0.5, -1.0,  0.0,  0.0,
        -0.5, -0.5,  0.5, -1.0,  0.0,  0.0,
        -0.5,  0.5,  0.5, -1.0,  0.0,  0.0,
        -0.5,  0.5, -0.5, -1.0,  0.0,  0.0,
        -0.5,  0.5,  0.5,  0.0,  1.0,  0.0,
         0.5,  0.5,  0.5,  0.0,  1.0,  0.0,
         0.5,  0.5, -0.5,  0.0,  1.0,  0.0,
        -0.5,  0.5, -0.5,  0.0,  1.0,  0.0,
        -0.5, -0.5, -0.5,  0.0, -1.0,  0.0,
         0.5, -0.5, -0.5,  0.0, -1.0,  0.0,
         0.5, -0.5,  0.5,  0.0, -1.0,  0.0,
        -0.5, -0.5,  0.5,  0.0, -1.0,  0.0,
    ];
    let mut indices = Vec::with_capacity(36);
    for face in 0..6u16 {
        let base = face * 4;
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    upload_mesh(gl, &vertices, &indices)
}

pub(super) unsafe fn create_fullscreen_triangle(
    gl: &glow::Context,
) -> Result<(glow::VertexArray, glow::Buffer), String> {
    let vao = gl
        .create_vertex_array()
        .map_err(|e| format!("bg vao: {e}"))?;
    let vbo = gl.create_buffer().map_err(|e| format!("bg vbo: {e}"))?;
    let vertices: [f32; 6] = [-1.0, -1.0, 3.0, -1.0, -1.0, 3.0];

    gl.bind_vertex_array(Some(vao));
    gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
    gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, f32_as_u8(&vertices), glow::STATIC_DRAW);
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0);
    gl.bind_vertex_array(None);

    Ok((vao, vbo))
}

fn f32_as_u8(data: &[f32]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(data.as_ptr() as *const u8, std::mem::size_of_val(data)) }
}

fn u16_as_u8(data: &[u16]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(data.as_ptr() as *const u8, std::mem::size_of_val(data)) }
}
