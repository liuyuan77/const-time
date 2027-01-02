// ============================================================
// stopwatch.rs
// ============================================================

//! 无时钟源的纯累计秒表
//!
//! 与依赖系统调用的 `std::time::Instant` 不同，本类型不读取任何时钟：
//! 它只保存「累计时长 + 是否运行」，由调用方在定时器中断、RTC 读数差或
//! tick 计数到达时通过 [`Stopwatch::tick`] 喂入经过的时长。
//!
//! 因此它全 `const`、零依赖、`no_std` 下同样完整可用，甚至可在编译期完成累计；
//! 代价是「时间从哪来」由调用方负责。需要自动读取单调时钟时，仍应使用
//! `std::time::Instant` 并在边界处换算为 [`Duration`]。

use crate::Duration;

/// 无时钟源秒表：由外部喂入时间增量的纯累计器
///
/// # 示例
///
/// ```
/// use const_time::{Duration, Stopwatch};
///
/// const fn measure(delta: Duration) -> Duration {
///     let mut sw = Stopwatch::new();
///     sw.start();
///     sw.tick(delta);
///     sw.stop()
/// }
///
/// const COST: Duration = measure(Duration::from_millis(250));
/// assert_eq!(COST.as_millis(), 250);
/// ```
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Stopwatch {
    elapsed: Duration,
    running: bool,
}

impl Stopwatch {
    /// 创建处于停止状态、累计为零的秒表（等价于 [`Self::default`]）。
    pub const fn new() -> Self {
        Self { elapsed: Duration::ZERO, running: false }
    }

    /// 开始或继续计时；重复调用无副作用。
    pub const fn start(&mut self) {
        self.running = true;
    }

    /// 喂入距上一次 `tick` 经过的时长；未处于运行状态时忽略。
    ///
    /// `delta` 应为非负的经过时长。累计超出 [`Duration::MAX`] 时饱和钳制，不会溢出；
    /// 若传入负值，则按有符号加法扣减并饱和钳制到 [`Duration::MIN`]。
    pub const fn tick(&mut self, delta: Duration) {
        if self.running {
            self.elapsed = self.elapsed.saturating_add(delta);
        }
    }

    /// 停止计时并返回当前累计时长；再次 [`Self::start`] 会从该值继续累加。
    pub const fn stop(&mut self) -> Duration {
        self.running = false;
        self.elapsed
    }

    /// 返回当前累计时长，不改变运行状态。
    pub const fn elapsed(&self) -> Duration {
        self.elapsed
    }

    /// 清零累计时长，不改变运行状态。
    pub const fn reset(&mut self) {
        self.elapsed = Duration::ZERO;
    }

    /// 是否处于运行（计时中）状态。
    pub const fn is_running(&self) -> bool {
        self.running
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_and_default_are_zero_and_stopped() {
        let sw = Stopwatch::new();
        assert_eq!(sw.elapsed(), Duration::ZERO);
        assert!(!sw.is_running());
        assert_eq!(sw, Stopwatch::default());
    }

    #[test]
    fn const_context_full_workflow() {
        const fn measure(delta: Duration) -> Duration {
            let mut sw = Stopwatch::new();
            sw.start();
            sw.tick(delta);
            sw.tick(Duration::from_millis(50));
            sw.stop()
        }
        const COST: Duration = measure(Duration::from_millis(250));
        assert_eq!(COST.as_millis(), 300);
    }

    #[test]
    fn accumulates_only_while_running() {
        let mut sw = Stopwatch::new();
        sw.tick(Duration::from_millis(10)); // 未运行，忽略
        assert_eq!(sw.elapsed(), Duration::ZERO);

        sw.start();
        assert!(sw.is_running());
        sw.tick(Duration::from_millis(1));
        sw.tick(Duration::from_millis(24));
        sw.tick(Duration::from_millis(75));
        assert_eq!(sw.elapsed().as_millis(), 100);

        sw.stop();
        assert!(!sw.is_running());
        sw.tick(Duration::from_millis(999)); // 已停止，忽略
        assert_eq!(sw.elapsed().as_millis(), 100);
    }

    #[test]
    fn start_is_idempotent_and_restart_continues() {
        let mut sw = Stopwatch::new();
        sw.start();
        sw.start();
        sw.tick(Duration::from_millis(40));
        assert_eq!(sw.stop().as_millis(), 40);

        sw.start();
        sw.tick(Duration::from_millis(60));
        assert_eq!(sw.elapsed().as_millis(), 100);
    }

    #[test]
    fn reset_clears_elapsed_but_keeps_running_state() {
        let mut sw = Stopwatch::new();
        sw.start();
        sw.tick(Duration::from_millis(30));
        sw.reset();
        assert_eq!(sw.elapsed(), Duration::ZERO);
        assert!(sw.is_running());

        sw.tick(Duration::from_millis(5));
        assert_eq!(sw.elapsed().as_millis(), 5);

        sw.stop();
        sw.reset();
        assert_eq!(sw.elapsed(), Duration::ZERO);
        assert!(!sw.is_running());
    }

    #[test]
    fn saturates_at_duration_bounds() {
        let mut sw = Stopwatch::new();
        sw.elapsed = Duration::MAX;
        sw.start();
        sw.tick(Duration::from_millis(1));
        assert_eq!(sw.elapsed(), Duration::MAX);

        sw.elapsed = Duration::MIN;
        sw.tick(Duration::from_millis(-1));
        assert_eq!(sw.elapsed(), Duration::MIN);
    }

    #[test]
    fn copy_semantics() {
        let mut sw = Stopwatch::new();
        sw.start();
        sw.tick(Duration::from_millis(12));
        let mut copy = sw;
        copy.tick(Duration::from_millis(8));
        assert_eq!(sw.elapsed().as_millis(), 12);
        assert_eq!(copy.elapsed().as_millis(), 20);
    }
}
