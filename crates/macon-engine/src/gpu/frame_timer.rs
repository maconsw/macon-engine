//! Đo thời gian GPU mỗi lần thử khung KHÔNG CHẶN (ADR 0017 QĐ-15), dùng cho cả cửa sổ lẫn offscreen ở
//! mức `ProfileLevel::GpuTimings`.
//!
//! Một vòng `FRAME_TIMER_SETS` bộ (query set, buffer resolve, buffer đọc về). Mỗi lần thử lấy một bộ
//! rảnh, ghi timestamp đầu/cuối của từng render pass vào đó; resolve và chép sang buffer đọc về nằm trong
//! encoder duy nhất của khung (WP-RT1 b3: một submit mỗi khung), rồi sau submit gọi `map_async`. `submit` của
//! các lần thử sau chạy callback map (không chờ), và cuối mỗi lần thử đọc những bộ đã map xong. Module này KHÔNG BAO GIỜ
//! chờ GPU và không gọi `Device::poll` (xem [`FrameTimer::harvest`]): offscreen có số cùng lần thử chỉ vì bản thân nó
//! đã chờ lúc đọc ảnh về. Cả vòng bận (GPU chậm hơn CPU nhiều khung) thì lần thử đó không được đo và pass của nó đếm vào
//! `gpu_passes_untimed`.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use super::plan::PassGroup;
use crate::profile::GpuSample;

/// Số bộ trong vòng: `desired_maximum_frame_latency` của bề mặt (2, `surface.rs`) cộng một.
pub(super) const FRAME_TIMER_SETS: usize = super::surface::FRAME_LATENCY as usize + 1;

/// Số render pass tối đa được đo mỗi lần thử (một pass chính và tối đa 15 pass viewport). Pass vượt
/// trần không được đo và được đếm.
pub(super) const MAX_TIMED_PASSES: u32 = 16;

/// Byte mỗi timestamp.
const TIMESTAMP_BYTES: u64 = 8;

const MAP_PENDING: u8 = 0;
const MAP_OK: u8 = 1;
const MAP_FAILED: u8 = 2;

/// Trạng thái một bộ của vòng.
#[derive(Debug)]
enum SetState {
    Free,
    /// Đang được lần thử `attempt` ghi; `used` pass đã nhận chỗ.
    Recording {
        attempt: u64,
        used: u32,
    },
    /// Đã submit resolve và `map_async`; `status` do callback map đặt.
    InFlight {
        attempt: u64,
        used: u32,
        status: Arc<AtomicU8>,
    },
}

struct QuerySlot {
    query_set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    readback: wgpu::Buffer,
    state: SetState,
    /// Nhóm của pass nhận cặp query thứ `i` (WP-RT1 3.7); chỉ `used` phần tử đầu có nghĩa.
    groups: [PassGroup; MAX_TIMED_PASSES as usize],
}

/// Thời gian GPU của một mẫu theo nhóm pass (WP-RT1 3.7, QĐ-12): ns và số pass đo được của mỗi nhóm, chỉ số theo
/// `PassGroup::index`. Nội bộ (Q-3: chưa công khai tới WP-BLUR). `GpuSample::ns` của cùng mẫu là tổng `ns`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GroupTimes {
    pub(crate) ns: [u64; PassGroup::COUNT],
    pub(crate) passes: [u32; PassGroup::COUNT],
}

impl GroupTimes {
    /// Tổng ns mọi nhóm, cộng bão hoà (`GpuSample::ns`).
    pub(crate) fn total_ns(&self) -> u64 {
        self.ns.iter().copied().fold(0, u64::saturating_add)
    }
}

/// Mẫu thu được trong một lần `harvest`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Harvest {
    /// Mẫu mới nhất (attempt id lớn nhất).
    pub(crate) newest: Option<GpuSample>,
    /// Thời gian theo nhóm của mẫu `newest` (mặc định khi không có mẫu).
    pub(crate) groups: GroupTimes,
    /// Mẫu cũ hơn về cùng lúc (chỉ giữ mẫu mới nhất), cộng bộ đọc lỗi. Không gồm pass không có slot
    /// để đo (vòng đầy): những pass đó đếm ở `gpu_passes_untimed`.
    pub(crate) dropped: u32,
}

