# const-time 相对 v1.0.0 的变更清单

基线：git tag `v1.0.0`（提交 6657c56，2026-11-30），即 crates.io 已发布的 1.0.0。
生成时间：2026-12-06

8 个修改文件 + 2 个新增文件（含本清单）。以下 diff 记录 no_std 改造本身；随后版本号升至 1.1.0，README / lib.rs 中的版本引用同步更新为 1.1。逐文件列出完整 diff，方便逐个核对。

> 1.2.0 增补：新增 `tz-beijing`（默认）/ `tz-utc` 两个时区 feature，导出 `Timezone::DEFAULT`、
> `DEFAULT_OFFSET_MS`、`DefaultDateTime`、`DefaultTimeRange`。库本身固定的是泛型参数指定时区的
> 当地时间，不绑定具体时区；这些 `Default*` 只是「默认时区」便利别名，默认取北京时间，`tz-utc`
> 可切换且优先；详见「1.2.0 默认时区 feature」一节。

---


## `Cargo.toml`

```diff
diff --git a/Cargo.toml b/Cargo.toml
index f8472a5..e0e8eb0 100644
--- a/Cargo.toml
+++ b/Cargo.toml
@@ -4,7 +4,7 @@ version = "1.0.0"
 edition = "2021"
 rust-version = "1.70"
 authors = ["liuyuan77"]
-description = "零依赖、全 const 的日期时间库：编译期时区泛型、毫秒 i64 存储、const 算术与 ISO 格式化"
+description = "零依赖、no_std、全 const 的日期时间库：编译期时区泛型、毫秒 i64 存储、const 算术与 ISO 格式化"
 documentation = "https://docs.rs/const-time"
 repository = "https://github.com/liuyuan77/const-time"
 readme = "README.md"
@@ -16,4 +16,28 @@ categories = ["date-and-time"]
 name = "const_time"
 path = "src/lib.rs"
 
+[features]
+default = ["std"]
+# 启用 Rust 标准库：now() 走 SystemTime，字符串格式化 API 可用（1.0 现状）
+std = []
+# Win32 平台优化：no_std + Windows 下用 Win32 API 替换时钟实现（无第三方依赖）
+win32 = []
+
+# 示例依赖 std 的 println! 与字符串 API，默认 std 下正常构建
+[[example]]
+name = "basics"
+required-features = ["std"]
+
+[[example]]
+name = "const_magic"
+required-features = ["std"]
+
+[[example]]
+name = "dates_bytes"
+required-features = ["std"]
+
+[[example]]
+name = "timezones"
+required-features = ["std"]
+
 [dependencies]

```

## `README.md`

```diff
diff --git a/README.md b/README.md
index e063b1d..d1e19a6 100644
--- a/README.md
+++ b/README.md
@@ -1,5 +1,7 @@
 # const-time
 
+[![crates.io](https://img.shields.io/crates/v/const-time.svg)](https://crates.io/crates/const-time) [![docs.rs](https://docs.rs/const-time/badge.svg)](https://docs.rs/const-time) [![license](https://img.shields.io/crates/l/const-time.svg)](https://github.com/liuyuan77/const-time/blob/master/LICENSE)
+
 A zero-dependency, `const`-first date and time library for Rust.
 
 It is production-ready: zero dependencies, a small auditable codebase, and deterministic `const` arithmetic.
@@ -16,6 +18,25 @@ Unlike `chrono`, `time`, and similar crates, `const-time` is designed from scrat
 - **Single `i64` storage:** internally a millisecond timestamp relative to `2000-03-01 00:00:00.000` in the local timezone; copying is assignment.
 - **Physical vs. calendar time:** `Duration` (exact milliseconds) and `Period` (exact calendar months) have distinct roles. A month has 28–31 days, so it is never treated as a fixed number of milliseconds.
 
+## Why const-time
+
+Dates, arithmetic, and timezone conversion can all be computed at **compile time** and stored in `const` items — zero runtime cost, zero dependencies:
+
+```rust
+use const_time::{BeijingDateTime, Duration, Period};
+
+const DT: BeijingDateTime = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30);
+assert_eq!(DT.ymd_hms(), (2026, 7, 11, 14, 30, 0, 0));
+
+const NEXT: BeijingDateTime = DT.cross(Period::from_months(3));
+assert_eq!(NEXT.to_date_string(), "2026-10-11");
+
+const LATER: BeijingDateTime = DT.add(Duration::from_hours(5));
+assert_eq!(LATER.hour(), 19);
+```
+
+Run the full showcase with `cargo run --example const_magic` (reminders, quarter estimates, countdowns, timezone conversion, compile-time date bytes).
+
 [中文文档](readme_cn.md)
 
 ## Epoch
@@ -24,7 +45,7 @@ Both `from_duration()` and `from_period()` are measured from the same epoch: **`
 
 ## 1.0 scope
 
-The core types — `DateTime`, `Duration`, `Period`, `TimeRange`, `Timezone` — and their constructors, arithmetic, and timezone conversion are covered by the 1.0 stability commitment. The string conversion helpers in `src/datetime_string.rs` (`to_iso_string()`, `to_date_string()`, `from_*_date()`, etc.) are functional and tested, but are **not yet covered by the 1.0 API stability guarantee**; their details may be adjusted in future releases. This does not affect current usage.
+The core types — `DateTime`, `Duration`, `Period`, `TimeRange`, `Timezone` — and their constructors, arithmetic, and timezone conversion are covered by the 1.0 stability commitment. The string/byte conversion helpers (`to_iso_string()`, `to_date_string()` in `src/datetime.rs`; `to_iso_date()`, `from_compact_date()` etc. in `src/datetime_string.rs`) are functional and tested, but are **not yet covered by the 1.0 API stability guarantee**; their details may be adjusted in future releases. This does not affect current usage. Under `no_std`, the `String`-based helpers are not implemented at all (see Cargo features below).
 
 ## Installation
 
@@ -33,6 +54,25 @@ The core types — `DateTime`, `Duration`, `Period`, `TimeRange`, `Timezone` —
 const-time = "1.0"
 ```
 
+## Cargo features / no_std
+
+The crate is `no_std` at its core. Only two things depend on the standard library — `now()` and `String` formatting — and both are gated behind `std`:
+
+| Feature | Default | Effect |
+| --- | --- | --- |
+| `std` | ✅ | `now()` via `SystemTime` + `String` formatting APIs (the 1.0 status quo) |
+| `win32` | ❌ | Win32 platform optimization: on Windows + `no_std`, swaps in a Win32-backed clock (`GetSystemTimePreciseAsFileTime`, zero deps) |
+
+```toml
+# Pure no_std — core only; this is the "no wall-clock, no String" build
+const-time = { version = "1.0", default-features = false }
+
+# no_std + now() on Windows (zero-dependency Win32 FFI)
+const-time = { version = "1.0", default-features = false, features = ["win32"] }
+```
+
+In pure `no_std`, neither `now()` nor the three `*_string()` methods exist. This is deliberate: string formatting is outside the 1.0 stability commitment, so leaving it out of `no_std` entirely adds no future API baggage — it can be restored later if there's a real need. Everything else is available, including all const arithmetic, timezone conversion, and the byte-array date APIs in `datetime_string.rs` (`to_compact_date()`, `to_iso_date()`, `to_iso_date_ext::<N>()`, `from_compact_date()`, `from_iso_date_ext()`). `std` takes priority over `win32` when both are enabled.
+
 ## Quick start
 
 ```rust
