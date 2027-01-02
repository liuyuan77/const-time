// ============================================================
// sleep.rs
// ============================================================

//! 单次本地等待（Sleep）
//!
//! 与 [`crate::Stopwatch`]（无时钟源的纯累计器）和 [`crate::Timer`]（多任务集中调度）互补：
//! `Sleep` 面向「只等这一件事」的场景——短等待、细粒度超时、轮询间隔，不需要入队、不需要
//! 共享锁，直接由调用方本地持有。
//!
//! 设计要点：
//!
//! - **单调时钟**：内部以私有 `std::time::Instant` 记录起点，不受墙钟校时/回拨影响；
//! - **公开签名无 `std` 类型**：构造、查询全部使用 [`Duration`] 或 `i64` 毫秒；
//! - **可轮询 + 可阻塞**：[`Self::is_done`] / [`Self::remaining`] 用于非阻塞检查，
//!   [`Self::wait`] 阻塞到点；[`Self::reset`] 复用同一个锚点重设等待时长；
//! - **分段休眠**：单次等待上限为 `2^24 ms`（约 4.66 h），避免 Windows `dur2timeout`
//!   在 `> u32::MAX ms` 时回退为 `INFINITE` 而永久挂起；
//! - **不过度沉睡**：每次只睡 `min(剩余, 2^24 ms)`，醒来复核后继续，误差不超过一次系统调度延迟；
//! - **Windows 高分辨率等待**：`win32` feature + Windows 目标下改用可等待计时器
//!   (`CREATE_WAITABLE_TIMER_HIGH_RESOLUTION`，Win10 1803+，典型精度约 0.5 ms)，
//!   线程局部复用句柄，任何 API 失败自动回退 `std::thread::sleep`；零第三方依赖。

use crate::Duration;

/// 单次 `thread::sleep` 的毫秒上限：`2^24 ms`（约 4.66 h）
///
/// 远小于 `u32::MAX ms`（约 49.7 天），同时与 [`crate::Timer`] 的最高档 `2^24` 同刻度。
const MAX_CHUNK_MS: i64 = 1 << 24;

/// 一次可轮询、可阻塞的本地等待
///
/// ```
/// use const_time::{Duration, Sleep};
///
/// let s = Sleep::new(Duration::from_millis(20));
/// assert!(!s.is_done());
/// s.wait();
/// assert!(s.is_done());
/// ```
#[derive(Clone, Debug)]
pub struct Sleep {
    start: std::time::Instant,
    delay_ms: i64,
}

impl Sleep {
    /// 创建并从当前时刻开始计时；`delay <= 0` 时立即处于完成态
    pub fn new(delay: Duration) -> Self {
        Self::from_millis(delay.as_millis())
    }

    /// 同 [`Self::new`]，直接以毫秒指定时长
    pub fn from_millis(ms: i64) -> Self {
        Self { start: std::time::Instant::now(), delay_ms: ms.max(0) }
    }

    /// 以当前时刻为新起点重设等待时长
    pub fn reset(&mut self, delay: Duration) {
        self.reset_millis(delay.as_millis());
    }

    /// 同 [`Self::reset`]，直接以毫秒指定时长
    pub fn reset_millis(&mut self, ms: i64) {
        self.start = std::time::Instant::now();
        self.delay_ms = ms.max(0);
    }

    /// 自起点起已经过的毫秒数（饱和到 `i64::MAX`）
    pub fn elapsed_ms(&self) -> i64 {
        i64::try_from(self.start.elapsed().as_millis()).unwrap_or(i64::MAX)
    }

    /// 自起点起已经过的时长
    pub fn elapsed(&self) -> Duration {
        Duration::from_millis(self.elapsed_ms())
    }

    /// 剩余等待毫秒数；已到点或负时长返回 `0`
    pub fn remaining_ms(&self) -> i64 {
        self.delay_ms.saturating_sub(self.elapsed_ms()).max(0)
    }

    /// 剩余等待时长；已到点时 [`Duration::ZERO`]
    pub fn remaining(&self) -> Duration {
        Duration::from_millis(self.remaining_ms())
    }

    /// 是否已到点（非阻塞）
    pub fn is_done(&self) -> bool {
        self.remaining_ms() == 0
    }

