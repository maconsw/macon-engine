//! Test bộ đọc `.glb`. Mọi tệp mẫu được dựng tại chỗ từ chuỗi JSON và byte, không lấy mô hình của ai.

use std::rc::Rc;

use glam::{Mat4, Vec3};

use super::viewer::glb::{Limits, LoadError, Part, load, load_with};
use super::viewer::orbit::Orbit;
use super::viewer::pick::{Mesh, Object, pick, scene_bounds};

/// Hình vuông cạnh 1 trong mặt XY, nhìn từ +Z thấy ngược chiều kim đồng hồ.
const QUAD: [[f32; 3]; 4] = [
    [0.0, 0.0, 0.0],
    [1.0, 0.0, 0.0],
    [1.0, 1.0, 0.0],
    [0.0, 1.0, 0.0],
];
const INDICES: [u16; 6] = [0, 1, 2, 0, 2, 3];

const DOC: &str = r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],
"meshes":[{"primitives":[{"attributes":{"POSITION":0,"NORMAL":1},"indices":2}]}],
"buffers":[{"byteLength":108}],
"bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":48},{"buffer":0,"byteOffset":48,"byteLength":48},
{"buffer":0,"byteOffset":96,"byteLength":12}],
"accessors":[{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
{"bufferView":1,"componentType":5126,"count":4,"type":"VEC3"},
{"bufferView":2,"componentType":5123,"count":6,"type":"SCALAR"}]}"#;

fn floats(values: &[[f32; 3]]) -> Vec<u8> {
    values
        .iter()
        .flatten()
        .flat_map(|v| v.to_le_bytes())
        .collect()
}

fn quad_bin() -> Vec<u8> {
    let mut bin = floats(&QUAD);
    bin.extend(floats(&[[0.0, 0.0, 1.0]; 4]));
    bin.extend(INDICES.iter().flat_map(|i| i.to_le_bytes()));
    bin
}

/// Đóng gói `.glb`: đầu tệp 12 byte, khối JSON, khối BIN (bỏ khi rỗng), mỗi khối đệm cho đủ bội 4.
fn glb(json: &str, bin: &[u8]) -> Vec<u8> {
    let mut chunks = Vec::new();
    for (kind, data, pad) in [(b"JSON", json.as_bytes(), b' '), (b"BIN\0", bin, 0)] {
        if data.is_empty() {
            continue;
        }
        let len = data.len().next_multiple_of(4);
        chunks.extend((len as u32).to_le_bytes());
        chunks.extend(kind);
        chunks.extend(data);
        chunks.resize(chunks.len() + len - data.len(), pad);
    }
    let mut file = b"glTF".to_vec();
    file.extend(2u32.to_le_bytes());
    file.extend((12 + chunks.len() as u32).to_le_bytes());
    file.extend(chunks);
    file
}

/// `DOC` với một đoạn được thay. Đoạn cũ phải có thật, để test không xanh giả.
fn doc(from: &str, to: &str) -> String {
    assert!(DOC.contains(from), "DOC không có {from}");
    DOC.replacen(from, to, 1)
}

fn quad(json: &str) -> Result<Vec<Part>, LoadError> {
    load(&glb(json, &quad_bin()))
}

/// Lỗi của một tệp bị từ chối (`Part` không so sánh được).
fn refused(result: Result<Vec<Part>, LoadError>) -> LoadError {
    result.expect_err("tệp phải bị từ chối")
}

fn one(json: &str, bin: &[u8]) -> Part {
    let parts = load(&glb(json, bin)).expect("tệp hợp lệ");
    assert_eq!(parts.len(), 1);
    parts[0].clone()
}

#[test]
fn a_quad_becomes_one_mesh() {
    let part = one(DOC, &quad_bin());
    assert_eq!(part.shape.positions, QUAD);
    assert_eq!(part.shape.normals, [[0.0, 0.0, 1.0]; 4]);
    assert_eq!(part.shape.indices, [0, 1, 2, 0, 2, 3]);
    assert_eq!(part.transform, Mat4::IDENTITY);
    assert_eq!(part.base_color, [1.0; 4]);
}

#[test]
fn node_transforms_compose_and_instances_share_one_mesh() {
    let json = doc(
        r#""nodes":[{"mesh":0}]"#,
        r#""nodes":[{"mesh":0,"translation":[1,0,0],"children":[1]},{"mesh":0,"scale":[2,2,2]}]"#,
    );
    let parts = quad(&json).unwrap();
    assert_eq!(parts.len(), 2);
    let at = |i: usize| parts[i].transform.transform_point3(Vec3::ONE);
    assert_eq!(at(0), Vec3::new(2.0, 1.0, 1.0));
    assert_eq!(at(1), Vec3::new(3.0, 2.0, 2.0));
    assert!(Rc::ptr_eq(&parts[0].shape, &parts[1].shape));
}

