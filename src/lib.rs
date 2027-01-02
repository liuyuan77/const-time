//! const-time — 零依赖、全 const 的日期时间库
//!
//! 设计目标：**代码干净、实现简洁、总量小、符合 Rust 习惯，并可在编译期完成计算**。
//!
//! 目前已具备生产级使用条件：零依赖、代码量小且易于审计，行为确定。
//!
//! 已在 Windows 环境下完整测试通过；其他环境尚未验证。
//!
//! 1.0 范围：核心类型与构造/运算/时区转换纳入稳定性承诺；字符串/字节转换扩展与 `1.3.1-nightly`
//! 增量（`Stopwatch` / `Timer` / `Sleep` / `pow2_floor` / `Duration` 扩展）暂不纳入，功能可用且已测试。
//! no_std 下 String 版格式化方法与 `Sleep` / `Timer` 完全不实现，不给后续接口演进留包袱。
//!
//! - 小而清晰：整体代码量小、模块直接，易于阅读、审计和嵌入
//! - 符合 Rust 习惯：const 泛型、运算符重载、常见 trait 约定；不依赖宏或特殊抽象
//! - 只依赖 Rust 标准库，无 chrono / time 等第三方依赖
//! - 所有构造、字段读写、运算均为 `const fn`，可在 `const` 上下文中使用
//! - **固定当地时间语义，不绑定具体时区**：`DateTime<const OFFSET_MS: i64>` 内部存的是 `OFFSET_MS` 指定时区的本地读数，时区由 const 泛型参数确定，编译期保证正确；`Timezone::*` 提供常用偏移常量，任意时区都可直接用该泛型参数表达
//! - `from_duration()` 与 `from_period()` 共用基准点 **2000-03-01 00:00:00.000（该泛型参数对应时区的当地时间）**：前者是精确毫秒偏移，后者以 2000 年 3 月为第 0 月；内部以单个 `i64` 毫秒存储
//! - 以显式常量日期 `DateTime::WEEK_ANCHOR`（本地 `2000-02-28 00:00:00.000`，周一）为周循环零点，`weekday(self) -> i64`（`0..=6`，0 = 周一）与 `iso_ywd(self) -> (iso_year, week, iso_day)`（`iso_day` 为 ISO 标准 `1..=7`）统一用 `self.diff(Self::WEEK_ANCHOR)` 在 `i64` 毫秒域 O(1) 推算星期几与 ISO 8601 周日期，并与 `from_iso_ywd()` 严格互逆；全 `i64`、无枚举、无循环、无查表
//!
//! # Cargo features
//!
//! | feature | 默认 | 作用 |
//! | --- | --- | --- |
//! | `std` | ✅ | 启用标准库：`now()`（SystemTime）、`String` 格式化 API，以及夜版的 `Sleep` / `Timer` |
//! | `win32` | ❌ | Win32 平台优化：Windows 下用 `GetSystemTimePreciseAsFileTime` 替换时钟，并为 `Sleep` 启用高分辨率可等待计时器（零第三方依赖），与 `std` 同开时本项优先 |
//! | `tz-beijing` | ✅ | 默认时区取北京时间（UTC+8）：`DefaultDateTime` / `DefaultTimeRange` 指向该时区 |
//! | `tz-utc` | ❌ | 默认时区取 UTC；与 `tz-beijing` 同开时本项优先 |
//!
//! `now()` 的选取：Windows 目标上开启 `win32` 即走 Win32 高精度时钟；否则开启 `std` 走 `SystemTime`
//! （与 1.0 一致）；两者都关闭则没有 `now()`。`std` 与 `win32` 同开时 `win32` 优先。
//!
//! 这两个 feature 只决定「默认时区」这一便利别名的取值，**不改变库的核心模型**：库本身固定的是
//! 「泛型参数指定时区的当地时间」，任意时区通过 `DateTime<{ Timezone::XXX }>` 直接表达，不受 feature 影响。
//!
//! 关闭默认 feature 即为纯 `no_std`（只依赖 core）——这是「无当前时间、无 String」版本：
//! 不提供 `now()`、`*_string()` 格式化 API，也不提供 `Sleep` / `Timer`；所有构造、运算、时区转换、
//! 字节日期 API，以及夜版的 `Stopwatch` / `pow2_floor` / `Duration` 扩展全部可用。
//! 字符串格式化与 `Sleep` / `Timer` 属于 1.0 稳定性承诺之外的扩展，当前 no_std 下完全不实现，
//! 不给后续接口演进留包袱：
//!
//! ```toml
//! [dependencies]
//! const-time = { version = "1.3.1", default-features = false }
//! # 需要 no_std 下取当前时间（Windows）：features = ["win32"]
//! # 默认时区切到 UTC：features = ["tz-utc"]（默认 tz-beijing 可省略）
//! ```
//!
//! # 类型
//!
//! - [`DateTime`]：时间点（时刻），别名 [`BeijingDateTime`] / [`UtcDateTime`] / [`DefaultDateTime`]（随默认时区 feature 变化）
//! - [`Duration`]：精确时长（物理单位，毫秒）；[`pow2_floor`] 提供 2 的幂档位量化（倒计时 / 休眠共用）
//! - [`Period`]：历法时段（按日历精确计算的年 / 月 / 季度）
//! - [`TimeRange`]：时间区间（左闭右开 `[start, end)`）
//! - [`Timezone`]：时区偏移常量（毫秒），其中 [`Timezone::DEFAULT`] 为当前默认时区，与 [`DEFAULT_OFFSET_MS`] 一致
//! - [`Stopwatch`]：无时钟源的纯累计秒表（全 `const`，时间增量由调用方喂入）
//! - [`Sleep`]：单次本地等待，可轮询可阻塞，公开 API 不暴露 `std` 类型（需 `std` feature）
//! - [`Timer`]：两级定时调度器，墙钟定远期先后、近端窗口切单调时钟，每次只处理最早到期者（需 `std` feature）
//!
//! # 示例
//!
//! ```
//! use const_time::{BeijingDateTime, Duration, Period};
//!
//! const DT: BeijingDateTime = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30);
//! assert_eq!(DT.ymd_hms(), (2026, 7, 11, 14, 30, 0, 0));
//! // 字节日期 API 在所有 feature 组合下都可用
//! assert_eq!(DT.to_iso_date(), Some(*b"2026-07-11"));
//!
//! const NEXT: BeijingDateTime = DT.cross(Period::from_months(3));
//! assert_eq!(NEXT.to_compact_date(), Some(*b"20261011"));
//!
//! const LATER: BeijingDateTime = DT.add(Duration::from_hours(5));
//! assert_eq!(LATER.subday_hour(), 19);
//! ```