@@ -71,13 +111,13 @@ The `examples/` directory contains four complete programs. Run them directly to
 
 ```bash
 cargo run --example basics        # construction, field access, arithmetic, ranges
-cargo run --example const_magic   # compile-time computation (the core feature, zero runtime cost)
+cargo run --example const_magic   # START HERE: compile-time computation, zero runtime cost
 cargo run --example timezones     # timezone conversion, half-hour zones, day rollover
 cargo run --example dates_bytes   # const byte dates, extended years, round-trip parsing
 ```
 
 - **basics:** three construction styles, field access, exact/calendar offsets, and half-open ranges `[start, end)`
-- **const_magic:** `const` items for reminder times, quarter estimation, countdowns, timezone conversion, and compile-time date bytes
+- **const_magic (start here):** `const` items for reminder times, quarter estimation, countdowns, timezone conversion, and compile-time date bytes
 - **timezones:** Beijing ↔ UTC ↔ New York ↔ India (UTC+5:30) ↔ Tokyo, including day rollover
 - **dates_bytes:** `YYYYMMDD` / `YYYY-MM-DD` / extended-year byte dates, including negative years (BC) and round-trip parsing
 

```

## `readme_cn.md`

```diff
diff --git a/readme_cn.md b/readme_cn.md
index 22c8de8..03c01a3 100644
--- a/readme_cn.md
+++ b/readme_cn.md
@@ -1,5 +1,7 @@
 # const-time
 