/// Bộ của một lần thử đã kết thúc ghi, chờ resolve và submit (giữa [`FrameTimer::finish_recording`] và
/// [`FrameTimer::after_submit`]; bộ vẫn ở trạng thái `Recording`, không còn là bộ đang ghi).
#[must_use]
pub(crate) struct Resolved {
    index: usize,
    attempt: u64,
    used: u32,
}

/// Vị trí của lần thử đang đo lúc một lần vẽ bắt đầu ([`FrameTimer::mark`]): số pass đã nhận chỗ và số pass
/// không đo. Lần vẽ bị bỏ trước submit (vẽ lại vì atlas đầy) quay về đây ([`FrameTimer::rewind`]), để cặp query
/// của nó (chưa bao giờ được ghi) không bị resolve và pass của nó không bị đếm (WP-RT1 3.7, bất biến T-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TimerMark {
    used: u32,
    untimed: u32,
}

/// Vòng query timestamp của một bộ vẽ.
pub(crate) struct FrameTimer {
    sets: Vec<QuerySlot>,
    /// Bộ đang được lần thử hiện tại ghi.
    recording: Option<usize>,
    /// Nano giây mỗi tick của queue.
    period: f32,
    /// Pass của lần thử hiện tại không được đo.
    untimed: u32,
    /// Số cặp query của lần resolve gần nhất (chỉ test, T-2: pass của lần vẽ bị bỏ không có ở đây).
    #[cfg(test)]
    pub(crate) last_submitted: u32,
}