#![cfg_attr(not(feature = "std"), no_std)]
// 默认禁止 unsafe；仅 win32 启用时降级为 deny，允许 FFI 模块局部放开
#![cfg_attr(not(feature = "win32"), forbid(unsafe_code))]
#![cfg_attr(feature = "win32", deny(unsafe_code))]

// 测试目标本身运行在 std 上，no_std 构建下需显式挂载以使用 vec! 等宏
#[cfg(test)]
#[macro_use]
extern crate std;

mod datetime;
mod datetime_string;
mod duration;
mod duration_float;
mod period;
mod range;
#[cfg(feature = "std")]
mod sleep;
mod stopwatch;
#[cfg(feature = "std")]
mod timer;
mod timezone;

pub use datetime::{BeijingDateTime, DateTime, DefaultDateTime, UtcDateTime};
pub use duration::{pow2_floor, Duration};
pub use duration_float::TryFromFloatSecsError;
pub use period::Period;
pub use range::{BeijingTimeRange, DefaultTimeRange, TimeRange, UtcTimeRange};
#[cfg(feature = "std")]
pub use sleep::Sleep;
pub use stopwatch::Stopwatch;
#[cfg(feature = "std")]
pub use timer::{Timer, TimerEvent, L1_TIERS, MAX_TIER, MIN_TIER, NEAR_WINDOW_MS};
pub use timezone::Timezone;

/// 北京时间偏移（毫秒，UTC+8），便于下游做 const 泛型参数。
pub const BEIJING_OFFSET_MS: i64 = Timezone::BEIJING;

/// 默认时区偏移（毫秒）。默认取北京时间（UTC+8）；开启 `tz-utc` feature 时取 UTC。
/// `tz-utc` 与 `tz-beijing` 同时开启时，`tz-utc` 优先。
/// 纯 `no_std`（关闭全部默认 feature）下同样有定义，值仍为北京时间。
/// 与 [`Timezone::DEFAULT`] 取值一致，外部可直接用其中任一常量。
///
/// 注意：本常量只表示「默认时区」这一个便利选择的偏移；库本身固定的是泛型参数指定时区的
/// 当地时间，任意时区用 `DateTime<{ Timezone::XXX }>` 表达，不受此常量影响。
pub const DEFAULT_OFFSET_MS: i64 = Timezone::DEFAULT;

// ============================================================
// feature / 目标平台校验
// ============================================================

#[cfg(all(not(feature = "std"), feature = "win32", not(target_os = "windows")))]
compile_error!("`win32` feature 仅支持 Windows 目标；非 Windows 平台请使用默认 `std` feature");

// Win32 时钟把 FILETIME 当作单个 u64 直接读取，依赖小端内存布局。
// 所有受支持的 Windows 目标均为小端；这里显式断言，避免未来在大端目标上静默出错。
#[cfg(all(feature = "win32", target_os = "windows", not(target_endian = "little")))]
compile_error!("`win32` feature 的 FILETIME 直读要求小端目标；当前目标为大端");

// ============================================================
// 默认时区 feature 测试
// ============================================================

#[cfg(test)]
mod default_timezone_tests {
    use super::*;

    #[test]
    fn default_offset_matches_feature() {
        #[cfg(not(feature = "tz-utc"))]
        assert_eq!(DEFAULT_OFFSET_MS, Timezone::BEIJING);
        #[cfg(feature = "tz-utc")]
        assert_eq!(DEFAULT_OFFSET_MS, Timezone::UTC);
    }

    #[test]
    fn default_datetime_matches_selected_timezone() {
        // 默认时区下的别名与显式时区别名是同一类型，行为一致
        const D: DefaultDateTime = DefaultDateTime::from_ymd(2026, 7, 11).h(14).min(30);
        #[cfg(not(feature = "tz-utc"))]
        assert_eq!(D.ymd_hms(), BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30).ymd_hms());
        #[cfg(feature = "tz-utc")]
        assert_eq!(D.ymd_hms(), UtcDateTime::from_ymd(2026, 7, 11).h(14).min(30).ymd_hms());
        assert_eq!(D.ymd_hms(), (2026, 7, 11, 14, 30, 0, 0));
    }

    #[test]
    fn default_time_range_uses_default_timezone() {
        let start = DefaultDateTime::from_ymd(2026, 7, 11);
        let r = DefaultTimeRange::point(start);
        assert!(r.contains(start));
        assert!(!r.contains(start.add(Duration::from_millis(1))));
    }
}