+[![crates.io](https://img.shields.io/crates/v/const-time.svg)](https://crates.io/crates/const-time) [![docs.rs](https://docs.rs/const-time/badge.svg)](https://docs.rs/const-time) [![license](https://img.shields.io/crates/l/const-time.svg)](https://github.com/liuyuan77/const-time/blob/master/LICENSE)
+
 零依赖、全 `const` 的日期时间库。
 
 目前已具备生产级使用条件：零依赖、代码量小且易于审计，const 计算行为确定。
@@ -16,13 +18,32 @@
 - **单一 i64 存储**：内部就是一个毫秒整数，基准点为 `2000-03-01 00:00:00.000`（当地时区），拷贝即赋值。
 - **物理时间与历法时间分离**：`Duration`（毫秒，精确）与 `Period`（历法年月，按日历精确）各司其职。一个月有 28–31 天，不会被当作固定毫秒数。
 
+## 核心卖点：编译期算完，运行时零开销
+
+日期构造、运算与时区转换都可在**编译期**完成，直接写进 `const` 常量：
+
+```rust
+use const_time::{BeijingDateTime, Duration, Period};
+
+const DT: BeijingDateTime = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30);
+assert_eq!(DT.ymd_hms(), (2026, 7, 11, 14, 30, 0, 0));
+
+const NEXT: BeijingDateTime = DT.cross(Period::from_months(3));
+assert_eq!(NEXT.to_date_string(), "2026-10-11");
+
+const LATER: BeijingDateTime = DT.add(Duration::from_hours(5));
+assert_eq!(LATER.hour(), 19);
+```
+
+完整演示见 `cargo run --example const_magic`：提醒时间、季度推算、倒计时、时区转换、编译期日期字节。
+
 ## 统一基准点
 
 `from_duration()` 与 `from_period()` 都从同一个基准点起算：**目标时区的 `2000-03-01 00:00:00.000`**。`from_duration()` 把它当作精确毫秒偏移，`from_period()` 把 2000 年 3 月当作第 0 月。如果要直接写绝对年月日，请用 `from_ymd()`。
 
 ## 1.0 范围
 
-核心类型 `DateTime`、`Duration`、`Period`、`TimeRange`、`Timezone` 及其构造、运算、时区转换纳入 1.0 稳定性承诺。`src/datetime_string.rs` 中的字符串转换/解析扩展（`to_iso_string()`、`to_date_string()`、`from_*_date()` 等）功能可用且已测试，但**暂不纳入 1.0 API 稳定性承诺**，后续版本可能调整细节；这不影响当前使用。
+核心类型 `DateTime`、`Duration`、`Period`、`TimeRange`、`Timezone` 及其构造、运算、时区转换纳入 1.0 稳定性承诺。字符串/字节转换扩展（`src/datetime.rs` 中的 `to_iso_string()`、`to_date_string()`；`src/datetime_string.rs` 中的 `to_iso_date()`、`from_compact_date()` 等）功能可用且已测试，但**暂不纳入 1.0 API 稳定性承诺**，后续版本可能调整细节；这不影响当前使用。no_std 下 `String` 版方法完全不实现（见下方 Cargo features）。
 
 ## 安装
 
@@ -31,6 +52,25 @@
 const-time = "1.0"
 ```
 
+## Cargo features / no_std
+
+本库核心是 `no_std` 的。只有两处依赖标准库——`now()` 和 `String` 格式化，均由 `std` feature 统一隔离：
+
+| Feature | 默认 | 作用 |
+| --- | --- | --- |
+| `std` | ✅ | `now()` 走 `SystemTime`，并提供 `String` 格式化 API（1.0 现状） |
+| `win32` | ❌ | Win32 平台优化：在 Windows + no_std 下用 `GetSystemTimePreciseAsFileTime` 替换时钟实现（零依赖） |
+
+```toml
+# 纯 no_std：只有 core，即「无当前时间、无 String」版本
+const-time = { version = "1.0", default-features = false }
+
+# no_std + Windows 下取当前时间（零依赖 Win32 FFI）
+const-time = { version = "1.0", default-features = false, features = ["win32"] }
+```
+
+纯 `no_std` 下 `now()` 和三个 `*_string()` 方法都不存在。这是刻意的：字符串格式化本就不在 1.0 稳定性承诺内，no_std 下完全不实现不会给后续接口演进留包袱，将来确有需要再补回。其余功能全部可用——包括所有 const 运算、时区转换，以及 `datetime_string.rs` 中的字节数组日期 API（`to_compact_date()`、`to_iso_date()`、`to_iso_date_ext::<N>()`、`from_compact_date()`、`from_iso_date_ext()`）。`std` 与 `win32` 同时开启时，`std` 优先。
+
 ## 快速上手
 
 ```rust
@@ -69,13 +109,13 @@ assert!(!r.contains(D.add(Duration::from_days(1))));
 
 ```bash
 cargo run --example basics        # 构造、读取、运算、区间
-cargo run --example const_magic   # 编译期计算（核心卖点，运行时零开销）
+cargo run --example const_magic   # 先看这个：编译期计算，运行时零开销
 cargo run --example timezones     # 时区转换、半小时时区、跨日换算
 cargo run --example dates_bytes   # const 字节日期、扩展年份、往返解析
 ```
 
 - **basics**：三种构造方式、字段读取、精确/历法偏移、时间区间 `[start, end)`
-- **const_magic**：全 `const` 常量（提醒时间、季度推算、倒计时、时区转换、编译期日期字节）
+- **const_magic（先看这个）**：全 `const` 常量（提醒时间、季度推算、倒计时、时区转换、编译期日期字节）
 - **timezones**：北京 ↔ UTC ↔ 纽约 ↔ 印度(UTC+5:30) ↔ 东京，含跨日换算
 - **dates_bytes**：`YYYYMMDD` / `YYYY-MM-DD` / 扩展年份字节，含公元前负年与往返解析
 

```

## `src/datetime.rs`

```diff
diff --git a/src/datetime.rs b/src/datetime.rs
index e9f40de..da25b52 100644
--- a/src/datetime.rs
+++ b/src/datetime.rs
@@ -49,7 +49,7 @@
 //! |      | `lt()`, `le()`, `eq()` | const 比较 |
 //! |      | `+` / `-` | 运算符重载（Duration / Period） |
 
-use std::ops::{Add, Sub};
+use core::ops::{Add, Sub};
 use super::{Duration, Period, Timezone};
 
 // ============================================================
@@ -163,10 +163,22 @@ impl<const OFFSET_MS: i64> DateTime<OFFSET_MS> {
     }
 
     /// 获取当前时间
+    ///
+    /// 需要 `std` feature（默认开启），或在 no_std + Windows 下开启 `win32` feature。
+    /// 纯 no_std（两者都未开启）下不提供此方法。
+    #[cfg(any(feature = "std", all(feature = "win32", target_os = "windows")))]
     pub fn now() -> DateTime<OFFSET_MS> {
-        let now = std::time::SystemTime::now();
-        let dur = now.duration_since(std::time::UNIX_EPOCH).unwrap();
-        Self::UNIX_EPOCH + Duration::from_millis(dur.as_millis() as i64)
+        #[cfg(feature = "std")]
+        let unix_ms = {
+            let now = std::time::SystemTime::now();
+            let dur = now.duration_since(std::time::UNIX_EPOCH).unwrap();
+            dur.as_millis() as i64
+        };
+
+        #[cfg(all(not(feature = "std"), feature = "win32"))]
+        let unix_ms = crate::win32_clock::unix_millis();
+
+        Self::from_unix_duration(Duration::from_millis(unix_ms))
     }
 
     //从UNIX时间构建
@@ -462,7 +474,8 @@ impl<const OFFSET_MS: i64> DateTime<OFFSET_MS> {
     }
 
     // ============================================================
-    // 字符串格式化
+    // 字符串格式化（仅 std feature；no_std 下完全不实现，请用
+    // datetime_string.rs 中的 to_iso_date() 等字节数组 API）
     // ============================================================
 
     /// 格式化为 ISO 8601 字符串（带时区偏移后缀）
@@ -471,6 +484,7 @@ impl<const OFFSET_MS: i64> DateTime<OFFSET_MS> {
     /// - `Timezone::UTC`     → `+00:00`
     /// - `Timezone::NEWYORK` → `-05:00`
     /// - `Timezone::INDIA`   → `+05:30`
+    #[cfg(feature = "std")]
     pub fn to_iso_string(&self) -> String {
         let (y, m, d, h, min, s, ms) = self.ymd_hms();
 
@@ -487,6 +501,7 @@ impl<const OFFSET_MS: i64> DateTime<OFFSET_MS> {
     /// 格式化为日期字符串
     ///
     /// 格式：`YYYY-MM-DD`
+    #[cfg(feature = "std")]
     pub fn to_date_string(&self) -> String {
         let (y, m, d) = self.ymd();
         format!("{:04}-{:02}-{:02}", y, m, d)
@@ -495,6 +510,7 @@ impl<const OFFSET_MS: i64> DateTime<OFFSET_MS> {
     /// 格式化为时间字符串
     ///
     /// 格式：`hh:mm:ss.sss`
+    #[cfg(feature = "std")]
     pub fn to_time_string(&self) -> String {
         format!("{:02}:{:02}:{:02}.{:03}", self.hour(), self.minute(), self.second(), self.millis())
     }
@@ -859,36 +875,42 @@ mod tests {
     // 字符串格式化测试
     // ============================================================
 
+    #[cfg(feature = "std")]
     #[test]
     fn test_to_iso_string() {
         let dt = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30).s(15).ms(500);
         assert_eq!(dt.to_iso_string(), "2026-07-11T14:30:15.500+08:00");
     }
 
+    #[cfg(feature = "std")]
     #[test]
     fn test_to_iso_string_utc() {
         let dt = UtcDateTime::from_ymd(2026, 7, 11).h(6).min(30).s(15).ms(500);
         assert_eq!(dt.to_iso_string(), "2026-07-11T06:30:15.500+00:00");
     }
 
+    #[cfg(feature = "std")]
     #[test]
     fn test_to_iso_string_india() {
         let dt = DateTime::<{ Timezone::INDIA }>::from_ymd(2026, 7, 11).h(12);
         assert_eq!(dt.to_iso_string(), "2026-07-11T12:00:00.000+05:30");
     }
 
+    #[cfg(feature = "std")]
     #[test]
     fn test_to_iso_string_newyork() {
         let dt = DateTime::<{ Timezone::NEWYORK }>::from_ymd(2026, 7, 11).h(1).min(30);
         assert_eq!(dt.to_iso_string(), "2026-07-11T01:30:00.000-05:00");
     }
 
+    #[cfg(feature = "std")]
     #[test]
     fn test_to_date_string() {
         let dt = BeijingDateTime::from_ymd(2026, 7, 11);
         assert_eq!(dt.to_date_string(), "2026-07-11");
     }
 
+    #[cfg(feature = "std")]
     #[test]
     fn test_to_time_string() {
         let dt = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30).s(15).ms(500);
@@ -1077,6 +1099,7 @@ mod tests {
     // now() 测试
     // ============================================================
 
+    #[cfg(any(feature = "std", all(feature = "win32", target_os = "windows")))]
     #[test]
     fn test_now() {
         let now = BeijingDateTime::now();

```

## `src/duration.rs`

```diff
diff --git a/src/duration.rs b/src/duration.rs
index 132734d..1c72cda 100644
--- a/src/duration.rs
+++ b/src/duration.rs
@@ -11,7 +11,7 @@
 //! - 链式操作方法使用 SI 单位符号：`.ms()`, `.s()`, `.min()`, `.h()`, `.d()`
 //!
 
-use std::ops::{Add, Sub, Mul, Div, Neg, AddAssign, SubAssign};
+use core::ops::{Add, Sub, Mul, Div, Neg, AddAssign, SubAssign};
 
 // ===== 公开常量（无方法支持，供外部使用）=====
 
@@ -186,13 +186,13 @@ impl SubAssign<Duration> for Duration {
     }
 }
 
-impl std::iter::Sum for Duration {
+impl core::iter::Sum for Duration {
     fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
         iter.fold(Duration::zero(), |acc, d| acc.add(d))
     }
 }
 
-impl<'a> std::iter::Sum<&'a Duration> for Duration {
+impl<'a> core::iter::Sum<&'a Duration> for Duration {
     fn sum<I: Iterator<Item = &'a Duration>>(iter: I) -> Self {
         iter.fold(Duration::zero(), |acc, d| acc.add(*d))
     }

```

## `src/lib.rs`

```diff
diff --git a/src/lib.rs b/src/lib.rs
index 5208300..8727852 100644
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -6,7 +6,8 @@
 //!
 //! 已在 Windows 环境下完整测试通过；其他环境尚未验证。
 //!
-//! 1.0 范围：核心类型与构造/运算/时区转换纳入稳定性承诺；`datetime_string` 中的字符串转换/解析扩展暂不纳入，功能可用且已测试。
+//! 1.0 范围：核心类型与构造/运算/时区转换纳入稳定性承诺；字符串/字节转换扩展暂不纳入，功能可用且已测试。
+//! no_std 下 String 版格式化方法完全不实现，不给后续接口演进留包袱。
 //!
 //! - 小而清晰：整体代码量小、模块直接，易于阅读、审计和嵌入
 //! - 符合 Rust 习惯：const 泛型、运算符重载、常见 trait 约定；不依赖宏或特殊抽象
@@ -15,6 +16,24 @@
 //! - 时区作为 const 泛型参数 `DateTime<const OFFSET_MS: i64>`，编译期保证时区正确
 //! - `from_duration()` 与 `from_period()` 共用基准点 **2000-03-01 00:00:00.000（当地时区）**：前者是精确毫秒偏移，后者以 2000 年 3 月为第 0 月；内部以单个 `i64` 毫秒存储
 //!
+//! # Cargo features
+//!
+//! | feature | 默认 | 作用 |
+//! | --- | --- | --- |
+//! | `std` | ✅ | 启用标准库：`now()`（SystemTime）与 `String` 格式化 API（1.0 现状） |
+//! | `win32` | ❌ | Win32 平台优化：仅 no_std + Windows 下生效，用 `GetSystemTimePreciseAsFileTime` 替换时钟实现 |
+//!
+//! 关闭默认 feature 即为纯 `no_std`（只依赖 core）——这是「无当前时间、无 String」版本：
+//! 不提供 `now()`，也不提供 `*_string()` 格式化 API；所有构造、运算、时区转换和字节日期 API 全部可用。
+//! 字符串格式化属于 1.0 稳定性承诺之外的扩展，未来有条件时再补回；当前 no_std 下完全不实现，
+//! 不给后续接口演进留包袱：
+//!
+//! ```toml
+//! [dependencies]
+//! const-time = { version = "1.0", default-features = false }
+//! # 需要 no_std 下取当前时间（Windows）：features = ["win32"]
+//! ```
+//!
 //! # 类型
 //!
 //! - [`DateTime`]：时间点（时刻），别名 [`BeijingDateTime`] / [`UtcDateTime`]
@@ -30,16 +49,25 @@
 //!
 //! const DT: BeijingDateTime = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30);
 //! assert_eq!(DT.ymd_hms(), (2026, 7, 11, 14, 30, 0, 0));
-//! assert_eq!(DT.to_iso_string(), "2026-07-11T14:30:00.000+08:00");
+//! // 字节日期 API 在所有 feature 组合下都可用
+//! assert_eq!(DT.to_iso_date(), Some(*b"2026-07-11"));
 //!
 //! const NEXT: BeijingDateTime = DT.cross(Period::from_months(3));
-//! assert_eq!(NEXT.to_date_string(), "2026-10-11");
+//! assert_eq!(NEXT.to_compact_date(), Some(*b"20261011"));
 //!
 //! const LATER: BeijingDateTime = DT.add(Duration::from_hours(5));
 //! assert_eq!(LATER.hour(), 19);
 //! ```
 
-#![forbid(unsafe_code)]
+#![cfg_attr(not(feature = "std"), no_std)]
+// 默认禁止 unsafe；仅 win32 启用时降级为 deny，允许 FFI 模块局部放开
+#![cfg_attr(not(feature = "win32"), forbid(unsafe_code))]
+#![cfg_attr(feature = "win32", deny(unsafe_code))]
+
+// 测试目标本身运行在 std 上，no_std 构建下需显式挂载以使用 vec! 等宏
+#[cfg(test)]
+#[macro_use]
+extern crate std;
 
 mod datetime;
 mod datetime_string;
@@ -57,3 +85,38 @@ pub use timezone::Timezone;
 
 /// 北京时间偏移（毫秒，UTC+8），便于下游做 const 泛型参数。
 pub const BEIJING_OFFSET_MS: i64 = Timezone::BEIJING;
+
+// ============================================================
+// no_std 下的 Win32 时钟（零依赖，仅 Win32 API）
+// ============================================================
+
+#[cfg(all(not(feature = "std"), feature = "win32", not(target_os = "windows")))]
+compile_error!("`win32` feature 仅支持 Windows 目标；非 Windows 平台请使用默认 `std` feature");
+
+#[cfg(all(not(feature = "std"), feature = "win32", target_os = "windows"))]
+#[allow(unsafe_code)]
+mod win32_clock {
+    #[repr(C)]
+    #[derive(Copy, Clone)]
+    struct FileTime {
+        low: u32,
+        high: u32,
+    }
+
+    #[link(name = "kernel32")]
+    unsafe extern "system" {
+        fn GetSystemTimePreciseAsFileTime(lpSystemTimeAsFileTime: *mut FileTime);
+    }
+
+    /// 返回 Unix 纪元以来的毫秒数（UTC）
+    ///
+    /// FILETIME 是 1601-01-01 起算的 100ns 间隔数，减去 1601→1970 的
+    /// 11,644,473,600 秒后得到 Unix 毫秒。
+    pub(crate) fn unix_millis() -> i64 {
+        let mut ft = FileTime { low: 0, high: 0 };
+        unsafe { GetSystemTimePreciseAsFileTime(&mut ft) }
+        let ticks = ((ft.high as u64) << 32) | ft.low as u64;
+        const UNIX_EPOCH_TICKS: u64 = 116_444_736_000_000_000;
+        (ticks.saturating_sub(UNIX_EPOCH_TICKS) / 10_000) as i64
+    }
+}

```

## `src/period.rs`

```diff
diff --git a/src/period.rs b/src/period.rs
index 9b01b3d..ebcadb8 100644
--- a/src/period.rs
+++ b/src/period.rs
@@ -4,7 +4,7 @@
 
 //! 历法时段（Period）
 
-use std::ops::{Add, Sub, Mul, Div, Neg};
+use core::ops::{Add, Sub, Mul, Div, Neg};
 
 // ===== 常量 =====
 const MONTHS_PER_YEAR: i64 = 12;
@@ -131,13 +131,13 @@ impl Div<i64> for Period {
     }
 }
 
-impl std::iter::Sum for Period {
+impl core::iter::Sum for Period {
     fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
         iter.fold(Period::zero(), |acc, p| acc + p)
     }
 }
 
-impl<'a> std::iter::Sum<&'a Period> for Period {
+impl<'a> core::iter::Sum<&'a Period> for Period {
     fn sum<I: Iterator<Item = &'a Period>>(iter: I) -> Self {
         iter.fold(Period::zero(), |acc, p| acc + *p)
     }

```

## `src/range.rs`

```diff
diff --git a/src/range.rs b/src/range.rs
index a3cbf74..c50ad62 100644
--- a/src/range.rs
+++ b/src/range.rs
@@ -4,7 +4,7 @@
 
 use super::datetime::DateTime;
 use super::duration::Duration;
-use std::ops::Range;
+use core::ops::Range;
 use super::Timezone;
 
 // ============================================================

```

---

## 1.2.0 默认时区 feature

相对 1.1.0 的增量改动（基于 a11 专项「默认时区常量」讨论定案：库固定的是泛型参数指定时区的当地时间、不绑定具体时区；新增一个「默认时区」便利常量，默认取北京时间、经 Cargo feature 开关切换，并在既有别名体系中加入 `DefaultDateTime`）：

**`Cargo.toml`**
- `default = ["std", "tz-beijing"]`
- 新增 `tz-beijing = []`（默认时区为北京时间 UTC+8）与 `tz-utc = []`（默认时区切到 UTC）
- 优先级：两 feature 同开时 `tz-utc` 优先，避免"显式切 UTC"被默认 feature 覆盖
- 版本升至 `1.2.0`（`Cargo.lock` 同步）

**`src/lib.rs`**
- 新增 `DEFAULT_OFFSET_MS: i64 = Timezone::DEFAULT`（单一来源，与外部可直接取用的 `Timezone::DEFAULT` 一致）
- 纯 `no_std`（关闭全部默认 feature）下同样有定义，值为北京时间，因此默认时区别名在全 feature 组合下可用
- `pub use` 新增 `DefaultDateTime`、`DefaultTimeRange`
- 新增 `default_timezone_tests` 模块：3 个测试覆盖偏移值、别名行为、区间时区
- `now()` 的 Win32 时钟从独立 `mod win32_clock` 内联进方法体，FFI 与换算仅供此处使用；时区偏移仍由关联常量 `UNIX_EPOCH` 在编译期叠加，不把 `OFFSET_MS` 折进 FILETIME 偏差常量（整数除法向零截断会导致 1ms 误差，已实测）
- 新增编译期校验：`no_std` + `win32` 要求 Windows 目标且为小端（FILETIME 按 `u64` 直读依赖小端布局）
- `now()` 的 Win32 FFI 以 `*mut u64` 直接接收 FILETIME，去掉 `low`/`high` 手动拼接——小端 Windows 上两个 DWORD 的内存布局与单个 `u64` 完全一致（已实测）
- `unix_millis_utc()` 内部函数展开进 `now()`；`#[allow(unsafe_code)]` 分别挂在 `extern` 块与 `let ticks` 语句上。`now()` 的 Win32 分支现为一个自包含代码块，无内部函数
- `now()` 拆成两个 cfg 互斥的独立方法：std 版恢复 1.0 原始实现（`Self::UNIX_EPOCH + Duration::from_millis(...)`，不再借 `from_unix_duration`）；Win32 版独立成 `#[cfg(all(not(feature = "std"), feature = "win32", target_os = "windows"))]` 的 `now()`。对外 `DateTime::now()` 名称不变
- Win32 版改为「1601 时区基准 + ticks/10000」：新增关联常量 `FILETIME_EPOCH: Self = UtcDateTime::from_ymd(1601,1,1).to_timezone::<OFFSET_MS>()`，与 `UNIX_EPOCH` 并列，编译期把 1601 基准换到当前时区，不留任何偏移魔法数字、不经 Unix 中转
- Win32 `now()`：unsafe 块只返回 `ticks / 10_000` 毫秒，构造用 `Self::FILETIME_EPOCH.add(Duration::from_millis(filetime_ms))`，时区偏移全部在编译期常量里确定
- 等价性实测：UTC / 北京 / 东京 / 印度四个时区下，「1601 基准 + ticks/10000」与「Unix 中转」结果完全相同
- `test_filetime_epoch_matches_unix_epoch`：断言 `FILETIME_EPOCH + (1601→1970 毫秒) == UNIX_EPOCH`（UTC 与北京各一次），锁定两个编译期基准的一致性

**`src/timezone.rs`**
- `Timezone` 命名空间新增 `DEFAULT` 常量：`#[cfg(not(feature = "tz-utc"))]` → `Self::BEIJING`，`#[cfg(feature = "tz-utc")]` → `Self::UTC`
- 外部程序可直接 `Timezone::DEFAULT` 获取默认时区毫秒偏移
- `test_values` 增加 feature 切换下 `Timezone::DEFAULT` 与顶层 `DEFAULT_OFFSET_MS` 的一致性断言

**`src/datetime.rs`**
- 新增 `pub type DefaultDateTime = DateTime<{ crate::DEFAULT_OFFSET_MS }>;`

**`src/range.rs`**
- 新增 `pub type DefaultTimeRange = TimeRange<{ crate::DEFAULT_OFFSET_MS }>;`（与既有 `BeijingTimeRange` / `UtcTimeRange` 对齐，保证别名体系一致）

**`README.md` / `readme_cn.md`**
- feature 表新增 `tz-beijing` / `tz-utc` 两行，说明优先级
- 类型一览后新增「默认时区」说明与 `features = ["tz-utc"]` 示例
- 依赖版本引用 `1.1` → `1.2`

**验证**：8 种 feature 组合（std / 纯 no_std / win32 / std+win32 × tz-beijing / tz-utc）测试全绿（117 / 110 / 111 / 117），doctest 通过，`cargo clippy --all-targets --all-features` 无警告，`cargo package` 通过。

---

## 1.2.1 Win32 时钟内部重构

相对 1.2.0 的 patch 版本，仅内部实现重构，公开 API 与行为均不变。crates.io 上 1.2.0 已发布（2026-12-08），本地其后的改动以 1.2.1 发布。

- 版本升至 `1.2.1`（`Cargo.toml` / `Cargo.lock`）；README / lib.rs 中的 `"1.2"` 宽松约束无需改动，自动匹配 1.2.1
- Win32 时钟重构：`now()` 拆为 std / win32 两个 cfg 互斥的独立方法（std 版恢复 1.0 原始写法）；FILETIME 以 `*mut u64` 直读（小端布局，去掉 low/high 拼接）；新增小端编译期校验
- 毫秒换算收进 unsafe 块；最终改为关联常量 `FILETIME_EPOCH = UtcDateTime::from_ymd(1601,1,1).to_timezone::<OFFSET_MS>()`，编译期把 1601 基准换到当前时区，运行时只加 `ticks/10_000`，不经 Unix 中转、无偏移魔法数字
- 等价性实测（UTC / 北京 / 东京 / 印度）与 `test_filetime_epoch_matches_unix_epoch` 锁定新旧路径一致
- 验证：8 种 feature 组合测试全绿（118 / 111 / 112 / 118），doctest 通过，clippy 无警告，`cargo package` 通过

## 1.2.2 now() 优先级反转与英文描述

相对 1.2.1，默认行为不变（默认 feature 无 `win32`，仍走 std 的 `SystemTime`）；仅影响 Windows 目标上显式开启 `win32` 的用户：`std` 与 `win32` 同开时改走 Win32 版 `now()`（原先 `std` 优先）。crates.io 上 1.2.1 已发布（2026-12-09），本版本于 2026-12-16 发布。

- 版本升至 `1.2.2`（`Cargo.toml` / `Cargo.lock`）；README / lib.rs / INTRO_MSDN.md 中的 `"1.2"` 宽松约束无需改动，自动匹配 1.2.2
- `now()` 优先级反转：Windows 目标上 `std` 与 `win32` 同开时改走 Win32 版 `now()`（原先 `std` 优先）。std 版 cfg 收紧为 `all(std, not(all(win32, windows)))`，win32 版放宽为 `all(win32, windows)`，两者仍严格互斥；lib.rs 的小端编译期校验同步去掉 `not(std)` 门槛
- 临时插入 panic 标记实测：std+win32 同开确实走 win32 版（标记触发后已撤销）
- 同步更新 lib.rs / README.md / readme_cn.md / INTRO_MSDN.md 的 feature 表与优先级说明
- `Cargo.toml` 的 `description` 改为英文（便于 crates.io 面向国际受众）；1.2.1 及之前版本仍显示旧的中文描述，自本版本起更新
- 验证：8 种 feature 组合测试全绿（118 / 111 / 112 / 118），doctest 通过，clippy 无警告，`cargo package` 通过

## 1.3.0 星期几与 ISO 周、低资源说明（2026-12-30 已发布；其中 `day_of_week` 格式 API 已于 1.3.1 取消）

- 版本升至 `1.3.0`（`Cargo.toml` / `Cargo.lock`）；因新增 `weekday()` / `iso_ywd()` / `Weekday` 等公开 API，README / readme_cn.md / INTRO_MSDN.md / lib.rs 中的版本约束由 `"1.2"` 更新为 `"1.3"`
- README.md / readme_cn.md 补充「时间与内存开销极小」核心特点，并新增 **Performance and footprint / 性能与资源占用** 章节：核心操作 O(1)、无循环/无递归/无堆分配、`DateTime` 8 B / `TimeRange` 16 B / 唯一静态表 96 B
- `duration.rs` 的 `MS_PER_DAY` / `MS_PER_WEEK` 保持模块内私有 `const`（曾短暂设 `pub(crate)` 供 `weekday.rs` 共享，后因 `Duration::day_of_week()` / `as_weeks()` 承接而收回）
- 新增叠加模块 `src/weekday.rs`（`lib.rs` 仅加 `mod weekday;` 与 `pub use weekday::Weekday;`，未改动任何核心算法）：
  - 导出带时区泛型的 `#[repr(i64)] pub enum Weekday<const OFFSET_MS: i64> { Monday = 0, …, Sunday = 6 }`（ISO 周一开局、数学 0 起步，直接 `as i64` 取序号）
  - `DateTime<OFFSET_MS>` 新增公开关联常量 `WEEK_ANCHOR: Self = Self::from_ymd(2000, 2, 28)`，显式声明周循环零点为本地周一 `2000-02-28 00:00:00.000`（即 `2000-03-01` 周三基准点前移 2 天）
  - `duration.rs` 字段提取区新增 `pub const fn day_of_week(&self) -> i64`（`self.ms.rem_euclid(MS_PER_WEEK) / MS_PER_DAY`，一周内第 0..=6 天，纯时长周内天序、与星期几无关，与已有 `as_weeks()` 配套）
  - `pub const fn weekday(self) -> Weekday<OFFSET_MS>`（按值传参，时区泛型与来源 `DateTime` 一致）：复用 `self.diff(Self::WEEK_ANCHOR).day_of_week()` + 私有 `Weekday::from_index()` 常量 `match` 映射枚举
  - `pub const fn iso_ywd(self) -> (i64, i64, Weekday<OFFSET_MS>)`：同一 `Duration` 上 `day_of_week()` 取余得星期、`as_weeks()` 整除得周一序号；本周周四用 `self.d(3 - dow).year()` 定 ISO 周年，以含 1 月 4 日的那一周为第 1 周，返回 `(iso_year, week, Weekday<OFFSET_MS>)`
  - 全程复用 `Duration::day_of_week()` / `as_weeks()`，O(1)、无循环、无查表、零分配；因 Rust 不允许整数 `as` 转枚举且本库 `forbid(unsafe_code)`，用常量 `match`（0..=6 逐一列出，非法值 `panic!`；无 unsafe）；附 7 个单元测试 + 3 个 doctest（含 `compile_fail` 校验时区泛型不匹配）
- `Duration` 字段提取方法按 `day_of_week()` 的 `<单位>_of_<更大单位>` 规则更名：`hour()` → `hour_of_day()`、`minute()` → `minute_of_hour()`、`second()` → `second_of_minute()`、`millis()` → `millis_of_second()`；旧名以 `#[deprecated(note = "...")]` 保留（可用，调用时编译期提示），库内 `with_*` 与 `DateTime` 字段转发已迁至新名，`DateTime` 自身方法名不变
- `Duration` 重置方法新增 `pub const fn with_day_of_week(self, day_of_week: i64) -> Self`（`day_of_week` 为 `0..=6`，0 表示一周内第 0 天，带 `debug_assert!`）：`self.d(day_of_week - self.day_of_week())`，与 `day_of_week()` 提取方法及 `with_hour()` 等重置方法对称，仅重置纯时长在 7 天周期内的天序、保留周数与日内时间，与星期几无关（避免与带时区泛型的 `DateTime::weekday()` / `Weekday` 撞名）
- 同步更新 lib.rs 顶部说明、README.md / readme_cn.md 特性条目
- 2026-12-30 13:17:03（北京时间）`cargo publish` 发布成功；docs.rs 1.3.0 构建成功，本周（12-30 → 01-05）发布额度已用尽，下一窗口 01-06 周三起
- 发布后文档与示例同步（仅工作区改动，未提交）：`examples/basics.rs` 新增第 6) 段演示 `Weekday<{ Timezone::BEIJING }>`、`iso_ywd()` 与 `to_timezone::<{ Timezone::UTC }>()` 的跨日星期差异；`INTRO_MSDN.md`「为什么选 const-time」补「星期几与 ISO 周 O(1)」与「时间与内存开销极小」两条，示例清单的 `basics` 说明同步；移除临时备忘 `REPO_METADATA.md`（原「新增文件 `REPO_METADATA.md`」一节随之删除）

## 1.3.1 子单位命名统一与 Duration 边界常量（1.3.0 部分 API 取消）

- 版本升至 `1.3.1`（`Cargo.toml` / `Cargo.lock`）；README / readme_cn.md / INTRO_MSDN.md / lib.rs 中的依赖约束由 `"1.3"` 提高为 `"1.3.1"`，避免解析到 1.3.0 已取消的 API。2027-01-02 20:14:15（北京时间）发布到 crates.io（用户明确要求破例提前发布，本周 12-30 → 01-05 窗口累计上传 2 次：1.3.0 与 1.3.1；1.3.0 保持未 yank，文档保留废弃标注）。
- **1.3.0 废弃声明**：crates.io 上已发布的 1.3.0 已废弃，请勿在新依赖中使用（应固定 `1.3.1`；需要旧 API 则固定 `1.2.2`；历史 lockfile 仍可用），其中 `Duration` 的 `day_of_week` 格式（`*_of_*`）方法组、4 个 `#[deprecated]` 旧名，`DateTime` 的旧 `with_*` 字段设置方法与旧字段读取方法 `month()` / `day()` / `hour()` / `minute()` / `second()` / `millis()`，以及 `Period` 的旧月份与余数方法，同时移除 1.3.0 新增的 `Weekday<OFFSET_MS>` 枚举（`weekday()` / `iso_ywd()` 返回类型收口为 `i64`）自 1.3.1 起**取消且不再保留兼容别名**；从 1.3.0 迁移需按下列映射修改调用。1.3.0 新增的 `DateTime::WEEK_ANCHOR` 保留不变。
- 命名格式切换为 `sub<更大单位>_<子单位>`（对齐标准库 `Duration::subsec_*`），全部仍为 `pub const fn`：
  - `day_of_week()` → `subweek_day()`（0..=6，与 `as_weeks()` 配套）
  - `hour_of_day()` → `subday_hour()`（0..=23，与 `as_days()` 配套）
  - `minute_of_hour()` → `subhour_minute()`（0..=59，与 `as_hours()` 配套）
  - `second_of_minute()` → `subminute_second()`（0..=59，与 `as_mins()` 配套）
  - `millis_of_second()` → `subsecond_millis()`（0..=999，与 `as_secs()` 配套）
  - `with_day_of_week(i64)` → `with_subweek_day(i64)`（参数名与 `debug_assert!` 文本同步）
  - `Duration` 的重置方法与子单位提取方法一一对称：`with_hour()` → `with_subday_hour()`、`with_minute()` → `with_subhour_minute()`、`with_second()` → `with_subminute_second()`、`with_millis()` → `with_subsecond_millis()`（参数名与 `debug_assert!` 文本同步）
  - `DateTime` 的字段设置方法同步统一为 sub 命名（实现语义不变）：`with_month()` → `with_subyear_month1()`（后缀 `1` 表示 1-based 1..=12，以区别于 `Period` 的 0-based 同名方法；保留年、日、时间）、`with_day()` → `with_submonth_day1()`（后缀 `1` 表示 1-based 1..=31，与 `with_subyear_month1()` 一致）、`with_hour()` → `with_subday_hour()`、`with_minute()` → `with_subhour_minute()`、`with_second()` → `with_subminute_second()`、`with_millis()` → `with_subsecond_millis()`；`with_year()` 因年无更大单位而保留原名
  - `DateTime` 的字段读取方法同步统一，与设置方法一一对称（基数与实现不变）：`month()` → `subyear_month1()`（1..=12）、`day()` → `submonth_day1()`（1..=31）、`hour()` → `subday_hour()`（0..=23）、`minute()` → `subhour_minute()`（0..=59）、`second()` → `subminute_second()`（0..=59）、`millis()` → `subsecond_millis()`（0..=999）；`year()` 保留原名；`ymd()` / `ymd_hms()` 不受影响
  - `Period` 的子单位方法同步统一（保持 0 起步的欧几里得余数语义）：`month()` → `subyear_month()`（0..=11）、`with_month()` → `with_subyear_month()`（0..=11）、`remaining_months_in_quarter()` → `subquarter_month()`（0..=2）、`remaining_months()` 取消（与 `subyear_month()` 完全等价）；`year()` / `with_year()` 与 `as_years()` / `as_quarters()` / `as_months()` 不受影响
  - `Duration` 的旧名 `hour()` / `minute()` / `second()` / `millis()` 直接移除，不再 deprecated 保留；对应 `test_deprecated_field_names` 删除
  - 星期几收口到纯 `i64`：移除 `Weekday<OFFSET_MS>` 枚举（含 `lib.rs` 的 `pub use weekday::Weekday` 与 `compile_fail` 跨时区类型检查），并将仅剩的 `WEEK_ANCHOR` / `weekday()` / `iso_ywd()` 由 `src/weekday.rs` 合并进 `src/datetime.rs`（删除 `weekday.rs` 与 `mod weekday;`）；`weekday()` 由 `Weekday<OFFSET_MS>` 改为 `i64`（`0..=6`，0 = 周一），`iso_ywd()` 由 `(i64, i64, Weekday<OFFSET_MS>)` 改为 `(i64, i64, i64)`，第三个分量采用 ISO 标准 `1..=7`（`= weekday() + 1`，对应 `YYYY-Www-D` 的 `D`）；星期所属时区仍由调用方 `DateTime<OFFSET_MS>` 决定，换时区先 `to_timezone::<TZ>()` 再取；新增逆构造 `pub const fn from_iso_ywd(iso_year: i64, week: i64, iso_day: i64) -> Self`，`iso_day` 为 ISO 标准 `1..=7`、`week` 为 `1..=52/53`，以含当年 1 月 4 日的那一周为第 1 周，`debug_assert!` 校验范围，与 `iso_ywd()` 严格互逆（`from_iso_ywd(dt.iso_ywd()) == dt`）
  - 基数与后缀规则定案：后缀 `1` 仅用于**存在 0/1 基数歧义的同系方法**的 1-based 一侧，共 4 个——`DateTime::subyear_month1()` / `with_subyear_month1()`（1..=12，对应 `Period::subyear_month()` / `with_subyear_month()` 的 0..=11）、`submonth_day1()` / `with_submonth_day1()`（1..=31，对应 `Duration` / `Period` 的 0-based 子单位体系）；`DateTime` 的日内字段（`subday_hour` 等 0..=23/59/59/999）与 `weekday()`（0..=6）、`Duration` / `Period` 的全部子单位均为 base0、不带 `1`；`year()` 采用虚拟 0 年、按 base0 处理；`ymd()` / `ymd_hms()` / `from_ymd()` 与 `iso_ywd()` / `from_iso_ywd()`（ISO 标准 `week` 1..=52/53、`iso_day` 1..=7）及日期字符串 API 依各自日历/ISO 标准的 1-based 定义，无 0-based 同名对手，不加 `1`
- `Duration` 新增 3 个边界关联常量：`ZERO`（0 ms）、`MIN`（`i64::MIN` ms）、`MAX`（`i64::MAX` ms），均可在 `const` 上下文使用；`ZERO` 与已有 `Duration::zero()` 等价。注意 `MIN.abs()` 与 `-MIN` 在 `i64::MIN` 上溢出，未做饱和处理
- `src/datetime.rs` 的字段转发、`src/weekday.rs` 的模块文档与 `weekday()` / `iso_ywd()` 内部调用同步改用 `subweek_day()`；单元测试同步更名并补 `test_boundary_constants`
- `Duration` 补齐与标准库对齐的 3 项标量运算符实现：`impl Mul<Duration> for i64`（对称乘法，对应标准库 `u32 * Duration`）、`impl MulAssign<i64> for Duration`、`impl DivAssign<i64> for Duration`，与既有 `Mul<i64>` / `Div<i64>` 语义一致；补 `test_scalar_operator_forms`
- 验证：默认 / `--no-default-features` / `--all-features` 单测 129 / 122 / 129 + doctest 4 全绿，`clippy --all-targets -D warnings` 无警告，`cargo build --examples` 通过；代码与文档中无旧名残留（1.3.0 节的历史记录按原貌保留）
- 从夜版 `origin/nightly`（`cbda349`）独立合并 `Sleep`（仅 `std` feature）：新增 `src/sleep.rs`（343 行，含 5 个通用单测与 5 个 win32 单测），`src/lib.rs` 加 `#[cfg(feature = "std")] mod sleep;` / `pub use sleep::Sleep;`、类型清单条目与 `win32` feature 说明；公开 API `new(Duration)` / `from_millis(i64)` / `reset(Duration)` / `reset_millis(i64)` / `elapsed_ms()` / `elapsed()` / `remaining_ms()` / `remaining()` / `is_done()` / `wait()`，公开签名只用 `Duration` / `i64`，不暴露 `std` 类型；内部持私有 `std::time::Instant` 单调锚点，`wait()` 按 `MAX_CHUNK_MS = 1 << 24` 分段规避 Windows `dur2timeout > u32::MAX` 回退 `INFINITE`，`win32` + Windows 10 1803+ 下改用线程局部复用的 `CreateWaitableTimerExW` / `SetWaitableTimerEx` / `WaitForSingleObject` 高分辨率可等待计时器，任一步失败自动回退 `std::thread::sleep`；`#[allow(unsafe_code)]` 复用 `lib.rs` 既有的 `win32` 下 `deny(unsafe_code)` 策略。未并入夜版的 `Timer` / `Stopwatch` / `DurationNs` / `pow2_floor` / `Month` 等其余内容；移植时移除模块文档中对主线不存在的 `Stopwatch` / `Timer` 的内链，避免 rustdoc 断链
- 文档口径同步：README.md / readme_cn.md / INTRO_MSDN.md 将「依赖 `std` 的两项」改为三项（`now()` / `String` 格式化 / `Sleep`），明确 `Sleep` 不在 1.0 稳定性承诺内、纯 `no_std` 无 `Sleep`，性能表补 `Sleep::wait()` 行，并把「仅 ISO 字节工具含循环」更正为「历法计算无循环；库内仅有的有界循环在 ISO 字节工具与 `Sleep::wait()` 分段等待」；顺带修复 `src/datetime.rs` 中 `now()` 文档指向私有 `Self::FILETIME_EPOCH` 的内链（改为普通代码格式），使 `RUSTDOCFLAGS=-D warnings cargo doc --all-features` 通过
- 验证（合并 Sleep 后）：8 种 feature 组合单测 124–142 + doctest 4–5 全绿；`cargo clippy --all-targets`（默认与 `--all-features`）-D warnings 无警告；`RUSTDOCFLAGS=-D warnings cargo doc --no-deps --all-features`、`cargo build --examples`、`cargo package --allow-dirty`（23 文件 / 237.4 KiB）通过。已提交 `faad8da` 并推送 `origin/master`，随后 `cargo publish` 发布 1.3.1（发布包 23 文件 / 239.5 KiB）

## 1.3.1-nightly 独立维护（基于已发布的 1.3.1）

- **基线对齐**：以 `origin/master` 1.3.1 为 API 基线，`src/datetime.rs`、`examples/basics.rs` 与 1.3.1 完全一致——`iso_ywd()` 第三分量为 ISO 标准 `1..=7`（`= weekday() + 1`），`from_iso_ywd()` 严格互逆，后缀 `1` 与基数约定文档齐备；不再出现 nightly 相对 1.3.1 的 API 回退。
- **独有内容保留**（均不破坏 1.3.1 API，仍为单 `i64` 毫秒表示）：
  - `Duration` 对齐 `std::time::Duration`：同类型单位常量 `MILLISECOND` / `SECOND` / `MINUTE` / `HOUR` / `DAY` / `WEEK`，亚毫秒构造 `from_micros` / `from_nanos` / `from_nanos_u128`、宽读数 `as_micros` / `as_nanos`，`abs_diff`、`checked_*` / `saturating_*`，`pow2_floor(gap)`，以及浮点转换 `from_secs_f32` / `try_from_secs_f64/f32` / `as_secs_f32` / `mul_f64/f32` / `div_f64/f32` / `div_duration_f64/f32` 与 `TryFromFloatSecsError`；原有 `from_secs_f64` 保持 1.3.0 的截断/饱和语义
  - `Stopwatch`：无时钟源的全 `const` 纯累计秒表（`new` / `start` / `tick` / `stop` / `elapsed` / `reset` / `is_running`），`no_std` 可用
  - `Sleep`（`std` only）与 `src/sleep.rs` 的 `win32` 高分辨率可等待计时器实现与 1.3.1 主线一致，仅模块文档多两处指向 `Stopwatch` / `Timer` 的说明；公开签名不出现 `std` 类型
  - `Timer<const CAP>`（`std` only）：两级定时调度器，墙钟定远期、单调时钟管 `NEAR_WINDOW_MS = 1 << 26` 近端窗口，每次只处理最早到期者；L1 休眠收敛为三档 `L1_TIERS = [16, 20, 24]`（`2^16` ≈ 65.5 s 分钟心跳、`2^20` ≈ 17.5 min、`2^24` ≈ 4.66 h 视界重建，`NEAR_WINDOW_MS = 4 × 2^24`），按剩余减半落档，`countdown_ms` / `countdown_ms_with` 的 `2^n` 档位读数不小于实际休眠步长，触发前复核墙钟防回拨误触发；`Timer::tick()` 内部复用 `Sleep`
- **文档独立维护**：README.md / readme_cn.md / INTRO_MSDN.md / CHANGES_VS_V1.0.0.md 与 `src/lib.rs` 文档按夜版代码实际形态独立维护——保留 1.3.1 的废弃与迁移说明，同时把 `Stopwatch`、`Timer`、`pow2_floor`、`Sleep` 与 `Timer` 的 `std` 依赖、纯 `no_std` 下仍可用的夜版扩展一并写清，不与主线文档互相覆盖。
- **验证**：`--all-features` 175 单元 + 7 doc 全通过，`--no-default-features` 等 feature 矩阵与 `cargo doc --no-deps` 零告警。遵循约定，仅推送 `origin/nightly`，不触碰 `origin/master`。
