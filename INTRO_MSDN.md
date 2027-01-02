# const-time：编译期算完，运行时零开销

> 零依赖、no_std、全 const 的 Rust 日期时间库。时区即类型，日期运算可在编译期完成。

- crates.io：<https://crates.io/crates/const-time>
- docs.rs：<https://docs.rs/const-time>
- GitHub：<https://github.com/liuyuan77/const-time>
- 当前分支：**`1.3.1-nightly`**（与已发布 `1.3.1` API 兼容，含额外夜版增量）；1.3.0 已废弃，依赖请固定 `"1.3.1"`（勿写 `"1.3"`），旧 API 可固定 `"1.2.2"`
- MSRV：Rust 1.70

## 为什么选 const-time

- **编译期完成**：构造、字段读取、运算、时区转换全部是 `const fn`，结果可以直接写进 `const` 常量，运行时零开销。
- **时区即类型**：`DateTime<const OFFSET_MS: i64>` 把时区偏移作为参数，编译期保证时区正确，不需要运行时查表。
- **单一 i64 存储**：内部就是一个毫秒整数，基准点为 `2000-03-01 00:00:00.000`（目标时区当地读数），拷贝即赋值。
- **物理与历法分离**：`Duration` 是精确毫秒，`Period` 是按日历计算的年月；一个月有 28～31 天，不会被当成固定毫秒数。
- **星期几与 ISO 周 O(1)**：以显式常量 `DateTime::WEEK_ANCHOR`（当地 `2000-02-28 00:00:00.000`，周一）为锚点，`weekday(self) -> i64`（`0..=6`，0 = 周一）与 `iso_ywd(self) -> (iso_year, week, iso_day)` 在 `i64` 毫秒域取余/整除直接得出；全 `i64` 口径、无枚举、全 const、无查表；`iso_day` 为 ISO 标准 `1..=7`（`= weekday() + 1`），与 O(1) 逆构造 `from_iso_ywd(iso_year, week, iso_day)` 严格互逆。
- **时间与内存开销极小**：核心运算全为 O(1)——无循环、无递归、零堆分配；`DateTime` 仅 8 字节，`TimeRange` 16 字节，唯一的静态表 96 字节。
- **单次等待 Sleep（需 `std`）**：单调时钟锚点，可轮询可阻塞，公开签名只用 `Duration` / `i64`；按 `2^24 ms` 分段规避 Windows `INFINITE` 回退，`win32` 下可用 Win10 1803+ 高分辨率可等待计时器，失败自动回退。
- **零依赖、no_std**：核心只依赖 `core`；`std` 只用于 `now()`、`String` 格式化、`Sleep` 与 `Timer`，另有 Windows 平台 `win32` 优化（夜版 `Stopwatch`、`pow2_floor` 与 `Duration` 扩展在纯 `no_std` 下可用）。
- **夜版增量（`1.3.1-nightly`）**：`Duration` 对齐 `std::time::Duration`（同类型单位常量、亚毫秒构造与宽读数、`abs_diff`、`checked_*` / `saturating_*`、浮点转换、`pow2_floor`）；无时钟源全 `const` 累计秒表 `Stopwatch`；两级定时调度器 `Timer`（L1 三档 `[16, 20, 24]`，近端窗口 `1 << 26`，每次只触发最早到期者，`tick` 复用 `Sleep`）。
- **小而可审计**：代码量小、模块直接、无宏魔法、无第三方依赖。

## 安装

```toml
[dependencies]
const-time = "1.3.1"
```

纯 `no_std` 构建：

```toml
[dependencies]
const-time = { version = "1.3.1", default-features = false }
```

使用 `1.3.1-nightly` 增量（尚未发布到 crates.io）：

```toml
const-time = { git = "https://github.com/liuyuan77/const-time.git", branch = "nightly" }
```

## 30 秒上手

```rust
use const_time::{BeijingDateTime, Duration, Period};

const DT: BeijingDateTime = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30);
assert_eq!(DT.ymd_hms(), (2026, 7, 11, 14, 30, 0, 0));

const NEXT: BeijingDateTime = DT.cross(Period::from_months(3));
assert_eq!(NEXT.to_date_string(), "2026-10-11");

const LATER: BeijingDateTime = DT.add(Duration::from_hours(5));
assert_eq!(LATER.subday_hour(), 19);
```

`no_std` 下用字节日期 API 替代 `String` 格式化：

```rust
assert_eq!(DT.to_iso_date(), Some(*b"2026-07-11"));
assert_eq!(NEXT.to_compact_date(), Some(*b"20261011"));
```

## 三种构建模式

| 模式 | 配置 | 能力 |
| --- | --- | --- |
| 默认 `std` | `const-time = "1.3.1"` | `now()` 走 `SystemTime`，提供 `String` 格式化 API、`Sleep` 与 `Timer`（夜版） |
| 纯 `no_std` | `default-features = false` | 无 `now()`、无 `String` API、无 `Sleep` / `Timer`；全部 const 运算、时区转换、字节日期 API 与夜版 `Stopwatch` / `pow2_floor` / `Duration` 扩展可用 |
| `no_std` + Win32 | `features = ["win32"]` | Windows 下用 `GetSystemTimePreciseAsFileTime` 取当前时间，`Sleep` 可用 Win10 1803+ 高分辨率计时器，零依赖 |

Windows 目标上 `std` 与 `win32` 同时开启时 `win32` 优先（`now()` 走 Win32 高精度时钟）；`win32` 仅支持 Windows 目标。

## 示例

仓库自带四个可运行示例：

```bash
cargo run --example const_magic   # 编译期计算：提醒、季度推算、倒计时、时区转换
cargo run --example basics        # 构造、读取、运算、区间、星期几与 ISO 周
cargo run --example timezones     # 北京 / UTC / 纽约 / 印度 / 东京，含跨日换算
cargo run --example dates_bytes   # 字节日期、扩展年份、往返解析
```

## 一句话总结

**编译期算完，运行时零开销 —— 零依赖、no_std、全 const 的 Rust 日期时间库。**
