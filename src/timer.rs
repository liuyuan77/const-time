// ============================================================
// timer.rs
// ============================================================

//! 两级定时调度器：墙钟定远期先后，单调时钟管近期精度
//!
//! 与 [`crate::Stopwatch`]（无时钟源的纯累计器）不同，本模块面向「集结多个定时任务，
//! 每次只处理最先到期的那一个」的场景，需要 `std` feature（一级计时依赖 `std::time::Instant`）。
//!
//! 设计要点：
//!
//! - **墙钟定先后**：所有任务以墙钟绝对毫秒为目标时刻，谁先到由墙钟目标决定；
//! - **两级分工**：剩余超过 [`NEAR_WINDOW_MS`] 的任务留在墙钟层（L2）；进入近端窗口后
//!   折算为单调时钟到期点，移入单调层（L1），此后倒计时不受校时影响；
//! - **触发前复核**：从 L2 降级的绝对任务在触发时再核一次墙钟，若校时回拨导致目标
//!   尚未到达，则退回 L2 重算，绝不提前触发；
//! - **L1 三档**：休眠步长只取 [`L1_TIERS`] 对应的 `2^16`(65.5 s)、`2^20`(17.5 min)、
//!   `2^24`(4.66 h) 三档，按「剩余减半后落档」选取：取不超过 `gap >> 1` 的最大档位，
//!   半程落不进任何档位时直接睡满 `gap`。全程无整数除法，只有比较与移位；
//! - **视界重建**：`2^24 = 4.66 h` 既是最高休眠档，也是 L2→L1 迁移与合批的节拍；
//!   [`NEAR_WINDOW_MS`] = `2^26` = `4 × 2^24`，即每 4 个视界周期滚动覆盖整个 L1 门槛；
//! - **分钟心跳合一**：`2^16 = 65.536 s` 约等于 1 min，与固定 60 s 巡检同频，
//!   因此不再设 4 / 8 / 12 等亚分钟档；亚秒级短等待交由 [`crate::Sleep`] 本地完成；
//! - **一个计划点一个粒度要求**：每个任务可声明自己的粒度档位，向下对齐到 [`L1_TIERS`]，
//!   取全表最细者；未声明时按剩余自适应落档；
//! - **档位倒计时**：[`pow2_floor`] 与 [`Timer::countdown_ms`] 把剩余时间向下量化为
//!   `2^n` 连续刻度，休眠步长始终不超过该读数，越临近到期跳变越密，且永不虚报大于真实剩余。
//!
//! 公开签名中不出现任何 `std` 类型；`std::time::Instant`、`std::time::Duration` 与
//! `std::thread::sleep` 仅停留在本模块及 [`crate::Sleep`] 内部。

use crate::{pow2_floor, DateTime, Duration, Sleep, Timezone, UtcDateTime};

/// L1 休眠档位表（指数，`2^t` 毫秒）：65.5 s / 17.5 min / 4.66 h
///
/// 只有这三档会进入调度器的休眠计算；更细的短等待请用 [`Sleep`] 本地完成。
pub const L1_TIERS: [u8; 3] = [16, 20, 24];
/// 最细休眠档：`2^16 = 65_536 ms`（约 65.5 s，即分钟心跳）
pub const MIN_TIER: u8 = L1_TIERS[0];
/// 最粗休眠档：`2^24 = 16_777_216 ms`（约 4.66 h，视界重建节拍）
pub const MAX_TIER: u8 = L1_TIERS[2];

const MIN_WAIT_MS: i64 = 1 << MIN_TIER;  // 65536 ms
const MAX_WAIT_MS: i64 = 1 << MAX_TIER;  // 16777216 ms
/// 两级调度的分界阈值：剩余不超过本值的任务进入单调时钟层（毫秒）
///
/// 取 `2^26 = 67_108_864 ms`（约 18.61 小时），恰好是最高档 `2^24` 的 4 倍：
/// L2→L1 迁移每次只搬未来一个 4.66 h 窗口的批次，4 次滚动覆盖整个近端窗口。
pub const NEAR_WINDOW_MS: i64 = 1 << 26;

