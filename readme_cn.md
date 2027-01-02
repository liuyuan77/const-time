# const-time

[![crates.io](https://img.shields.io/crates/v/const-time.svg)](https://crates.io/crates/const-time) [![docs.rs](https://docs.rs/const-time/badge.svg)](https://docs.rs/const-time) [![license](https://img.shields.io/crates/l/const-time.svg)](https://github.com/liuyuan77/const-time/blob/master/LICENSE)

零依赖、全 `const` 的日期时间库。

目前已具备生产级使用条件：零依赖、代码量小且易于审计，const 计算行为确定。

> **当前是 `1.3.1-nightly` 分支**：与已发布的 `1.3.1` API 完全兼容（含 `from_iso_ywd` 与 ISO `1..=7` 星期口径），额外提供对齐 `std::time::Duration` 的非破坏性扩展，以及 `Stopwatch`、`Sleep`、`pow2_floor`、`Timer`。详见[夜版增量（`1.3.1-nightly`）](#夜版增量131-nightly)。

> **1.3.0 已废弃。** 其中的 `*_of_*` 命名、deprecated 旧名与 `Weekday<OFFSET_MS>` 枚举均在 1.3.1 取消。依赖请固定写 `"1.3.1"`，**不要写 `"1.3"`**（仍可能解析到废弃的 1.3.0）；详见[从 1.2.x 及废弃的 1.3.0 迁移](#从-12x-及废弃的-130-迁移)。若需沿用旧 API，请固定 `"1.2.2"`。

已在 Windows 环境下完整测试通过；其他环境尚未验证。

和 `chrono`、`time` 这类库不同，`const-time` 从零设计，目标是**代码干净、实现简洁、总量小，并符合 Rust 习惯**：

- **小而清晰**：整体代码量小、模块直接，易于阅读、审计和嵌入。
- **符合 Rust 习惯**：使用 const 泛型、运算符重载和常见 trait 约定；不依赖宏或特殊抽象。
- **零依赖**：只依赖 Rust 标准库，不引入 chrono / time / num-traits。
- **全 const**：构造、字段读取、运算、格式化基本都是 `const fn`，可写进 `const` 常量。
- **时区即类型**：时区是 const 泛型参数 `DateTime<const OFFSET: i64>`，编译期保证时区正确，运行时零开销。
- **单一 i64 存储**：内部就是一个毫秒整数，基准点为 `2000-03-01 00:00:00.000`（当地时区），拷贝即赋值。
- **时间与内存开销极小**：核心操作全部 **O(1)**——无循环、无递归、无堆分配；`DateTime` 仅 **8 字节**，`TimeRange` **16 字节**，全库唯一静态查找表 96 字节。
- **星期几与 ISO 周 O(1) 推算**：以显式常量日期 `DateTime::WEEK_ANCHOR`（本地 `2000-02-28 00:00:00.000`，周一）为零点，`weekday(self) -> i64`（`0..=6`，0 = 周一）与 `iso_ywd(self) -> (iso_year, week, iso_day)` 统一由 `self.diff(Self::WEEK_ANCHOR)` 在 `i64` 毫秒域算出（取余得星期、整除得周序号）；全 `i64` 口径、无枚举、无查表；`iso_day` 遵循 ISO 标准 `1..=7`（`= weekday() + 1`），与 O(1) 逆构造 `from_iso_ywd(iso_year, week, iso_day)` 严格互逆。
- **物理时间与历法时间分离**：`Duration`（毫秒，精确）与 `Period`（历法年月，按日历精确）各司其职。一个月有 28–31 天，不会被当作固定毫秒数。
- **单次等待 `Sleep`（需 `std`）**：内部用私有单调 `Instant` 锚点，可轮询（`is_done` / `remaining`）也可阻塞（`wait`），公开 API 不暴露 `std` 类型；`wait()` 按 `2^24 ms` 分段规避 Windows `INFINITE` 回退，`win32` 下在 Win10 1803+ 使用线程局部复用的高分辨率可等待计时器，失败自动回退。

## 核心卖点：编译期算完，运行时零开销

日期构造、运算与时区转换都可在**编译期**完成，直接写进 `const` 常量：

```rust
use const_time::{BeijingDateTime, Duration, Period};

const DT: BeijingDateTime = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30);
assert_eq!(DT.ymd_hms(), (2026, 7, 11, 14, 30, 0, 0));

const NEXT: BeijingDateTime = DT.cross(Period::from_months(3));
assert_eq!(NEXT.to_date_string(), "2026-10-11");

const LATER: BeijingDateTime = DT.add(Duration::from_hours(5));
assert_eq!(LATER.subday_hour(), 19);
```

完整演示见 `cargo run --example const_magic`：提醒时间、季度推算、倒计时、时区转换、编译期日期字节。

## 统一基准点

`from_duration()` 与 `from_period()` 都从同一个基准点起算：**目标时区的 `2000-03-01 00:00:00.000`**。`from_duration()` 把它当作精确毫秒偏移，`from_period()` 把 2000 年 3 月当作第 0 月。如果要直接写绝对年月日，请用 `from_ymd()`。

## 1.0 范围

核心类型 `DateTime`、`Duration`、`Period`、`TimeRange`、`Timezone` 及其构造、运算、时区转换纳入 1.0 稳定性承诺。`Sleep`（需 `std`）是较新的运行时辅助类型，同样不在 1.0 稳定性承诺内；`1.3.1-nightly` 的 `Stopwatch`、`Timer`、`pow2_floor` 及 `Duration` 扩展也一并不在 1.0 稳定性承诺内。字符串/字节转换扩展（`src/datetime.rs` 中的 `to_iso_string()`、`to_date_string()`；`src/datetime_string.rs` 中的 `to_iso_date()`、`from_compact_date()` 等）功能可用且已测试，但**暂不纳入 1.0 API 稳定性承诺**，后续版本可能调整细节；这不影响当前使用。no_std 下 `String` 版方法完全不实现（见下方 Cargo features）。

## 安装

```toml
[dependencies]
const-time = "1.3.1"   # 精确 1.3.x；不要写 "1.3"（可能解析到已废弃的 1.3.0）
# 若继续沿用 1.2.x API：const-time = "1.2.2"
```

在 `1.3.1-nightly` 尚未发布到 crates.io 前，使用夜版增量：

```toml
const-time = { git = "https://github.com/liuyuan77/const-time.git", branch = "nightly" }
```

## 从 1.2.x 及废弃的 1.3.0 迁移

`1.3.0` 曾引入 `Weekday<OFFSET_MS>` 与 `*_of_*` 子单位命名；`1.3.1` 已全部取消，全库收口到纯 `i64` 与 `sub<更大单位>_<子单位>` 命名（对齐标准库 `Duration::subsec_*`）。**`1.3.0` 已废弃**，建议直接从 `1.2.2` 升到 `1.3.1`。

**1.3.1 相对 1.2.x 的新增：**

- O(1) 星期几与 ISO 周，全部在 `i64` 毫秒域完成：`DateTime::WEEK_ANCHOR`（本地 `2000-02-28`，周一）、`weekday(self) -> i64`（`0..=6`，0 = 周一）、`iso_ywd(self) -> (iso_year, week, iso_day)`（`week` 为 `1..=52/53`，`iso_day` 按 ISO 8601 为 `1..=7`），以及严格互逆的 `from_iso_ywd(iso_year, week, iso_day)`；无枚举、无查表。
- `Duration::ZERO`、`Duration::MIN`、`Duration::MAX`（可在 `const` 中使用的 `i64` 毫秒边界常量）。
- 标量运算符补齐：`i64 * Duration`、`MulAssign<i64>`、`DivAssign<i64>`。
- `Sleep`（需 `std`）：单调时钟单次等待，可轮询可阻塞，`2^24 ms` 分段，`win32` 下可用 Win32 高分辨率可等待计时器。
- 复杂度与资源占用承诺（见下文性能章节）：核心全 O(1)、`DateTime` 仅 8 B、唯一静态表 96 B。

**方法改名 / 取消对照（1.2.x → 1.3.1）：**

| 类型 | 1.2.x | 1.3.1 | 范围 |
| --- | --- | --- | --- |
| `DateTime` | `month()` / `with_month()` | `subyear_month1()` / `with_subyear_month1()` | `1..=12` |
| `DateTime` | `day()` / `with_day()` | `submonth_day1()` / `with_submonth_day1()` | `1..=31` |
| `DateTime` | `hour()` / `with_hour()` | `subday_hour()` / `with_subday_hour()` | `0..=23` |
| `DateTime` | `minute()` / `with_minute()` | `subhour_minute()` / `with_subhour_minute()` | `0..=59` |
| `DateTime` | `second()` / `with_second()` | `subminute_second()` / `with_subminute_second()` | `0..=59` |
| `DateTime` | `millis()` / `with_millis()` | `subsecond_millis()` / `with_subsecond_millis()` | `0..=999` |
| `Duration` | `hour()` / `with_hour()` | `subday_hour()` / `with_subday_hour()` | `0..=23` |
| `Duration` | `minute()` / `with_minute()` | `subhour_minute()` / `with_subhour_minute()` | `0..=59` |
| `Duration` | `second()` / `with_second()` | `subminute_second()` / `with_subminute_second()` | `0..=59` |
| `Duration` | `millis()` / `with_millis()` | `subsecond_millis()` / `with_subsecond_millis()` | `0..=999` |
| `Period` | `month()` / `with_month()` | `subyear_month()` / `with_subyear_month()` | `0..=11` |
| `Period` | `remaining_months_in_quarter()` | `subquarter_month()` | `0..=2` |
| `Period` | `remaining_months()` | *取消*（与 `subyear_month()` 完全等价） | — |

`DateTime::year()` / `with_year()`、`ymd()`、`ymd_hms()`、`from_ymd()`，以及全部 `from_*` / `as_*` / 链式偏移方法保持不变。1.3.1 不保留 deprecated 兼容别名：1.3.0 的 `*_of_*` 命名、4 个 deprecated 旧名与 `Weekday<OFFSET_MS>` 枚举均已移除（`iso_ywd()` 第三个分量改为 `i64`，等于 `weekday() + 1`）。

**后缀 `1` 约定：** 仅当同一 `sub*` 体系存在 0-based 与 1-based 两个版本时，1-based 一侧带后缀 `1`，共 4 个 `DateTime` 方法（`subyear_month1`、`with_subyear_month1`、`submonth_day1`、`with_submonth_day1`）；其余 `sub*` 与 `weekday()` 均为 base0（`year()` 采用虚拟 0 年，也按 base0）；`from_ymd` / `ymd` / `iso_ywd` / `from_iso_ywd` 依公历或 ISO 标准的 1-based 定义，不加后缀。

`1.3.1-nightly` 分支完整保留上述 1.3.1 API，并额外提供下文的[夜版增量](#夜版增量131-nightly)。

## Cargo features / no_std

本库核心是 `no_std` 的。只有四处依赖标准库——`now()`、`String` 格式化、`Sleep` 和 `Timer`，均由 `std` feature 统一隔离：

| Feature | 默认 | 作用 |
| --- | --- | --- |
| `std` | ✅ | `now()` 走 `SystemTime`，提供 `String` 格式化 API，并启用 `Sleep` 与 `Timer` |
| `win32` | ❌ | Win32 平台优化：Windows 下用 `GetSystemTimePreciseAsFileTime` 替换时钟实现，并为 `Sleep` 启用高分辨率可等待计时器（零第三方依赖），与 `std` 同开时优先 |
| `tz-beijing` | ✅ | 仅让 `Default*` 别名的默认时区取北京时间（UTC+8）；库本身仍用时区泛型参数 |
| `tz-utc` | ❌ | 默认时区取 UTC；与 `tz-beijing` 同时开启时本项优先 |

```toml
# 纯 no_std：只有 core，即「无当前时间、无 String」版本
const-time = { version = "1.3.1", default-features = false }

# no_std + Windows 下取当前时间（零依赖 Win32 FFI）
const-time = { version = "1.3.1", default-features = false, features = ["win32"] }
```

纯 `no_std` 下 `now()`、`Sleep`、`Timer` 和三个 `*_string()` 方法都不存在。这是刻意的：这些运行时/格式化辅助本就不在 1.0 稳定性承诺内，no_std 下完全不实现不会给后续接口演进留包袱。其余功能全部可用——包括所有 const 运算、时区转换、夜版的 `Stopwatch` / `pow2_floor` / `Duration` 扩展，以及 `datetime_string.rs` 中的字节数组日期 API（`to_compact_date()`、`to_iso_date()`、`to_iso_date_ext::<N>()`、`from_compact_date()`、`from_iso_date_ext()`）。Windows 目标上 `std` 与 `win32` 同时开启时，`win32` 优先（`now()` 走 Win32 高精度时钟）。

## 快速上手

```rust
use const_time::{BeijingDateTime, Duration, Period, Timezone, UtcDateTime};

// 1) 绝对时间
let dt = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30).s(15).ms(500);
assert_eq!(dt.ymd_hms(), (2026, 7, 11, 14, 30, 15, 500));
assert_eq!(dt.to_iso_string(), "2026-07-11T14:30:15.500+08:00");

// 2) 编译期常量
const D: BeijingDateTime = BeijingDateTime::from_ymd(2026, 7, 11);
const LATER: BeijingDateTime = D.add(Duration::from_days(5));
const DIFF: Duration = LATER.diff(D);
assert_eq!(DIFF.as_days(), 5);

// 3) 历法偏移（按日历精确计算，实际天数随 28–31 天月长变化）
let next = D + Period::from_months(3);
assert_eq!(next.to_date_string(), "2026-10-11");

// 4) 时区转换
let utc: UtcDateTime = dt.to_timezone();
assert_eq!(utc.subday_hour(), 6); // 北京 14:00 → UTC 06:00
assert_eq!(Timezone::BEIJING, 8 * 3600 * 1000);

// 5) 区间 [start, end)
use const_time::TimeRange;
let r = TimeRange::new(D, D.add(Duration::from_days(1)));
assert!(r.contains(D));
assert!(!r.contains(D.add(Duration::from_days(1))));
```

## 单次等待 Sleep（需 `std`）

```rust
use const_time::{Duration, Sleep};

let s = Sleep::from_millis(20);
assert!(!s.is_done());
s.wait();
assert_eq!(s.remaining(), Duration::ZERO);
```

`Sleep` 用私有单调 `std::time::Instant` 锚点，不受墙钟校时影响，公开签名只用 `Duration` / `i64`。`wait()` 按 `2^24 ms` 分段并在每次醒来后复核剩余时间；`win32` 下在 Win10 1803+ 使用线程局部复用的高分辨率可等待计时器，不可用时回退 `std::thread::sleep`。

## 可运行示例

仓库 `examples/` 目录提供四个完整案例，直接运行即可看到输出：

```bash
cargo run --example basics        # 构造、读取、运算、区间
cargo run --example const_magic   # 先看这个：编译期计算，运行时零开销
cargo run --example timezones     # 时区转换、半小时时区、跨日换算
cargo run --example dates_bytes   # const 字节日期、扩展年份、往返解析
```

- **basics**：三种构造方式、字段读取、精确/历法偏移、时间区间 `[start, end)`
- **const_magic（先看这个）**：全 `const` 常量（提醒时间、季度推算、倒计时、时区转换、编译期日期字节）
- **timezones**：北京 ↔ UTC ↔ 纽约 ↔ 印度(UTC+5:30) ↔ 东京，含跨日换算
- **dates_bytes**：`YYYYMMDD` / `YYYY-MM-DD` / 扩展年份字节，含公元前负年与往返解析

> 注意：`from_period` 的参数是「相对基准点 2000-03 的月数」，不是绝对年月。要构造绝对日期请用 `from_ymd(y, m, d)`，或先减去基准 `Period::from_years(2000).m(3)`。
>
> `cross()` 会保留月内偏移。例如非闰年 1 月 31 日加 1 个月会到 3 月 3 日，因为 2 月只有 28 天。这是按日历规则精确计算，不是误差。

## 类型一览

| 类型 | 含义 | 内部表示 |
| --- | --- | --- |
| `DateTime<OFFSET>` | 时间点 | `Duration`（毫秒，相对 2000-03-01） |
| `Duration` | 精确时长 | `i64` 毫秒 |
| `Period` | 历法时段 | `i64` 月数 |
| `TimeRange<OFFSET>` | 左闭右开区间 | 两个 `DateTime` |
| `Timezone` | 时区偏移常量 | `i64` 毫秒 |
| `Sleep`（需 `std`，夜版） | 本地单次等待 | 私有 `std::time::Instant` 锚点 |
| `Stopwatch`（夜版） | 无时钟源纯累计秒表 | `i64` 已过毫秒 + 运行状态 |
| `Timer<CAP>`（需 `std`，夜版） | 两级定时任务调度 | 容量为 `CAP` 的墙钟 / 单调槽位数组 |

常用别名：`BeijingDateTime` / `UtcDateTime` / `BeijingTimeRange` / `UtcTimeRange`，以及 `BEIJING_OFFSET_MS`。

**核心模型是当地时间，不绑定具体时区：** `DateTime<const OFFSET_MS: i64>` 内部存的是泛型参数 `OFFSET_MS` 指定时区的本地读数，库本身不固定到任何具体时区。任意时区都用 `DateTime<{ Timezone::XXX }>` 直接表达，不受 feature 影响。

**默认时区（便利别名）：** `DefaultDateTime` / `DefaultTimeRange` / `DEFAULT_OFFSET_MS` / `Timezone::DEFAULT` 只是选中一个「默认时区」：默认（`tz-beijing`）取北京时间（UTC+8），开启 `tz-utc` 后取 UTC，`tz-utc` 与 `tz-beijing` 同时开启时 `tz-utc` 优先。它仅决定这些 `Default*` 别名的时区，不改变上面的核心模型。全部别名在所有 feature 组合下都可用，包括纯 `no_std`；外部程序可用 `Timezone::DEFAULT`（等于 `DEFAULT_OFFSET_MS`）直接取毫秒偏移。

```rust
use const_time::{Timezone, DEFAULT_OFFSET_MS, DefaultDateTime};
assert_eq!(Timezone::DEFAULT, DEFAULT_OFFSET_MS);
const DT: DefaultDateTime = DefaultDateTime::from_ymd(2026, 7, 11);
```

```toml
# 默认时区切到 UTC（两个 tz feature 同时开启时 tz-utc 优先）
const-time = { version = "1.3.1", features = ["tz-utc"] }
```

## 夜版增量（`1.3.1-nightly`）

在 1.3.1 之上的非破坏性 std 对齐扩展，仍保持单 `i64` 毫秒表示（无枚举类型、无 128 位时长结构体）：

- 同类型单位常量：`MILLISECOND`、`SECOND`、`MINUTE`、`HOUR`、`DAY`、`WEEK`
- 亚毫秒构造（`from_micros` / `from_nanos` / `from_nanos_u128`，截断到 ms）与宽读数（`as_micros` / `as_nanos` → `i128`）
- `abs_diff`、`checked_*` / `saturating_*`（全 `i64` 有符号语义，与 `Mul<i64>` / `Div<i64>` 一致）
- `from_secs_f32`、`try_from_secs_f64/f32`（ties-to-even，拒绝负值/非有限/溢出）、`as_secs_f32`、`mul/div_f64/f32`、`div_duration_f64/f32`、`TryFromFloatSecsError`
- `Stopwatch`：无时钟源的纯累计秒表（全 `const` 的 `start`/`tick`/`stop`/`reset`，由调用方喂入经过时长，不依赖 `std` 或任何时钟源）
- `Sleep`（需 `std`）：单次本地等待，内部持有私有 `Instant` 锚点，提供 `new` / `from_millis` / `reset` / `is_done` / `remaining` / `elapsed` / `wait`；公开签名只用 `Duration` / `i64`，`wait` 按 `2^24 ms` 分段规避 Windows `INFINITE` 回退；Windows 上开启 `win32`（Win10 1803+）改用线程局部复用的高分辨率可等待计时器，零第三方依赖，失败自动回退（见[单次等待 Sleep](#单次等待-sleep需-std)）
- `pow2_floor(gap)`：`const fn` 向下量化到不超过 `gap` 的最大 2 的幂，无整数除法、`no_std` 可用，倒计时与休眠阶梯共用
- `Timer`（需 `std`）：两级定时调度器，墙钟定远期先后、进入 `NEAR_WINDOW_MS = 1 << 26`（约 18.6 小时）切单调时钟精确计时，每次只处理最早到期的任务；L1 休眠只取三档 `L1_TIERS = [16, 20, 24]`（`2^16` = 65.5 s 分钟心跳 / `2^20` = 17.5 min / `2^24` = 4.66 h 视界重建），按剩余减半落档，`NEAR_WINDOW_MS = 4 × 2^24` 即 4 个视界周期滚动覆盖 L1 门槛；`add_with_tier` / `add_datetime_with_tier` / `add_after_with_tier` 声明的粒度向下对齐到这三档；`countdown_ms` / `countdown_ms_with` 的 `2^n` 档位读数始终不小于实际休眠步长，触发前复核墙钟防回拨误触发

原有 `from_secs_f64` 沿用 1.3.0 的截断/饱和语义；需要 std 语义请用 `try_from_secs_f64`。

## 设计约定

- 构造与取值用全写：`from_ymd` / `from_millis` / `as_days`
- 链式偏移用 SI 单位符号：`.d()` `.h()` `.min()` `.s()` `.ms()`，以及历法的 `.y()` `.m()`
- 月份穿越按 400 年周期精确计算，含闰年规则；`cross()` 按日历规则精确偏移年月，保留月内偏移，因此实际经过天数取决于目标月份长度（28–31 天），不是误差
- 支持 `+`/`-` 运算符重载、`Sum`、const 比较（`lt` / `le` / `eq`）

## 性能与资源占用

**时间开销——核心操作全部 O(1)。** 构造、字段读取、`split()`、运算、时区转换、比较与区间判断都是常数时间整数运算：

| 操作 | 复杂度 | 实际步骤 |
| --- | --- | --- |
| `from_duration` / `add` / `sub` / `diff` / 比较 / `to_timezone` | O(1) | 一次 `i64` 加、减或比较 |
| `from_period` | O(1) | 一次除 4800 取整取余 + 查 12 项 `MONTH_DAYS` 表 |
| `split()`（`year` / `month` / `day` / `ymd` 的基础） | O(1) | 平均月估算 + 最多两次 `from_period`；无循环、无递归 |
| `ymd_hms` / `cross` / `with_*` | O(1) | 一次 `split` + 常数次取模 |
| `Duration` / `Period` / `TimeRange` | O(1) | 单个 `i64` / 两次比较 |
| `to_compact_date` / `to_iso_date` / `from_compact_date` | O(1) | 定长，年份数字手写展开 |
| `to_iso_date_ext::<N>` | O(N)，`N ≤ 16` | 栈上定长缓冲；年份位数有界（≤ 10） |
| `from_iso_date_ext::<N>` | O(N) | 单遍扫描输入字节，线性即最优；年份数字满 20 位即提前返回 |
| `now()` | O(1) | 一次系统调用（或 Win32 时钟读取） |
| `Sleep::wait()`（需 `std`） | O(ceil(ms / 2^24)) | 有界分段单调等待，不涉及历法计算 |
| `Timer::poll_with()`（需 `std`，夜版） | O(CAP) | 每次调用至多扫描每层 `CAP` 个槽位 |

所有历法计算均无循环，为查表与算术。库内的循环都有界：ISO 字节字符串工具（`to_iso_date_ext` / `from_iso_date_ext`，≤ 20 位数字）、`Sleep::wait()`（每段 `2^24 ms`）与 `Timer` 的槽位扫描（每层 `CAP` 个槽位）。唯一的堆分配是 `std` 下 `to_*_string()` 返回的那个 `String`。

**内存占用——最小可行表示。** 核心 API 零堆分配、零引用计数、零动态容器：

| 类型 / 数据 | 大小 | 说明 |
| --- | --- | --- |
| `DateTime<OFFSET>` | **8 B** | 一个 `i64` 毫秒读数，`Copy` |
| `Duration` / `Period` | **8 B** | 一个 `i64` |
| `TimeRange<OFFSET>` | **16 B** | 两个 `DateTime` |
| `Timezone` | **0 B** | 零大小类型，全部偏移都是关联常量 |
| 字节日期缓冲 | ≤ 16 B | 栈上 `[u8; N]` |
| 只读静态表 | 96 B | `MONTH_DAYS: [i64; 12]`，全库唯一静态数据 |

以 `i64` 毫秒时间点建模，8 字节已是理论下限——时间与空间都接近该模型下的最小开销。

## 许可

MIT