impl FrameTimer {
    /// `None` nếu device không có `TIMESTAMP_QUERY`.
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let queries = MAX_TIMED_PASSES * 2;
        let bytes = u64::from(queries) * TIMESTAMP_BYTES;
        #[cfg(test)]
        let queries =
            super::frame_fault::query_count(super::frame_fault::Stage::FrameTimer, device, queries);
        let sets = (0..FRAME_TIMER_SETS)
            .map(|_| QuerySlot {
                query_set: device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("frame timer"),
                    ty: wgpu::QueryType::Timestamp,
                    count: queries,
                }),
                resolve: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("frame timer resolve"),
                    size: bytes,
                    usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: false,
                }),
                readback: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("frame timer readback"),
                    size: bytes,
                    usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
                state: SetState::Free,
                groups: [PassGroup::Scene; MAX_TIMED_PASSES as usize],
            })
            .collect();
        Some(Self {
            sets,
            recording: None,
            period: queue.get_timestamp_period(),
            untimed: 0,
            #[cfg(test)]
            last_submitted: 0,
        })
    }

    /// Bắt đầu đo lần thử `attempt`: nhận một bộ rảnh. `false` nếu cả vòng đang bận (lần thử này không
    /// được đo). Bộ của lần thử trước chưa kết thúc (lần thử không submit khung nào) được trả về rảnh.
    pub(crate) fn begin(&mut self, attempt: u64) -> bool {
        self.untimed = 0;
        if let Some(index) = self.recording.take() {
            self.sets[index].state = SetState::Free;
        }
        let Some(index) = self
            .sets
            .iter()
            .position(|s| matches!(s.state, SetState::Free))
        else {
            return false;
        };
        self.sets[index].state = SetState::Recording { attempt, used: 0 };
        self.recording = Some(index);
        true
    }

    /// Chỗ ghi cho render pass kế tiếp của lần thử hiện tại (chỉ số cặp timestamp), pass thuộc nhóm `group`.
    /// `None` nếu không đo lần thử này hoặc đã hết chỗ (pass đó được đếm là không đo).
    pub(crate) fn next_pass(&mut self, group: PassGroup) -> Option<u32> {
        let Some(index) = self.recording else {
            self.untimed += 1;
            return None;
        };
        let set = &mut self.sets[index];
        match &mut set.state {
            SetState::Recording { used, .. } if *used < MAX_TIMED_PASSES => {
                set.groups[*used as usize] = group;
                *used += 1;
                Some(*used - 1)
            }
            _ => {
                self.untimed += 1;
                None
            }
        }
    }

    /// Vị trí hiện tại của lần thử (trước lần vẽ). Không có bộ đang ghi (vòng bận, hay lần thử không đo) thì
    /// số pass đã nhận chỗ là 0.
    pub(crate) fn mark(&self) -> TimerMark {
        let used = match self.recording.map(|index| &self.sets[index].state) {
            Some(SetState::Recording { used, .. }) => *used,
            _ => 0,
        };
        TimerMark {
            used,
            untimed: self.untimed,
        }
    }

    /// Quay lần thử về `mark` (lần vẽ bị bỏ, không submit). Lần thử đầu của bộ vẽ hay lần thử không đo: không
    /// đổi gì ngoài số pass không đo (RA-11).
    pub(crate) fn rewind(&mut self, mark: TimerMark) {
        self.untimed = mark.untimed;
        if let Some(index) = self.recording
            && let SetState::Recording { used, .. } = &mut self.sets[index].state
        {
            *used = (*used).min(mark.used);
        }
    }

    /// Mô tả ghi timestamp cho pass nhận chỗ `pass` (từ `next_pass`) của lần thử hiện tại.
    pub(crate) fn writes(&self, pass: u32) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        let set = &self.sets[self.recording?];
        Some(wgpu::RenderPassTimestampWrites {
            query_set: &set.query_set,
            beginning_of_pass_write_index: Some(pass * 2),
            end_of_pass_write_index: Some(pass * 2 + 1),
        })
    }

    /// Trước submit duy nhất của khung: kết thúc bộ đang ghi. Lần thử không có pass nào thì trả bộ về rảnh
    /// (`None`); có thì trả bộ cần resolve. Người gọi (`Gpu::submit_frame`, chỗ submit duy nhất, S-1) ghi lệnh
    /// resolve vào encoder của khung ([`FrameTimer::encode_resolve`]), submit, rồi gọi
    /// [`FrameTimer::after_submit`]. Gọi lại khi không còn bộ đang ghi thì `None`, không làm gì.
    pub(crate) fn finish_recording(&mut self) -> Option<Resolved> {
        let index = self.recording.take()?;
        let set = &mut self.sets[index];
        let SetState::Recording { attempt, used } = set.state else {
            set.state = SetState::Free;
            return None;
        };
        if used == 0 {
            set.state = SetState::Free;
            return None;
        }
        Some(Resolved {
            index,
            attempt,
            used,
        })
    }

    /// Ghi lệnh resolve query và chép sang buffer đọc về của bộ `resolved` vào `encoder`.
    pub(crate) fn encode_resolve(&self, resolved: &Resolved, encoder: &mut wgpu::CommandEncoder) {
        let set = &self.sets[resolved.index];
        let bytes = u64::from(resolved.used) * 2 * TIMESTAMP_BYTES;
        encoder.resolve_query_set(&set.query_set, 0..resolved.used * 2, &set.resolve, 0);
        encoder.copy_buffer_to_buffer(&set.resolve, 0, &set.readback, 0, bytes);
    }

    /// Sau khi lệnh resolve của `resolved` đã submit: `map_async` buffer đọc về (không chờ).
    pub(crate) fn after_submit(&mut self, resolved: Resolved) {
        let Resolved {
            index,
            attempt,
            used,
        } = resolved;
        #[cfg(test)]
        {
            self.last_submitted = used;
        }
        let set = &mut self.sets[index];
        let bytes = u64::from(used) * 2 * TIMESTAMP_BYTES;
        let status = Arc::new(AtomicU8::new(MAP_PENDING));
        let callback_status = status.clone();
        set.readback
            .slice(..bytes)
            .map_async(wgpu::MapMode::Read, move |result| {
                let value = if result.is_ok() { MAP_OK } else { MAP_FAILED };
                callback_status.store(value, Ordering::Release);
            });
        set.state = SetState::InFlight {
            attempt,
            used,
            status,
        };
    }

    /// Trả bộ `resolved` về rảnh mà không resolve (lần thử kết thúc mà khung không submit; phòng thủ).
    pub(crate) fn release(&mut self, resolved: Resolved) {
        self.sets[resolved.index].state = SetState::Free;
    }

    /// Lấy và đặt lại số pass của lần thử hiện tại không được đo.
    pub(crate) fn take_untimed(&mut self) -> u32 {
        std::mem::take(&mut self.untimed)
    }

    /// Số bộ đã submit mà mẫu chưa được thu.
    pub(crate) fn in_flight(&self) -> u32 {
        self.sets
            .iter()
            .map(|s| u32::from(matches!(s.state, SetState::InFlight { .. })))
            .sum()
    }

    /// Thu mẫu đã sẵn sàng: đọc các bộ đã map xong và trả chúng về rảnh. Không gọi `Device::poll`: `Queue::submit` của
    /// wgpu tự chạy callback map của những submit đã xong, còn `poll` thì panic nếu fence báo mất device (Vulkan; W-7).
    pub(crate) fn harvest(&mut self) -> Harvest {
        let mut ready = Vec::new();
        let mut failed = 0;
        for set in &mut self.sets {
            let SetState::InFlight {
                attempt,
                used,
                ref status,
            } = set.state
            else {
                continue;
            };
            match status.load(Ordering::Acquire) {
                MAP_PENDING => continue,
                MAP_OK => {
                    let bytes = u64::from(used) * 2 * TIMESTAMP_BYTES;
                    if let Ok(view) = set.readback.slice(..bytes).get_mapped_range() {
                        let groups = group_ns(&view, self.period, &set.groups[..used as usize]);
                        ready.push((
                            GpuSample {
                                attempt_id: attempt,
                                ns: groups.total_ns(),
                            },
                            groups,
                        ));
                    } else {
                        failed += 1;
                    }
                    set.readback.unmap();
                }
                _ => failed += 1,
            }
            set.state = SetState::Free;
        }
        newest_sample(ready, failed)
    }
}