    /// 阻塞等待到点后返回
    ///
    /// 内部按 `2^24 ms` 分段调用平台休眠原语，每次醒来复核剩余时间，
    /// 因此超长等待也不会触发 Windows 的 `INFINITE` 回退。
    pub fn wait(&self) {
        while !self.is_done() {
            let left = self.remaining_ms();
            if left <= 0 {
                break;
            }
            let chunk = if left > MAX_CHUNK_MS { MAX_CHUNK_MS } else { left };
            platform_sleep(chunk);
        }
    }
}

/// 平台休眠原语：默认走 `std::thread::sleep`，Windows + `win32` 走高分辨率可等待计时器
#[cfg(all(feature = "win32", target_os = "windows"))]
fn platform_sleep(ms: i64) {
    let _ = win32_sleep::sleep_ms(ms);
}

#[cfg(not(all(feature = "win32", target_os = "windows")))]
fn platform_sleep(ms: i64) {
    std::thread::sleep(std::time::Duration::from_millis(ms as u64));
}

/// Windows 高分辨率单次等待（`Win32` FFI 手写声明，零第三方依赖）
///
/// 使用 `CreateWaitableTimerExW` + `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION` +
/// `SetWaitableTimerEx` + `WaitForSingleObject`；要求 Windows 10 1803 及以上。
/// 句柄在 `thread_local!` 中懒创建并复用，线程退出时由 `Drop` 关闭。
/// 任一步骤失败（含老系统不支持该标志）即回退 `std::thread::sleep`，绝不挂死。
#[cfg(all(feature = "win32", target_os = "windows"))]
#[allow(unsafe_code)]
mod win32_sleep {
    use std::ffi::c_void;

    const CREATE_WAITABLE_TIMER_HIGH_RESOLUTION: u32 = 0x0000_0002;
    const TIMER_MODIFY_STATE: u32 = 0x0000_0002;
    const SYNCHRONIZE: u32 = 0x0010_0000;
    const WAIT_OBJECT_0: u32 = 0;

    type Handle = *mut c_void;

    /// 与 Win32 `LARGE_INTEGER` 的 `QuadPart` 同布局、同对齐（8 字节，小端）
    #[repr(transparent)]
    #[derive(Copy, Clone)]
    struct LargeInteger(i64);

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateWaitableTimerExW(
            timer_attributes: *const c_void,
            timer_name: *const u16,
            flags: u32,
            desired_access: u32,
        ) -> Handle;

        fn SetWaitableTimerEx(
            timer: Handle,
            due_time: *const LargeInteger,
            period: i32,
            completion_routine: *const c_void,
            completion_arg: *const c_void,
            wake_context: *const c_void,
            tolerable_delay: u32,
        ) -> i32;

        fn WaitForSingleObject(handle: Handle, milliseconds: u32) -> u32;

