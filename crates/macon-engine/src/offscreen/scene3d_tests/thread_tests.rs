//! Lưới 3D dùng từ nhiều luồng: nhiều `OffscreenRenderer` chung một GPU, mỗi bộ vẽ được nhiều luồng thay nhau dùng.

use std::sync::{Mutex, PoisonError};

use super::*;
use crate::graphics::scene3d::MeshStatus;

const RENDERERS: usize = 3;
const THREADS: usize = 6;
const ROUNDS: usize = 8;

/// Mỗi luồng lần lượt qua mọi bộ vẽ: tạo lưới, vẽ nó, rồi huỷ một lưới do luồng nào đó để lại. Trạng thái luôn đúng, tay cầm
/// của bộ vẽ khác luôn bị từ chối, ảnh luôn bằng ảnh chuẩn, và cuối cùng không byte lưới nào còn bị giữ.
///
/// Hạn thời gian: watchdog ở từng luồng con (`test_watchdog` chỉ trừ thời gian chờ khoá GPU của chính luồng đó); quá hạn thì
/// tiến trình dừng với tên luồng.
#[test]
fn meshes_are_created_drawn_and_destroyed_from_many_threads() {
    // Bộ vẽ, và các lưới còn sống của nó.
    let mut shared = Vec::new();
    let list = |mesh| {
        let mut list = DisplayList::new();
        list.push(scene3d(small_scene(mesh, cell_rect(), 0.4)));
        list
    };
    let (want, foreign) = {
        let _watchdog = crate::gpu::test_watchdog();
        for _ in 0..RENDERERS {
            let Some(r) = renderer(auto()) else {
                return;
            };
            shared.push(Mutex::new((r, Vec::<MeshHandle>::new())));
        }
        // Bộ vẽ thứ tư: ảnh chuẩn, và tay cầm mà ba bộ vẽ kia phải từ chối.
        let mut other = renderer(auto()).expect("bộ vẽ");
        let mesh = other.create_mesh(&cube(1.0)).unwrap();
        let want = render(&mut other, &list(mesh));
        assert!(want != render(&mut other, &DisplayList::new()));
        (want, mesh)
    };
    let work = |thread: usize| {
        let _watchdog = crate::gpu::test_watchdog();
        for round in 0..ROUNDS * RENDERERS {
            let lock = &shared[(thread + round) % RENDERERS];
            let mesh = {
                let mut held = lock.lock().unwrap_or_else(PoisonError::into_inner);
                let (r, alive) = &mut *held;
                let mesh = r.create_mesh(&cube(1.0)).unwrap();
                alive.push(mesh);
                mesh
            };
            // Giữa hai lần giữ bộ vẽ, luồng khác có thể đã huỷ lưới này.
            let mut held = lock.lock().unwrap_or_else(PoisonError::into_inner);
            let (r, alive) = &mut *held;
            if alive.contains(&mesh) {
                assert_eq!(r.mesh_status(mesh).unwrap(), MeshStatus::Ready);
                assert!(
                    render(r, &list(mesh)) == want,
                    "luồng {thread} lượt {round}"
                );
            } else {
                assert!(matches!(r.mesh_status(mesh), Err(Error::InvalidHandle(_))));
            }
            assert!(matches!(
                r.mesh_status(foreign),
                Err(Error::InvalidHandle(_))
            ));
            assert!(matches!(
                r.destroy_mesh(foreign),
                Err(Error::InvalidHandle(_))
            ));
            // Lưới cũ nhất, thường là của luồng khác.
            if !alive.is_empty() {
                let old = alive.remove(0);
                r.destroy_mesh(old).unwrap();
                assert!(matches!(r.mesh_status(old), Err(Error::InvalidHandle(_))));
                assert!(matches!(r.destroy_mesh(old), Err(Error::InvalidHandle(_))));
            }
        }
    };
    std::thread::scope(|scope| {
        for thread in 0..THREADS {
            let work = &work;
            std::thread::Builder::new()
                .name(format!("lưới 3D {thread}"))
                .spawn_scoped(scope, move || work(thread))
                .expect("luồng");
        }
    });
    let _watchdog = crate::gpu::test_watchdog();
    for lock in shared {
        let (mut r, alive) = lock.into_inner().unwrap_or_else(PoisonError::into_inner);
        assert!(alive.is_empty(), "mỗi lượt tạo một và huỷ một");
        render(&mut r, &DisplayList::new());
        assert_eq!(r.gpu.mesh_bytes(), 0);
        let diagnostics = r.resource_stats().diagnostics;
        let skipped = (diagnostics.scenes_skipped, diagnostics.mesh_draws_skipped);
        assert_eq!(skipped, (0, 0));
    }
}