#[test]
fn a_node_matrix_is_read_by_columns() {
    let json = doc(
        r#"{"mesh":0}"#,
        r#"{"mesh":0,"matrix":[1,0,0,0, 0,1,0,0, 0,0,1,0, 5,6,7,1]}"#,
    );
    let part = one(&json, &quad_bin());
    assert_eq!(
        part.transform,
        Mat4::from_translation(Vec3::new(5.0, 6.0, 7.0))
    );
}

#[test]
fn the_material_gives_the_base_colour() {
    let json = doc(r#""indices":2"#, r#""indices":2,"material":0"#).replacen(
        r#""scene":0,"#,
        r#""scene":0,"materials":[{"pbrMetallicRoughness":{"baseColorFactor":[0.5,0.25,0,1]}}],"#,
        1,
    );
    assert_eq!(one(&json, &quad_bin()).base_color, [0.5, 0.25, 0.0, 1.0]);
}

#[test]
fn indices_may_be_bytes_words_or_absent() {
    for (kind, width) in [(5121, 1), (5125, 4)] {
        let mut bin = quad_bin()[..96].to_vec();
        bin.extend(
            INDICES
                .iter()
                .flat_map(|&i| u32::from(i).to_le_bytes()[..width].to_vec()),
        );
        let json = doc("5123", &kind.to_string())
            .replace(
                r#""byteLength":12}"#,
                &format!(r#""byteLength":{}}}"#, 6 * width),
            )
            .replace("108", &bin.len().to_string());
        assert_eq!(one(&json, &bin).shape.indices, [0, 1, 2, 0, 2, 3]);
    }
    // Không có `indices`: ba đỉnh liền nhau là một tam giác.
    let json = doc(r#","indices":2"#, "").replace(r#""count":4"#, r#""count":3"#);
    assert_eq!(one(&json, &quad_bin()).shape.indices, [0, 1, 2]);
}

#[test]
fn interleaved_attributes_follow_the_stride() {
    let mut bin = Vec::new();
    for p in QUAD {
        bin.extend(floats(&[p, [0.0, 0.0, 1.0]]));
    }
    bin.extend(&quad_bin()[96..]);
    let json = doc(
        r#"{"buffer":0,"byteOffset":0,"byteLength":48},{"buffer":0,"byteOffset":48,"byteLength":48}"#,
        r#"{"buffer":0,"byteLength":96,"byteStride":24},{"buffer":0,"byteLength":96,"byteStride":24}"#,
    )
    .replace(
        r#"{"bufferView":1,"#,
        r#"{"bufferView":1,"byteOffset":12,"#,
    );
    let part = one(&json, &bin);
    assert_eq!(part.shape.positions, QUAD);
    assert_eq!(part.shape.normals, [[0.0, 0.0, 1.0]; 4]);
}

#[test]
fn missing_normals_are_computed_flat_and_degenerate_triangles_are_dropped() {
    // Tam giác thứ hai là (0, 0, 0): diện tích 0.
    let mut bin = quad_bin();
    bin[102..].copy_from_slice(&[0; 6]);
    let part = one(&doc(r#","NORMAL":1"#, ""), &bin);
    assert_eq!(part.shape.positions, QUAD[..3]);
    assert_eq!(part.shape.normals, [[0.0, 0.0, 1.0]; 3]);
    assert_eq!(part.shape.indices, [0, 1, 2]);

    bin[96..].copy_from_slice(&[0; 12]);
    let error = refused(load(&glb(&doc(r#","NORMAL":1"#, ""), &bin)));
    assert_eq!(
        error,
        LoadError::Mesh("mesh has no vertices or no triangles".into())
    );
}

#[test]
fn winding_is_turned_to_match_the_normals() {
    // Pháp tuyến hướng −Z trong khi thứ tự đỉnh cho mặt +Z (ADR 0020 QĐ-2: bộ đọc tệp sửa chiều đỉnh).
    let mut bin = quad_bin();
    bin[48..96].copy_from_slice(&floats(&[[0.0, 0.0, -1.0]; 4]));
    let part = one(DOC, &bin);
    assert_eq!(part.shape.indices, [0, 2, 1, 0, 3, 2]);
}

#[test]
fn a_loaded_part_can_be_picked() {
    let json = doc(r#"{"mesh":0}"#, r#"{"mesh":0,"translation":[-0.5,-0.5,0]}"#);
    let part = one(&json, &quad_bin());
    let shape = &part.shape;
    let mesh = Mesh::new(shape.positions.clone(), shape.indices.clone()).unwrap();
    let object = Object {
        mesh: &mesh,
        transform: part.transform.to_cols_array_2d(),
    };
    let bounds = scene_bounds(&[object]).unwrap();
    let view = Orbit::fit(bounds, (64, 64)).unwrap().view();
    // Lệch khỏi đường chéo chung của hai tam giác.
    let ray = view.ray(34.0, 33.0, (64, 64)).unwrap();
    let hit = pick(&[object], &ray).expect("tia giữa khung trúng hình vuông");
    assert_eq!((hit.object, hit.triangle), (0, 0));
    assert!(hit.point.z.abs() < 1e-6, "{}", hit.point);
}

#[test]
fn what_is_not_a_complete_glb_is_rejected() {
    let file = glb(DOC, &quad_bin());
    assert_eq!(refused(load(b"")), LoadError::NotGlb);
    assert_eq!(refused(load(DOC.as_bytes())), LoadError::NotGlb);
    for len in 0..file.len() {
        assert!(load(&file[..len]).is_err(), "cắt còn {len} byte");
    }
    // Độ dài trong đầu tệp nhỏ hơn chính đầu tệp.
    let mut short = file.clone();
    for length in 0..12u32 {
        short[8..12].copy_from_slice(&length.to_le_bytes());
        assert_eq!(refused(load(&short)), LoadError::NotGlb, "length {length}");
    }
}

#[test]
fn references_outside_the_document_are_rejected() {
    for (from, to) in [
        (r#""POSITION":0"#, r#""POSITION":9"#),
        (r#""NORMAL":1"#, r#""NORMAL":9"#),
        (r#""indices":2"#, r#""indices":9"#),
        (r#""bufferView":0"#, r#""bufferView":9"#),
        (r#""buffer":0"#, r#""buffer":9"#),
        (r#""nodes":[0]"#, r#""nodes":[9]"#),
        (r#"{"mesh":0}"#, r#"{"mesh":9}"#),
        (r#""scene":0"#, r#""scene":9"#),
    ] {
        match quad(&doc(from, to)) {
            Err(LoadError::Invalid(why)) => assert!(!why.is_empty(), "{to}"),
            result => panic!("{to}: {result:?}"),
        }
    }
}

#[test]
fn data_outside_the_binary_chunk_is_rejected() {
    for (from, to) in [
        (r#""count":4"#, r#""count":5"#),
        (r#""count":4"#, r#""count":4,"byteOffset":4"#),
        (r#""count":6"#, r#""count":7"#),
        (r#""byteOffset":96"#, r#""byteOffset":100"#),
        (r#""byteOffset":96"#, r#""byteOffset":18446744073709551615"#),
        (
            r#""count":6"#,
            r#""count":6,"byteOffset":18446744073709551615"#,
        ),
        (r#""byteLength":108"#, r#""byteLength":200"#),
        (r#""byteLength":48}"#, r#""byteLength":48,"byteStride":8}"#),
    ] {
        assert_eq!(refused(quad(&doc(from, to))), LoadError::Accessor, "{to}");
    }
    assert_eq!(refused(load(&glb(DOC, b""))), LoadError::Accessor);
}

#[test]
fn features_the_loader_does_not_read_are_refused() {
    for (from, to) in [
        (
            r#"{"byteLength":108}"#,
            r#"{"byteLength":108,"uri":"a.bin"}"#,
        ),
        (r#""indices":2"#, r#""indices":2,"mode":1"#),
        (
            r#""count":6"#,
            r#""count":6,"sparse":{"count":1,"indices":{"bufferView":2,"componentType":5123},"values":{"bufferView":0}}"#,
        ),
        (r#""componentType":5126"#, r#""componentType":5123"#),
        (r#""type":"VEC3"}"#, r#""type":"VEC2"}"#),
        (r#""componentType":5123"#, r#""componentType":5126"#),
    ] {
        match quad(&doc(from, to)) {
            Err(LoadError::Unsupported(why)) => assert!(!why.is_empty(), "{to}"),
            result => panic!("{to}: {result:?}"),
        }
    }
    let json = doc(
        r#""scene":0,"#,
        r#""scene":0,"extensionsUsed":["KHR_draco_mesh_compression"],"extensionsRequired":["KHR_draco_mesh_compression"],"#,
    );
    assert!(matches!(quad(&json), Err(LoadError::Invalid(_))));
}

#[test]
fn bad_geometry_and_bad_graphs_are_errors() {
    let mut bin = quad_bin();
    bin[106] = 200;
    let error = refused(load(&glb(DOC, &bin)));
    assert!(
        matches!(&error, LoadError::Mesh(why) if why.contains("200")),
        "{error}"
    );
    let mut bin = quad_bin();
    bin[..4].copy_from_slice(&f32::NAN.to_le_bytes());
    let error = refused(load(&glb(DOC, &bin)));
    assert!(
        matches!(&error, LoadError::Mesh(why) if why.contains("position 0")),
        "{error}"
    );
    for nodes in [
        r#"{"mesh":0,"children":[0]}"#,
        r#"{"mesh":0,"children":[1]},{"children":[0]}"#,
        r#"{"children":[1,1]},{"mesh":0}"#,
    ] {
        assert_eq!(
            refused(quad(&doc(r#"{"mesh":0}"#, nodes))),
            LoadError::NotATree,
            "{nodes}"
        );
    }
    for node in [
        r#"{"mesh":0,"matrix":[1,0,0,1, 0,1,0,0, 0,0,1,0, 0,0,0,1]}"#,
        r#"{"mesh":0,"translation":[1e39,0,0]}"#,
        r#"{"scale":[1e30,1e30,1e30],"children":[1]},{"mesh":0,"scale":[1e30,1e30,1e30]}"#,
    ] {
        assert_eq!(
            refused(quad(&doc(r#"{"mesh":0}"#, node))),
            LoadError::Transform,
            "{node}"
        );
    }
    assert_eq!(
        refused(quad(&doc(r#"{"mesh":0}"#, "{}"))),
        LoadError::NoGeometry
    );
}

#[test]
fn limits_stop_a_file_before_it_grows() {
    let file = glb(DOC, &quad_bin());
    let exact = Limits {
        file_bytes: file.len(),
        json_bytes: DOC.len().next_multiple_of(4),
        parts: 1,
        vertices: 4,
        triangles: 2,
    };
    assert!(load_with(&file, &exact).is_ok());
    for limits in [
        Limits {
            file_bytes: file.len() - 1,
            ..exact
        },
        Limits {
            json_bytes: exact.json_bytes - 1,
            ..exact
        },
        Limits { parts: 0, ..exact },
        Limits {
            vertices: 3,
            ..exact
        },
        Limits {
            triangles: 1,
            ..exact
        },
    ] {
        assert_eq!(
            refused(load_with(&file, &limits)),
            LoadError::TooLarge,
            "{limits:?}"
        );
    }
    // Hai primitive trỏ cùng dữ liệu: trần tính trên cả mô hình, không phải từng lưới.
    let primitive = r#"{"attributes":{"POSITION":0,"NORMAL":1},"indices":2}"#;
    let twice = glb(
        &doc(primitive, &format!("{primitive},{primitive}")),
        &quad_bin(),
    );
    let roomy = Limits {
        file_bytes: twice.len(),
        json_bytes: twice.len(),
        parts: 2,
        vertices: 8,
        triangles: 4,
    };
    assert_eq!(load_with(&twice, &roomy).unwrap().len(), 2);
    for limits in [
        Limits {
            vertices: 7,
            ..roomy
        },
        Limits {
            triangles: 3,
            ..roomy
        },
    ] {
        assert_eq!(
            refused(load_with(&twice, &limits)),
            LoadError::TooLarge,
            "{limits:?}"
        );
    }
}

#[test]
fn an_oversized_json_chunk_is_rejected_before_it_is_parsed() {
    let cap = Limits::DEFAULT.json_bytes;
    // Không phải JSON: `TooLarge` thay vì `Invalid` nghĩa là chưa giải mã.
    let junk = glb(&"x".repeat(cap + 1), &quad_bin());
    assert_eq!(refused(load(&junk)), LoadError::TooLarge);
    let at_cap = glb(
        &(DOC.to_owned() + &" ".repeat(cap - DOC.len())),
        &quad_bin(),
    );
    assert!(load(&at_cap).is_ok());
}

#[test]
fn no_single_byte_damage_makes_the_loader_panic() {
    let file = glb(DOC, &quad_bin());
    let mut damaged = file.clone();
    for at in 0..file.len() {
        let old = file[at];
        for new in [
            0,
            1,
            b'0',
            b'9',
            b'"',
            b'}',
            0x7f,
            0xff,
            old ^ 1,
            old ^ 0x80,
        ] {
            damaged[at] = new;
            let _ = load(&damaged);
        }
        damaged[at] = old;
    }
}
