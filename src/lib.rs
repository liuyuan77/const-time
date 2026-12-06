//! const-time — 零依赖、全 const 的日期时间库
//!
//! 设计目标：**代码干净、实现简洁、总量小、符合 Rust 习惯，并可在编译期完成计算**。
//!
//! 目前已具备生产级使用条件：零依赖、代码量小且易于审计，行为确定。
//!
//! 已在 Windows 环境下完整测试通过；其他环境尚未验证。
//!
//! 1.0 范围：核心类型与构造/运算/时区转换纳入稳定性承诺；字符串/字节转换扩展暂不纳入，功能可用且已测试。
//! no_std 下 String 版格式化方法完全不实现，不给后续接口演进留包袱。
//!
//! - 小而清晰：整体代码量小、模块直接，易于阅读、审计和嵌入
//! - 符合 Rust 习惯：const 泛型、运算符重载、常见 trait 约定；不依赖宏或特殊抽象
//! - 只依赖 Rust 标准库，无 chrono / time 等第三方依赖
//! - 所有构造、字段读写、运算均为 `const fn`，可在 `const` 上下文中使用
//! - 时区作为 const 泛型参数 `DateTime<const OFFSET_MS: i64>`，编译期保证时区正确
//! - `from_duration()` 与 `from_period()` 共用基准点 **2000-03-01 00:00:00.000（当地时区）**：前者是精确毫秒偏移，后者以 2000 年 3 月为第 0 月；内部以单个 `i64` 毫秒存储
//!
//! # Cargo features
//!
//! | feature | 默认 | 作用 |
//! | --- | --- | --- |
//! | `std` | ✅ | 启用标准库：`now()`（SystemTime）与 `String` 格式化 API（1.0 现状） |
//! | `win32` | ❌ | Win32 平台优化：仅 no_std + Windows 下生效，用 `GetSystemTimePreciseAsFileTime` 替换时钟实现 |
//!
//! 关闭默认 feature 即为纯 `no_std`（只依赖 core）——这是「无当前时间、无 String」版本：
//! 不提供 `now()`，也不提供 `*_string()` 格式化 API；所有构造、运算、时区转换和字节日期 API 全部可用。
//! 字符串格式化属于 1.0 稳定性承诺之外的扩展，未来有条件时再补回；当前 no_std 下完全不实现，
//! 不给后续接口演进留包袱：
//!
//! ```toml
//! [dependencies]
//! const-time = { version = "1.1", default-features = false }
//! # 需要 no_std 下取当前时间（Windows）：features = ["win32"]
//! ```
//!
//! # 类型
//!
//! - [`DateTime`]：时间点（时刻），别名 [`BeijingDateTime`] / [`UtcDateTime`]
//! - [`Duration`]：精确时长（物理单位，毫秒）
//! - [`Period`]：历法时段（按日历精确计算的年 / 月 / 季度）
//! - [`TimeRange`]：时间区间（左闭右开 `[start, end)`）
//! - [`Timezone`]：时区偏移常量（毫秒）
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
//! assert_eq!(LATER.hour(), 19);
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
mod timezone;

pub use datetime::{BeijingDateTime, DateTime, UtcDateTime};
pub use duration::Duration;
pub use period::Period;
pub use range::{BeijingTimeRange, TimeRange, UtcTimeRange};
pub use timezone::Timezone;

/// 北京时间偏移（毫秒，UTC+8），便于下游做 const 泛型参数。
pub const BEIJING_OFFSET_MS: i64 = Timezone::BEIJING;

// ============================================================
// no_std 下的 Win32 时钟（零依赖，仅 Win32 API）
// ============================================================

#[cfg(all(not(feature = "std"), feature = "win32", not(target_os = "windows")))]
compile_error!("`win32` feature 仅支持 Windows 目标；非 Windows 平台请使用默认 `std` feature");

#[cfg(all(not(feature = "std"), feature = "win32", target_os = "windows"))]
#[allow(unsafe_code)]
mod win32_clock {
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemTimePreciseAsFileTime(lpSystemTimeAsFileTime: *mut FileTime);
    }

    /// 返回 Unix 纪元以来的毫秒数（UTC）
    ///
    /// FILETIME 是 1601-01-01 起算的 100ns 间隔数，减去 1601→1970 的
    /// 11,644,473,600 秒后得到 Unix 毫秒。
    pub(crate) fn unix_millis() -> i64 {
        let mut ft = FileTime { low: 0, high: 0 };
        unsafe { GetSystemTimePreciseAsFileTime(&mut ft) }
        let ticks = ((ft.high as u64) << 32) | ft.low as u64;
        const UNIX_EPOCH_TICKS: u64 = 116_444_736_000_000_000;
        (ticks.saturating_sub(UNIX_EPOCH_TICKS) / 10_000) as i64
    }
}
