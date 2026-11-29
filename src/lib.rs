//! const-time — 零依赖、全 const 的日期时间库
//!
//! 设计目标：**代码干净、实现简洁、总量小、符合 Rust 习惯，并可在编译期完成计算**。
//!
//! 目前已具备生产级使用条件：零依赖、代码量小且易于审计，行为确定。
//!
//! 已在 Windows 环境下完整测试通过；其他环境尚未验证。
//!
//! 1.0 范围：核心类型与构造/运算/时区转换纳入稳定性承诺；`datetime_string` 中的字符串转换/解析扩展暂不纳入，功能可用且已测试。
//!
//! - 小而清晰：整体代码量小、模块直接，易于阅读、审计和嵌入
//! - 符合 Rust 习惯：const 泛型、运算符重载、常见 trait 约定；不依赖宏或特殊抽象
//! - 只依赖 Rust 标准库，无 chrono / time 等第三方依赖
//! - 所有构造、字段读写、运算均为 `const fn`，可在 `const` 上下文中使用
//! - 时区作为 const 泛型参数 `DateTime<const OFFSET_MS: i64>`，编译期保证时区正确
//! - `from_duration()` 与 `from_period()` 共用基准点 **2000-03-01 00:00:00.000（当地时区）**：前者是精确毫秒偏移，后者以 2000 年 3 月为第 0 月；内部以单个 `i64` 毫秒存储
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
//! assert_eq!(DT.to_iso_string(), "2026-07-11T14:30:00.000+08:00");
//!
//! const NEXT: BeijingDateTime = DT.cross(Period::from_months(3));
//! assert_eq!(NEXT.to_date_string(), "2026-10-11");
//!
//! const LATER: BeijingDateTime = DT.add(Duration::from_hours(5));
//! assert_eq!(LATER.hour(), 19);
//! ```

#![forbid(unsafe_code)]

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