        fn CloseHandle(handle: Handle) -> i32;
    }

    struct Timer(Handle);

    impl Drop for Timer {
        fn drop(&mut self) {
            unsafe { CloseHandle(self.0); }
        }
    }

    thread_local! {
        static TIMER: Option<Timer> = unsafe {
            let handle = CreateWaitableTimerExW(
                std::ptr::null(),
                std::ptr::null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_MODIFY_STATE | SYNCHRONIZE,
            );
            (!handle.is_null()).then_some(Timer(handle))
        };
    }

    /// 毫秒转换为 100 ns tick 数（`u128` 中间量避免 `i64` 乘法溢出）
    fn ticks_for_ms(ms: i64) -> Option<i64> {
        i64::try_from((ms as u128) * 10_000).ok()
    }

    /// 返回 `true` 表示成功走高分辨率路径，`false` 表示已回退 `std::thread::sleep`
    pub(super) fn sleep_ms(ms: i64) -> bool {
        if ms <= 0 {
            return true;
        }
        let ticks = match ticks_for_ms(ms) {
            Some(t) => t,
            None => {
                std::thread::sleep(std::time::Duration::from_millis(ms as u64));
                return false;
            }
        };
        // 负值表示相对时间，单位 100 ns
        let due = LargeInteger(-ticks);
        // 短路保证：只有设定到期时间成功，才进入 INFINITE 等待
        let ok = TIMER.with(|slot| match slot.as_ref() {
            Some(Timer(handle)) => unsafe {
                SetWaitableTimerEx(
                    *handle,
                    &due,
                    0,
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(), // WakeContext：不需要唤醒上下文
                    0,                // TolerableDelay：0 = 不额外放宽
                ) != 0 && WaitForSingleObject(*handle, u32::MAX) == WAIT_OBJECT_0
            },
            None => false,
        });
        if !ok {
            std::thread::sleep(std::time::Duration::from_millis(ms as u64));
        }
        ok
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn large_integer_matches_win32_layout() {
            assert_eq!(std::mem::size_of::<LargeInteger>(), 8);
            assert_eq!(std::mem::align_of::<LargeInteger>(), 8);
            assert_eq!(LargeInteger(-1).0, -1);
        }

        #[test]
        fn ticks_conversion_uses_100ns_units_and_checks_overflow() {
            assert_eq!(ticks_for_ms(1), Some(10_000));
            assert_eq!(ticks_for_ms(16), Some(160_000));
            assert_eq!(ticks_for_ms(super::super::MAX_CHUNK_MS), Some((1 << 24) * 10_000));
            assert_eq!(ticks_for_ms(i64::MAX), None);
        }

        #[test]
        fn zero_returns_immediately() {
            let start = std::time::Instant::now();
            sleep_ms(0);
            sleep_ms(-10);
            assert!(start.elapsed().as_millis() < 50);
        }

        #[test]
        fn sleep_ms_waits_at_least_requested() {
            // 高分辨率不可用时 sleep_ms 内部自动回退 std::thread::sleep，
            // 两种路径都满足「至少睡够」语义；计时器可用时必须真正走高分辨率路径
            let available = TIMER.with(|t| t.is_some());
            let start = std::time::Instant::now();
            let high_res = sleep_ms(25);
            assert!(start.elapsed().as_millis() >= 20);
            if available {
                assert!(high_res, "高分辨率计时器可用时不应静默回退");
            }
        }

        #[test]
        fn timer_handle_is_reused_per_thread() {
            let first = TIMER.with(|t| t.as_ref().map(|timer| timer.0));
            let second = TIMER.with(|t| t.as_ref().map(|timer| timer.0));
            match (first, second) {
                (Some(a), Some(b)) => assert_eq!(a, b),
                (None, None) => {} // 老系统不支持高分辨率计时器，走回退路径
                _ => panic!("TLS timer handle changed within one thread"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_and_negative_are_done_immediately() {
        let zero = Sleep::new(Duration::ZERO);
        assert!(zero.is_done());
        assert_eq!(zero.remaining(), Duration::ZERO);
        zero.wait(); // 不阻塞

        let neg = Sleep::from_millis(-5);
        assert!(neg.is_done());
        assert_eq!(neg.remaining_ms(), 0);
    }

    #[test]
    fn wait_until_done() {
        let s = Sleep::new(Duration::from_millis(25));
        assert!(!s.is_done());
        assert!(s.remaining_ms() > 0);
        s.wait();
        assert!(s.is_done());
        assert_eq!(s.remaining(), Duration::ZERO);
        assert!(s.elapsed_ms() >= 25);
    }

    #[test]
    fn reset_restarts_countdown() {
        let mut s = Sleep::from_millis(10);
        s.wait();
        assert!(s.is_done());
        s.reset(Duration::from_millis(20));
        assert!(!s.is_done());
        assert!(s.remaining_ms() > 0);
        s.wait();
        assert!(s.is_done());
        assert!(s.elapsed_ms() >= 20);
    }

    #[test]
    fn elapsed_and_remaining_sum_to_delay() {
        let s = Sleep::from_millis(500);
        assert!(s.elapsed_ms() + s.remaining_ms() >= 500);
    }

    #[test]
    fn chunk_bound_is_safe_on_windows() {
        // u32::MAX ms 以上会让 Windows dur2timeout 回退成 INFINITE
        assert_eq!(MAX_CHUNK_MS, 1 << 24);
        assert!(MAX_CHUNK_MS < u32::MAX as i64);
    }

    #[test]
    #[cfg(all(feature = "win32", target_os = "windows"))]
    fn short_wait_on_win32_does_not_hang_or_undersleep() {
        let start = std::time::Instant::now();
        Sleep::from_millis(5).wait();
        let elapsed = start.elapsed().as_millis();
        assert!(elapsed >= 4, "elapsed={elapsed}");
        assert!(elapsed < 1000, "elapsed={elapsed}");
    }
}