/// 一个已到期的定时任务
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TimerEvent {
    /// 登记任务时传入的标识
    pub id: i64,
    /// 任务的墙钟目标时刻（与 [`UtcDateTime::now`] 同一 UTC 内部毫秒基线，
    /// 即相对 2000-03-01 00:00:00 UTC 的毫秒数，非 Unix 时间戳）
    pub deadline_ms: i64,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct WallTask {
    id: i64,
    deadline_ms: i64,
    tier: Option<u8>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct MonoTimer {
    id: i64,
    due_mono_ms: i64,
    wall_target_ms: i64,
    tier: Option<u8>,
}

/// 把计划点声明的档位向下对齐到 [`L1_TIERS`] 中最接近的档位
///
/// 保证不会比调用方要求的粒度更粗；小于 [`MIN_TIER`] 一律取 [`MIN_TIER`]。
const fn clamp_tier(t: u8) -> u8 {
    if t >= L1_TIERS[2] { L1_TIERS[2] }
    else if t >= L1_TIERS[1] { L1_TIERS[1] }
    else { L1_TIERS[0] }
}

/// 两级定时调度器
///
/// `CAP` 是**每一层**的槽位上限，两层合计最多 `2 * CAP` 个任务；
/// 使用固定容量数组，无需 `alloc`，零第三方依赖。
///
/// ```
/// use const_time::{Duration, Timer};
///
/// let mut timer: Timer<4> = Timer::new();
/// assert!(timer.add_after(1, Duration::from_millis(30)));
/// // 实际运行可用 tick() 阻塞等待并取出到期任务：
/// // if let Some(ev) = timer.tick() { /* 处理 ev.id */ }
/// ```
#[derive(Clone, Debug)]
pub struct Timer<const CAP: usize> {
    wall: [Option<WallTask>; CAP],
    mono: [Option<MonoTimer>; CAP],
    anchor: Option<std::time::Instant>,
}

impl<const CAP: usize> Default for Timer<CAP> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const CAP: usize> Timer<CAP> {
    /// 创建空调度器
    pub const fn new() -> Self {
        Self {
            wall: [None; CAP],
            mono: [None; CAP],
            anchor: None,
        }
    }

    /// 登记一个以墙钟绝对毫秒为目标的任务；本层槽位已满时返回 `false`
    ///
    /// `deadline_ms` 必须与 [`UtcDateTime::now`] 同一基线（相对 2000-03-01 00:00:00 UTC
    /// 的毫秒数）；跨时区日期建议改用 [`Self::add_datetime`] 自动换算，避免固定偏移误差。
    pub fn add(&mut self, id: i64, deadline_ms: i64) -> bool {
        self.add_with_tier(id, deadline_ms, None)
    }

    /// 同 [`Self::add`]，但为该计划点指定粒度档位 `tier`（`2^tier` ms 步长上限）
    ///
    /// `tier` 向下对齐到 [`L1_TIERS`]：例如分钟级心跳取 `MIN_TIER`（65.5 s），
    /// 中程复查取 `20`（17.5 min），视界级取 `MAX_TIER`（4.66 h）；
    /// 需要亚秒级等待请改用 [`Sleep`]，不要在此传小于 `MIN_TIER` 的值。
    /// 传 `None` 表示按剩余距离自适应，与 [`Self::add`] 行为一致。
    pub fn add_with_tier(&mut self, id: i64, deadline_ms: i64, tier: Option<u8>) -> bool {
        let now_wall = UtcDateTime::now().as_duration().as_millis();
        self.ensure_anchor();
        self.add_with_tier_at(id, deadline_ms, now_wall, self.mono_now(), tier)
    }

    /// 登记一个指定时区的日期时间目标，内部自动换算到 UTC 基线
    ///
    /// 推荐用本方法登记绝对日期，避免不同 [`DateTime`] 时区基线的毫秒读数相差固定偏移。
    pub fn add_datetime<const OFFSET_MS: i64>(
        &mut self,
        id: i64,
        when: DateTime<OFFSET_MS>,
    ) -> bool {
        self.add_datetime_with_tier(id, when, None)
    }

    /// 同 [`Self::add_datetime`]，但为该计划点指定粒度档位
    pub fn add_datetime_with_tier<const OFFSET_MS: i64>(
        &mut self,
        id: i64,
        when: DateTime<OFFSET_MS>,
        tier: Option<u8>,
    ) -> bool {
        let deadline_ms = when.to_timezone::<{ Timezone::UTC }>().as_duration().as_millis();
        self.add_with_tier(id, deadline_ms, tier)
    }

    /// 登记一个相对时长的任务，按当前墙钟折算为绝对目标后入队
    pub fn add_after(&mut self, id: i64, delay: Duration) -> bool {
        self.add_after_with_tier(id, delay, None)
    }

    /// 同 [`Self::add_after`]，但为该计划点指定粒度档位
    pub fn add_after_with_tier(&mut self, id: i64, delay: Duration, tier: Option<u8>) -> bool {
        let now_wall = UtcDateTime::now().as_duration().as_millis();
        let deadline_ms = now_wall.saturating_add(delay.as_millis());
        self.ensure_anchor();
        self.add_with_tier_at(id, deadline_ms, now_wall, self.mono_now(), tier)
    }

    fn add_with_tier_at(
        &mut self,
        id: i64,
        deadline_ms: i64,
        now_wall: i64,
        now_mono: i64,
        tier: Option<u8>,
    ) -> bool {
        let tier = tier.map(clamp_tier);
        let remaining = deadline_ms.saturating_sub(now_wall);
        if remaining <= NEAR_WINDOW_MS {
            let entry = MonoTimer {
                id,
                due_mono_ms: now_mono.saturating_add(remaining.max(0)),
                wall_target_ms: deadline_ms,
                tier,
            };
            self.insert_mono(entry)
        } else {
            self.insert_wall(WallTask { id, deadline_ms, tier })
        }
    }

    /// 取消指定标识的任务，存在并移除时返回 `true`
    pub fn remove(&mut self, id: i64) -> bool {
        for slot in self.wall.iter_mut() {
            if matches!(*slot, Some(t) if t.id == id) {
                *slot = None;
                return true;
            }
        }
        for slot in self.mono.iter_mut() {
            if matches!(*slot, Some(t) if t.id == id) {
                *slot = None;
                return true;
            }
        }
        false
    }

    /// 任务总数（两层合计）
    pub const fn len(&self) -> usize {
        let mut n = 0;
        let mut i = 0;
        while i < CAP {
            if self.wall[i].is_some() {
                n += 1;
            }
            if self.mono[i].is_some() {
                n += 1;
            }
            i += 1;
        }
        n
    }

    /// 队列是否为空
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 非阻塞检查：仅取出当前已到期的第一位任务（若有多个到期，按墙钟目标最早者）
    pub fn poll(&mut self) -> Option<TimerEvent> {
        let (now_wall, now_mono) = self.clocks();
        self.poll_with(now_wall, now_mono)
    }

    /// 以注入的一对时钟读数做确定性检查，便于测试或接入自定义时钟源
    ///
    /// `now_wall_ms` 为墙钟 UTC 毫秒，`now_mono_ms` 为距内部单调锚点的毫秒数。
    pub fn poll_with(&mut self, now_wall_ms: i64, now_mono_ms: i64) -> Option<TimerEvent> {
        // 1. L2 -> L1 降级：剩余进入近端窗口的任务切到单调层
        let mut i = 0;
        while i < CAP {
            if let Some(task) = self.wall[i] {
                let remaining = task.deadline_ms.saturating_sub(now_wall_ms);
                if remaining <= NEAR_WINDOW_MS {
                    let entry = MonoTimer {
                        id: task.id,
                        due_mono_ms: now_mono_ms.saturating_add(remaining.max(0)),
                        wall_target_ms: task.deadline_ms,
                        tier: task.tier,
                    };
                    if self.insert_mono(entry) {
                        self.wall[i] = None;
                    }
                }
            }
            i += 1;
        }

        // 2. L1 到点判定 + 墙钟复核；每次只消费墙钟目标最早的一个任务
        let mut due: Option<(usize, TimerEvent)> = None;
        i = 0;
        while i < CAP {
            if let Some(t) = self.mono[i] {
                if t.due_mono_ms <= now_mono_ms {
                    if now_wall_ms >= t.wall_target_ms {
                        let ev = TimerEvent { id: t.id, deadline_ms: t.wall_target_ms };
                        if due.map_or(true, |(_, prev)| ev.deadline_ms < prev.deadline_ms) {
                            due = Some((i, ev));
                        }
                    } else if self.insert_wall(WallTask {
                        id: t.id,
                        deadline_ms: t.wall_target_ms,
                        tier: t.tier,
                    }) {
                        // 墙钟回拨：绝对目标尚未到达，退回 L2 重算
                        self.mono[i] = None;
                    }
                }
            }
            i += 1;
        }
        if let Some((idx, ev)) = due {
            self.mono[idx] = None;
            return Some(ev);
        }
        None
    }

    /// 按「剩余距离一半」给出建议休眠毫秒数；队列为空时返回 `None`
    pub fn next_wait_ms(&self) -> Option<i64> {
        let now_wall = UtcDateTime::now().as_duration().as_millis();
        self.next_wait_ms_with(now_wall, self.mono_now())
    }

    /// 以注入的时钟读数给出建议休眠毫秒数
    ///
    /// 规则：逐计划点按剩余毫秒 `gap` 在 [`L1_TIERS`] 上「半程落档」——
    /// 找不超过 `gap >> 1` 的最大 `2^t`；半程落不进任何档位时直接取 `gap`。
    /// 若该计划点声明了粒度档位，则改用 `2^clamp_tier(tier)`；最后对全表取 `min`
    /// 并钳制到不超过各自 `gap`。无整数除法，不睡过头。
    pub fn next_wait_ms_with(&self, now_wall_ms: i64, now_mono_ms: i64) -> Option<i64> {
        let mut best = i64::MAX;
        let mut i = 0;
        while i < CAP {
            if let Some(t) = self.mono[i] {
                let gap = t.due_mono_ms.saturating_sub(now_mono_ms);
                if gap > 0 {
                    best = best.min(half_pow2_wait(gap, t.tier));
                }
            }
            if let Some(t) = self.wall[i] {
                let gap = t.deadline_ms.saturating_sub(now_wall_ms);
                if gap > 0 {
                    best = best.min(half_pow2_wait(gap, t.tier));
                }
            }
            i += 1;
        }
        if best == i64::MAX { None } else { Some(best) }
    }

    /// 队首任务的 2 的幂档位倒计时（毫秒）；空队列返回 `None`
    ///
    /// 取最早到期任务的真实剩余毫秒 `gap`，向下量化到 `pow2_floor(gap)`；
    /// 若该计划点声明了粒度档位，读数最多到 `2^(tier+1)`，与休眠步长保持「显示一档、走半档」。
    /// 读数永不虚报大于真实剩余，终点精确归零。
    pub fn countdown_ms(&self) -> Option<i64> {
        let now_wall = UtcDateTime::now().as_duration().as_millis();
        self.countdown_ms_with(now_wall, self.mono_now())
    }

    /// 以注入的时钟读数给出队首任务的 2 的幂档位倒计时（毫秒）
    pub fn countdown_ms_with(&self, now_wall_ms: i64, now_mono_ms: i64) -> Option<i64> {
        self.earliest_with(now_wall_ms, now_mono_ms, false)
            .map(|(gap, tier)| countdown_for(gap, tier))
    }

    /// 两层任务中最早到期的 `(剩余毫秒, 粒度档位)`；`positive_only` 为真时忽略已到期任务
    fn earliest_with(
        &self,
        now_wall_ms: i64,
        now_mono_ms: i64,
        positive_only: bool,
    ) -> Option<(i64, Option<u8>)> {
        let mut best = i64::MAX;
        let mut best_tier = None;
        let mut i = 0;
        while i < CAP {
            if let Some(t) = self.mono[i] {
                let gap = t.due_mono_ms.saturating_sub(now_mono_ms);
                if (gap > 0 || !positive_only) && gap < best {
                    best = gap.max(0);
                    best_tier = t.tier;
                }
            }
            if let Some(t) = self.wall[i] {
                let gap = t.deadline_ms.saturating_sub(now_wall_ms);
                if (gap > 0 || !positive_only) && gap < best {
                    best = gap.max(0);
                    best_tier = t.tier;
                }
            }
            i += 1;
        }
        if best == i64::MAX { None } else { Some((best, best_tier)) }
    }

    /// 阻塞等待下一个到期任务：反复「按建议时长休眠 → 复查」直到取出第一位；
    /// 队列为空时立即返回 `None`。休眠复用本地 [`Sleep`]，超长等待自动分段。
    pub fn tick(&mut self) -> Option<TimerEvent> {
        loop {
            if let Some(ev) = self.poll() {
                return Some(ev);
            }
            match self.next_wait_ms() {
                Some(wait) => Sleep::from_millis(wait).wait(),
                None => return None,
            }
        }
    }

    fn ensure_anchor(&mut self) {
        if self.anchor.is_none() {
            self.anchor = Some(std::time::Instant::now());
        }
    }

    fn mono_now(&self) -> i64 {
        match self.anchor {
            Some(a) => i64::try_from(a.elapsed().as_millis()).unwrap_or(i64::MAX),
            None => 0,
        }
    }

    fn clocks(&mut self) -> (i64, i64) {
        let now_wall = UtcDateTime::now().as_duration().as_millis();
        self.ensure_anchor();
        (now_wall, self.mono_now())
    }

    fn insert_wall(&mut self, task: WallTask) -> bool {
        if let Some(slot) = self.wall.iter_mut().find(|s| s.is_none()) {
            *slot = Some(task);
            true
        } else {
            false
        }
    }

    fn insert_mono(&mut self, task: MonoTimer) -> bool {
        if let Some(slot) = self.mono.iter_mut().find(|s| s.is_none()) {
            *slot = Some(task);
            true
        } else {
            false
        }
    }
}

/// 按 [`L1_TIERS`] 半程落档给出休眠毫秒数
///
/// 自适应（`tier = None`）时：取不超过 `gap >> 1` 的最大 `2^t`（`t ∈ L1_TIERS`），
/// 半程落不进任何档位则直接取 `gap`；显式 `tier` 时取 `2^clamp_tier(tier)`。
/// 最终一律钳制到 `<= gap`，绝不睡过头。
const fn half_pow2_wait(gap: i64, tier: Option<u8>) -> i64 {
    if gap <= 0 {
        return 0;
    }
    let mut step = match tier {
        Some(t) => 1i64 << clamp_tier(t),
        None => {
            let half = gap >> 1;
            let tier = adaptive_tier(half);
            if tier == 0 { gap } else { 1i64 << tier }
        }
    };
    if step > gap { step = gap; }
    step
}

/// 找不超过 `half` 的最大 L1 档位指数；落不进任何档位返回 `0`
const fn adaptive_tier(half: i64) -> u8 {
    if half >= MAX_WAIT_MS { return L1_TIERS[2]; }
    if half >= 1i64 << L1_TIERS[1] { return L1_TIERS[1]; }
    if half >= MIN_WAIT_MS { return L1_TIERS[0]; }
    0
}

/// 队首档位倒计时：默认 `pow2_floor(gap)`，有粒度档位时额外封顶 `2^(tier+1)`，
/// 并至少不小于实际休眠步长，保证读数始终落在 `[休眠步长, 真实剩余]` 内
const fn countdown_for(gap: i64, tier: Option<u8>) -> i64 {
    let q = pow2_floor(gap);
    let mut shown = match tier {
        Some(t) => {
            let cap = 1i64 << (clamp_tier(t) as i32 + 1);
            if q > cap { cap } else { q }
        }
        None => q,
    };
    let wait = half_pow2_wait(gap, tier);
    if shown < wait { shown = wait; }
    shown
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;

    /// 注入时钟且使用默认自适应档位的测试入口
    fn add_with<const CAP: usize>(
        timer: &mut Timer<CAP>,
        id: i64,
        deadline_ms: i64,
        now_wall: i64,
        now_mono: i64,
    ) -> bool {
        timer.add_with_tier_at(id, deadline_ms, now_wall, now_mono, None)
    }

    #[test]
    fn empty_timer_has_no_event_or_wait() {
        let mut t: Timer<4> = Timer::new();
        assert!(t.is_empty());
        assert_eq!(t.len(), 0);
        assert_eq!(t.poll_with(1000, 0), None);
        assert_eq!(t.next_wait_ms_with(1000, 0), None);
    }

    #[test]
    fn far_deadline_stays_in_wall_layer() {
        let mut t: Timer<4> = Timer::new();
        assert!(add_with(&mut t,7, NEAR_WINDOW_MS + 1, 0, 0));
        assert_eq!(t.wall[0], Some(WallTask { id: 7, deadline_ms: NEAR_WINDOW_MS + 1, tier: None }));
        assert!(t.mono.iter().all(|s| s.is_none()));
        assert_eq!(t.next_wait_ms_with(0, 0), Some(MAX_WAIT_MS));
    }

    #[test]
    fn near_deadline_goes_directly_to_mono_layer() {
        let mut t: Timer<4> = Timer::new();
        assert!(add_with(&mut t,1, 60_000, 1_000, 50));
        assert!(t.wall.iter().all(|s| s.is_none()));
        assert_eq!(t.mono[0], Some(MonoTimer {
            id: 1,
            due_mono_ms: 50 + 59_000,
            wall_target_ms: 60_000,
            tier: None,
        }));
    }

    #[test]
    fn wall_task_downgrades_at_near_window_boundary() {
        let mut t: Timer<4> = Timer::new();
        assert!(add_with(&mut t,9, 10 * NEAR_WINDOW_MS, 0, 0));
        // 剩余仍超过近端窗口：留在墙钟层
        assert_eq!(t.next_wait_ms_with(9 * NEAR_WINDOW_MS - 1, 100), Some(MAX_WAIT_MS));
        assert_eq!(t.poll_with(9 * NEAR_WINDOW_MS - 1, 100), None);
        assert_eq!(t.wall[0].unwrap().id, 9);
        // 剩余进入近端窗口：降级到单调层
        assert_eq!(t.poll_with(9 * NEAR_WINDOW_MS + 1, 100), None);
        assert!(t.wall.iter().all(|s| s.is_none()));
        assert_eq!(t.mono[0].unwrap().id, 9);
        assert_eq!(t.mono[0].unwrap().due_mono_ms, 100 + NEAR_WINDOW_MS - 1);
    }

    #[test]
    fn only_earliest_due_fires_first() {
        let mut t: Timer<4> = Timer::new();
        assert!(add_with(&mut t,30, 30_000, 0, 0));
        assert!(add_with(&mut t,10, 10_000, 0, 0));
        assert!(add_with(&mut t,20, 20_000, 0, 0));
        assert_eq!(t.poll_with(5_000, 5_000), None);
        assert_eq!(t.poll_with(35_000, 35_000), Some(TimerEvent { id: 10, deadline_ms: 10_000 }));
        assert_eq!(t.poll_with(35_000, 35_000), Some(TimerEvent { id: 20, deadline_ms: 20_000 }));
        assert_eq!(t.poll_with(35_000, 35_000), Some(TimerEvent { id: 30, deadline_ms: 30_000 }));
        assert_eq!(t.poll_with(35_000, 35_000), None);
        assert!(t.is_empty());
    }

    #[test]
    fn mono_due_but_wall_rolled_back_returns_to_wall() {
        let mut t: Timer<4> = Timer::new();
        assert!(add_with(&mut t,5, 60_000, 0, 0));
        // 单调钟已到点，但墙钟被回拨到目标之前：不得提前触发，退回 L2
        assert_eq!(t.poll_with(59_999, 60_000), None);
        assert!(t.mono.iter().all(|s| s.is_none()));
        assert_eq!(t.wall[0], Some(WallTask { id: 5, deadline_ms: 60_000, tier: None }));
        // 墙钟真实到达后再次降级并触发
        assert_eq!(t.poll_with(60_000, 60_001), Some(TimerEvent { id: 5, deadline_ms: 60_000 }));
    }

    #[test]
    fn l1_half_tier_wait_and_clamps() {
        let mut t: Timer<4> = Timer::new();
        assert!(add_with(&mut t,1, 3_000_000, 0, 0));
        assert_eq!(t.next_wait_ms_with(0, 0), Some(1 << 20));      // 半程 1.5M -> 20 档
        assert_eq!(t.next_wait_ms_with(2_000_000, 2_000_000), Some(MIN_WAIT_MS)); // 半程 500k -> 16 档
        assert_eq!(t.next_wait_ms_with(2_900_000, 2_900_000), Some(100_000)); // 半程 50k 落不进 -> 等剩余
        assert_eq!(t.next_wait_ms_with(2_990_000, 2_990_000), Some(10_000));
        assert_eq!(t.next_wait_ms_with(2_999_999, 2_999_999), Some(1));
        assert_eq!(t.next_wait_ms_with(3_000_000, 3_000_000), None);
    }

    #[test]
    fn l1_wait_uses_only_three_tiers() {
        let allowed = [MIN_WAIT_MS, 1 << 20, MAX_WAIT_MS];
        let check = |gap: i64| {
            let w = half_pow2_wait(gap, None);
            assert!(w > 0 && w <= gap, "gap={gap} wait={w}");
            assert!(w <= MAX_WAIT_MS, "gap={gap} wait={w}");
            if w != gap {
                assert!(allowed.contains(&w), "gap={gap} wait={w}");
                assert!(w <= (gap >> 1).max(1), "gap={gap} wait={w}");
            }
        };
        for gap in 1..=200_000 {
            check(gap);
        }
        for gap in [
            2_097_151, 2_097_152, 3_000_000,
            (MAX_WAIT_MS << 1) - 1, MAX_WAIT_MS << 1, NEAR_WINDOW_MS,
        ] {
            check(gap);
        }
        assert_eq!(half_pow2_wait(100_000, None), 100_000);          // 半程 < 2^16 -> 直接等
        assert_eq!(half_pow2_wait(131_072, None), MIN_WAIT_MS);      // 半程 = 2^16 -> 16 档
        assert_eq!(half_pow2_wait(2_097_152, None), 1 << 20);        // 半程 = 2^20 -> 20 档
        assert_eq!(half_pow2_wait(1 << 25, None), MAX_WAIT_MS);      // 半程 = 2^24 -> 24 档
    }

    #[test]
    fn thresholds_align_on_pow2_ladder() {
        assert_eq!(L1_TIERS, [16, 20, 24]);
        assert_eq!(MIN_TIER, 16);
        assert_eq!(MAX_TIER, 24);
        assert_eq!(MIN_WAIT_MS.count_ones(), 1);
        assert_eq!(MAX_WAIT_MS.count_ones(), 1);
        assert_eq!(NEAR_WINDOW_MS.count_ones(), 1);
        assert!(MIN_WAIT_MS < MAX_WAIT_MS && MAX_WAIT_MS < NEAR_WINDOW_MS);
        assert_eq!(NEAR_WINDOW_MS, 1 << 26);
        assert_eq!(NEAR_WINDOW_MS, 4 * MAX_WAIT_MS); // 4 个视界周期滚动覆盖 L1 门槛
        assert!(NEAR_WINDOW_MS <= 86_400_000); // 不超过一天

        let mut t: Timer<4> = Timer::new();
        assert!(add_with(&mut t,1, NEAR_WINDOW_MS, 0, 0));     // 边界本身进单调层
        assert!(add_with(&mut t,2, NEAR_WINDOW_MS + 1, 0, 0)); // 越界 1 ms 进墙钟层
        assert_eq!(t.mono[0].unwrap().id, 1);
        assert_eq!(t.wall[0].unwrap().id, 2);
        assert_eq!(t.next_wait_ms_with(0, 0), Some(MAX_WAIT_MS));
    }

    #[test]
    fn countdown_ms_with_never_undershoots_wait() {
        let mut t: Timer<4> = Timer::new();
        assert_eq!(t.countdown_ms_with(0, 0), None);
        assert!(add_with(&mut t,1, 100_000, 0, 0));
        // 短等待半程落不进 L1 档位，读数显示真实剩余，不小于实际休眠
        assert_eq!(t.countdown_ms_with(0, 0), Some(100_000));
        assert_eq!(t.countdown_ms_with(0, 34_464), Some(65_536)); // 剩余 65_536
        assert_eq!(t.countdown_ms_with(0, 34_465), Some(65_535)); // 剩余 65_535
        assert_eq!(t.countdown_ms_with(0, 93_184), Some(6_816));  // 剩余 6_816
        assert_eq!(t.countdown_ms_with(0, 99_992), Some(8));      // 剩余 8
        assert_eq!(t.countdown_ms_with(0, 100_000), Some(0));     // 到点归零

        // 大剩余仍走 pow2_floor 连续刻度，读数大于休眠档
        let mut t2: Timer<4> = Timer::new();
        assert!(add_with(&mut t2,1, 3_000_000, 0, 0));
        assert_eq!(t2.countdown_ms_with(0, 0), Some(2_097_152)); // pow2_floor(3M)
        assert_eq!(t2.next_wait_ms_with(0, 0), Some(1 << 20));   // 20 档
    }

    #[test]
    fn countdown_and_wait_share_one_ladder() {
        let mut t: Timer<4> = Timer::new();
        assert!(add_with(&mut t,1, NEAR_WINDOW_MS * 2, 0, 0));
        for now in [0, 1_000_000, 10_000_000, 100_000_000, NEAR_WINDOW_MS * 2 - 10_000] {
            let gap = NEAR_WINDOW_MS * 2 - now;
            assert_eq!(t.countdown_ms_with(now, now), Some(countdown_for(gap, None)));
            let wait = t.next_wait_ms_with(now, now).unwrap();
            assert_eq!(wait, half_pow2_wait(gap, None));
            assert!(wait <= t.countdown_ms_with(now, now).unwrap(), "休眠不超过显示档");
            assert!(t.countdown_ms_with(now, now).unwrap() <= gap, "读数不虚报");
        }
    }

    #[test]
    fn countdown_picks_earliest_across_both_layers() {
        let mut t: Timer<4> = Timer::new();
        assert!(add_with(&mut t,1, 60_000, 0, 0));            // L1
        assert!(add_with(&mut t,2, 10 * NEAR_WINDOW_MS, 0, 0)); // L2
        assert_eq!(t.countdown_ms_with(0, 0), Some(60_000)); // 取 L1 的 60s（短等待显示真实剩余）
        assert_eq!(t.countdown_ms_with(9 * NEAR_WINDOW_MS, 59_999), Some(1)); // L1 剩 1 ms，压过 L2
        assert_eq!(t.countdown_ms_with(9 * NEAR_WINDOW_MS, 60_000), Some(0)); // 到点归零
        assert_eq!(t.countdown_ms_with(10 * NEAR_WINDOW_MS, 60_000), Some(0));
    }

    #[test]
    fn l1_tier_table_is_three_discrete_tiers() {
        assert_eq!(L1_TIERS, [16, 20, 24]);
        assert_eq!(MIN_TIER, L1_TIERS[0]);
        assert_eq!(MAX_TIER, L1_TIERS[2]);
        assert_eq!(1i64 << MIN_TIER, MIN_WAIT_MS);
        assert_eq!(1i64 << MAX_TIER, MAX_WAIT_MS);
        assert_eq!(clamp_tier(0), MIN_TIER);
        assert_eq!(clamp_tier(15), MIN_TIER);
        assert_eq!(clamp_tier(18), 16);
        assert_eq!(clamp_tier(20), 20);
        assert_eq!(clamp_tier(22), 20);
        assert_eq!(clamp_tier(24), 24);
        assert_eq!(clamp_tier(200), MAX_TIER);
        assert!(NEAR_WINDOW_MS > 1i64 << MAX_TIER);
    }

    #[test]
    fn per_task_tier_caps_min_wait() {
        let mut t: Timer<4> = Timer::new();
        // 两个远期任务，一个请求 20 档（17.5 min），一个按自适应
        assert!(t.add_with_tier_at(1, 10 * NEAR_WINDOW_MS, 0, 0, Some(20)));
        assert!(t.add_with_tier_at(2, 10 * NEAR_WINDOW_MS, 0, 0, None));
        assert_eq!(t.next_wait_ms_with(0, 0), Some(1 << 20));
        assert_eq!(t.wall[0].unwrap().tier, Some(20));
        assert_eq!(t.wall[1].unwrap().tier, None);

        // 降级到单调层时档位随任务保留
        assert_eq!(t.poll_with(9 * NEAR_WINDOW_MS, 0), None);
        assert!(t.mono.iter().flatten().any(|s| s.id == 1 && s.tier == Some(20)));
        assert_eq!(t.next_wait_ms_with(9 * NEAR_WINDOW_MS, 0), Some(1 << 20));
    }

    #[test]
    fn tier_clamped_and_never_oversleeps() {
        let mut t: Timer<4> = Timer::new();
        assert!(t.add_with_tier_at(1, 10_000, 0, 0, Some(0)));   // 钳到 MIN_TIER
        assert_eq!(t.mono[0].unwrap().tier, Some(MIN_TIER));
        assert_eq!(t.next_wait_ms_with(0, 0), Some(10_000));     // 不超过剩余

        let mut t2: Timer<4> = Timer::new();
        assert!(t2.add_with_tier_at(1, 3_000_000, 0, 0, Some(200))); // 钳到 MAX_TIER
        assert_eq!(t2.mono[0].unwrap().tier, Some(MAX_TIER));
        assert_eq!(t2.next_wait_ms_with(0, 0), Some(3_000_000));     // 不超过剩余
    }

    #[test]
    fn countdown_respects_task_tier() {
        let mut t: Timer<4> = Timer::new();
        assert!(t.add_with_tier_at(1, 1_000_000, 0, 0, Some(16)));
        // 显示封顶 2^(16+1) = 131072，休眠封顶 2^16 = 65536
        assert_eq!(t.countdown_ms_with(0, 0), Some(131_072));
        assert_eq!(t.next_wait_ms_with(0, 0), Some(65_536));
        assert!(t.next_wait_ms_with(0, 0).unwrap() <= t.countdown_ms_with(0, 0).unwrap());
    }

    #[test]
    fn remove_cancels_task() {
        let mut t: Timer<4> = Timer::new();
        assert!(add_with(&mut t,1, 60_000, 0, 0));
        assert!(add_with(&mut t,2, 10 * NEAR_WINDOW_MS, 0, 0));
        assert!(t.remove(1));
        assert!(t.remove(2));
        assert!(!t.remove(99));
        assert!(t.is_empty());
    }

    #[test]
    fn capacity_limit_returns_false() {
        let mut t: Timer<1> = Timer::new();
        assert!(add_with(&mut t,1, 60_000, 0, 0));          // 单调层占满
        assert!(!add_with(&mut t,2, 120_000, 0, 0));        // 同层无空位
        assert!(add_with(&mut t,3, 10 * NEAR_WINDOW_MS, 0, 0)); // 墙钟层仍有空位
        assert!(!add_with(&mut t,4, 20 * NEAR_WINDOW_MS, 0, 0));
        assert_eq!(t.len(), 2);
    }

    #[test]
    fn add_datetime_converts_beijing_to_utc_baseline() {
        let mut t: Timer<2> = Timer::new();
        let bj = crate::BeijingDateTime::from_ymd(2027, 5, 1);
        assert!(t.add_datetime(1, bj));
        assert_eq!(
            t.wall[0].unwrap().deadline_ms,
            UtcDateTime::from_ymd(2027, 4, 30).h(16).as_duration().as_millis(),
        );
    }

    #[test]
    fn add_after_and_tick_real_clock() {
        let mut t: Timer<2> = Timer::new();
        assert!(t.add_after(42, Duration::from_millis(25)));
        let expected = t.mono.iter().flatten().next().unwrap().wall_target_ms;
        let ev = t.tick().expect("timer should fire");
        assert_eq!(ev.id, 42);
        assert_eq!(ev.deadline_ms, expected);
        assert_eq!(t.tick(), None);
    }
}