/// Tổng (cuối − đầu) của từng cặp timestamp trong `data` (u64 little-endian) theo nhóm của pass (`groups[i]` là
/// nhóm của cặp `i`; cặp không có nhóm không được đếm), đổi sang ns theo từng nhóm.
fn group_ns(data: &[u8], period: f32, groups: &[PassGroup]) -> GroupTimes {
    let (pairs, _) = data.as_chunks::<16>();
    let mut ticks = [0u64; PassGroup::COUNT];
    let mut times = GroupTimes::default();
    for (pair, group) in pairs.iter().zip(groups) {
        let (begin, end) = pair.split_at(8);
        let read = |bytes: &[u8]| u64::from_le_bytes(bytes.try_into().unwrap_or([0; 8]));
        let i = group.index();
        ticks[i] = ticks[i].saturating_add(read(end).saturating_sub(read(begin)));
        times.passes[i] += 1;
    }
    for (ns, ticks) in times.ns.iter_mut().zip(ticks) {
        *ns = (ticks as f64 * f64::from(period)).round() as u64;
    }
    times
}

/// Giữ mẫu có `attempt_id` lớn nhất (cùng thời gian theo nhóm của nó); mẫu còn lại và bộ lỗi được đếm là bỏ.
fn newest_sample(ready: Vec<(GpuSample, GroupTimes)>, failed: u32) -> Harvest {
    let count = u32::try_from(ready.len()).unwrap_or(u32::MAX);
    let newest = ready.into_iter().max_by_key(|(s, _)| s.attempt_id);
    Harvest {
        newest: newest.map(|(sample, _)| sample),
        groups: newest.map(|(_, groups)| groups).unwrap_or_default(),
        dropped: failed.saturating_add(count.saturating_sub(1)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(begin: u64, end: u64) -> Vec<u8> {
        [begin.to_le_bytes(), end.to_le_bytes()].concat()
    }

    const SCENE: PassGroup = PassGroup::Scene;
    const VIEWPORT: PassGroup = PassGroup::Viewport;
    const LAYER: PassGroup = PassGroup::Layer;

    #[test]
    fn group_ns_sums_each_pass_into_its_group_and_scales_by_the_period() {
        let data = [pair(100, 160), pair(200, 210)].concat();
        let both = group_ns(&data, 1.0, &[SCENE, SCENE]);
        assert_eq!(
            (both.ns, both.passes, both.total_ns()),
            ([70, 0, 0, 0, 0], [2, 0, 0, 0, 0], 70)
        );
        assert_eq!(group_ns(&data, 2.5, &[SCENE, SCENE]).total_ns(), 175);
        let split = group_ns(&data, 2.5, &[VIEWPORT, SCENE]);
        assert_eq!(
            (split.ns, split.passes),
            ([25, 150, 0, 0, 0], [1, 1, 0, 0, 0])
        );
        // Pass lớp (WP-LAYER 3.5) có nhóm riêng, không trộn vào `Viewport`.
        let layer = group_ns(&data, 2.5, &[LAYER, VIEWPORT]);
        assert_eq!(
            (layer.ns, layer.passes),
            ([0, 25, 150, 0, 0], [0, 1, 1, 0, 0])
        );
        // Pass hiệu ứng (WP-BLUR 3.5) cũng có nhóm riêng.
        let effect = group_ns(&data, 2.5, &[PassGroup::Effect, LAYER]);
        assert_eq!(
            (effect.ns, effect.passes),
            ([0, 0, 25, 150, 0], [0, 0, 1, 1, 0])
        );
        // Timestamp lùi (driver lỗi) không làm tràn số.
        assert_eq!(group_ns(&pair(50, 10), 1.0, &[SCENE]).ns, [0, 0, 0, 0, 0]);
        // Chỉ `used` cặp có nhóm được đếm.
        assert_eq!(group_ns(&data, 1.0, &[VIEWPORT]).passes, [0, 1, 0, 0, 0]);
    }

    #[test]
    fn harvest_keeps_the_newest_sample_and_counts_the_rest() {
        let s = |attempt_id, ns| GpuSample { attempt_id, ns };
        let g = |ns: u64| GroupTimes {
            ns: [ns, 0, 0, 0, 0],
            passes: [1, 0, 0, 0, 0],
        };
        assert_eq!(newest_sample(Vec::new(), 0), Harvest::default());
        let h = newest_sample(
            vec![(s(3, 30), g(30)), (s(5, 50), g(50)), (s(4, 40), g(40))],
            1,
        );
        assert_eq!(h.newest, Some(s(5, 50)));
        assert_eq!(h.groups, g(50), "nhóm của chính mẫu mới nhất");
        assert_eq!(h.dropped, 3);
        assert_eq!(
            newest_sample(vec![(s(7, 1), g(1))], 0),
            Harvest {
                newest: Some(s(7, 1)),
                groups: g(1),
                dropped: 0
            }
        );
    }

    /// QĐ-15: đường cửa sổ không bao giờ chặn chờ GPU. Phần không phải test của các tệp trên đường vẽ cửa
    /// sổ không được gọi `wait_indefinitely` hay `PollType::Wait`. Chờ đồng bộ chỉ còn ở `offscreen.rs`
    /// (đọc ảnh về) và ở timer cũ `GpuTimer` (`timer.rs`), mà chỉ `OffscreenRenderer` tạo (xem
    /// `window_gpu_has_no_blocking_timer` ở `context.rs`). Từ WP-RT1 b2 gồm cả kế hoạch khung và pool target
    /// (3.1), và quét cả tệp tới module test cuối tệp (`crate::gpu::non_test_lines`), không dừng ở
    /// `#[cfg(test)]` đầu tiên (vd. `draw.rs` có mục chỉ test ở đầu tệp).
    ///
    /// Cũng không được gọi `Device::poll` dạng nào (W-7): fence báo mất device thì wgpu panic trong `poll`. Kho texture
    /// (`textures.rs`) có `poll`, nhưng chỉ trong lời gọi tạo hay cập nhật thiếu chỗ và trong các hàm chờ của offscreen: danh
    /// sách hàm chạm tới `poll` phải đúng bằng danh sách dưới đây, nên đầu khung và lượt phát không có mặt (issue #266).
    #[test]
    fn window_path_sources_never_wait_for_the_gpu() {
        for (name, source) in [
            ("frame_timer.rs", include_str!("frame_timer.rs")),
            ("surface.rs", include_str!("surface.rs")),
            ("unpremultiply.rs", include_str!("unpremultiply.rs")),
            ("draw.rs", include_str!("draw.rs")),
            ("context.rs", include_str!("context.rs")),
            ("frame.rs", include_str!("frame.rs")),
            ("plan.rs", include_str!("plan.rs")),
            ("targets.rs", include_str!("targets.rs")),
            ("targets/book.rs", include_str!("targets/book.rs")),
            ("service.rs", include_str!("service.rs")),
        ] {
            let code = crate::gpu::non_test_lines(source);
            assert!(code.len() > 20, "{name}: phần mã không test quá ngắn");
            let forbidden = [
                "wait_indefinitely",
                concat!("PollType::", "Wait"),
                ".poll(",
                "poll_progress(",
                "reclaim_textures()",
                "collect_legacy_timer()",
            ];
            for word in forbidden {
                assert!(
                    !code.iter().any(|line| {
                        let line = line.trim_start();
                        !line.starts_with("//") && line.contains(word)
                    }),
                    "{name} gọi {word} trên đường cửa sổ"
                );
            }
            // `Gpu::reclaim_textures` là chỗ gọi duy nhất, và không tệp nào ở đây gọi nó.
            let reclaims = code.iter().filter(|l| l.contains("textures.reclaim("));
            let expected = usize::from(name == "context.rs");
            assert_eq!(reclaims.count(), expected, "{name}: số chỗ gọi reclaim");
            // Tương tự với `Gpu::collect_legacy_timer` của timer cũ (issue #250): nó chờ qua `wait_submitted`.
            let waits = code.iter().filter(|l| l.contains("wait_submitted("));
            assert_eq!(waits.count(), expected, "{name}: số chỗ chờ GPU không hạn");
        }
        // Ngoại lệ duy nhất của đường cửa sổ: hẹn bảo trì của pool target (Q-P16) hỏi một lần, không chờ, qua `poll_checked`.
        let progress = crate::gpu::non_test_lines(include_str!("targets/progress.rs")).join("\n");
        let (before, maintain) = progress
            .split_once("fn maintain_idle(")
            .expect("hàm bảo trì");
        for word in ["poll_checked(", ".poll(", "PollType::"] {
            assert!(!before.contains(word), "progress.rs gọi {word} ngoài hẹn");
        }
        assert_eq!(maintain.matches("poll_checked(").count(), 1);
        assert_eq!(maintain.matches("PollType::").count(), 1);
        assert!(maintain.contains("PollType::Poll)"), "bảo trì chờ GPU");
        let polling = functions_with(
            include_str!("textures.rs"),
            &[
                ".poll(",
                "poll_checked(",
                "poll_progress(",
                "wait_idle(",
                "wait_gpu(",
                "make_room_for_upload(",
                "reclaim(",
            ],
        );
        let allowed = [
            "create",
            "hit", // Lỗi tiêm của test.
            "make_room_for_upload",
            "poll_checked",
            "poll_progress",
            "reclaim",
            "try_create",
            "update",
            "wait_gpu",
            "wait_idle",
            "wait_submitted",
        ];
        assert_eq!(polling, allowed, "textures.rs: hàm chạm tới Device::poll");
        // Các kho đòi byte của nhau: cũng chỉ trong lời gọi tạo, và `reclaim_textures` của offscreen.
        let across = [
            "wait_gpu(",
            "wait_for_stores(",
            "reclaim_for(",
            "reclaim_for_texture(",
        ];
        assert_eq!(
            functions_with(include_str!("context.rs"), &across),
            [
                "create_texture",
                "create_texture_blocking",
                "reclaim_textures"
            ],
            "context.rs: hàm có thể chờ GPU"
        );
        let direct = [
            ".poll(",
            "poll_checked(",
            "poll_progress(",
            "poll_stores(",
            "wait_idle(",
            "make_room(",
            "make_room_for_upload(",
        ];
        let words = [&across[..], &direct[..]].concat();
        assert_eq!(
            functions_with(include_str!("reclaim.rs"), &words),
            [
                "poll_stores",
                "reclaim_for",
                "reclaim_for_texture",
                "wait_for_stores"
            ],
            "reclaim.rs: hàm có thể chạm tới Device::poll"
        );
        assert_eq!(
            functions_with(include_str!("quads.rs"), &words),
            [
                "create",
                "create_quads",
                "make_room",
                "poll_progress",
                "reclaim_for",
                "set_edges",
                "set_quad_edges",
                "upload"
            ],
            "quads.rs: hàm có thể chạm tới Device::poll"
        );
        assert_eq!(
            functions_with(include_str!("meshes.rs"), &words),
            ["create", "create_mesh", "poll_progress", "try_create"],
            "meshes.rs: hàm có thể chạm tới Device::poll"
        );
    }

    /// Tên các hàm (không phải test) của `source` có một dòng mã chứa một trong `words`.
    fn functions_with(source: &'static str, words: &[&str]) -> Vec<&'static str> {
        let mut found = std::collections::BTreeSet::new();
        let mut function = "";
        for line in crate::gpu::non_test_lines(source) {
            let line = line.trim_start();
            if line.starts_with("//") {
                continue;
            }
            if let Some((_, rest)) = line.split_once("fn ")
                && line.ends_with(['(', '{', ')', ',', '>'])
                && !line.starts_with("let ")
            {
                function = rest.split(['(', '<']).next().unwrap_or_default();
            } else if words.iter().any(|word| line.contains(word)) {
                found.insert(function);
            }
        }
        found.into_iter().collect()
    }
}
