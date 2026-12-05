# const-time

[![crates.io](https://img.shields.io/crates/v/const-time.svg)](https://crates.io/crates/const-time) [![docs.rs](https://docs.rs/const-time/badge.svg)](https://docs.rs/const-time) [![license](https://img.shields.io/crates/l/const-time.svg)](https://github.com/liuyuan77/const-time/blob/master/LICENSE)

零依赖、全 `const` 的日期时间库。

目前已具备生产级使用条件：零依赖、代码量小且易于审计，const 计算行为确定。

已在 Windows 环境下完整测试通过；其他环境尚未验证。

和 `chrono`、`time` 这类库不同，`const-time` 从零设计，目标是**代码干净、实现简洁、总量小，并符合 Rust 习惯**：

- **小而清晰**：整体代码量小、模块直接，易于阅读、审计和嵌入。
- **符合 Rust 习惯**：使用 const 泛型、运算符重载和常见 trait 约定；不依赖宏或特殊抽象。
- **零依赖**：只依赖 Rust 标准库，不引入 chrono / time / num-traits。
- **全 const**：构造、字段读取、运算、格式化基本都是 `const fn`，可写进 `const` 常量。
- **时区即类型**：时区是 const 泛型参数 `DateTime<const OFFSET: i64>`，编译期保证时区正确，运行时零开销。
- **单一 i64 存储**：内部就是一个毫秒整数，基准点为 `2000-03-01 00:00:00.000`（当地时区），拷贝即赋值。
- **物理时间与历法时间分离**：`Duration`（毫秒，精确）与 `Period`（历法年月，按日历精确）各司其职。一个月有 28–31 天，不会被当作固定毫秒数。

## 核心卖点：编译期算完，运行时零开销

日期构造、运算与时区转换都可在**编译期**完成，直接写进 `const` 常量：

```rust
use const_time::{BeijingDateTime, Duration, Period};

const DT: BeijingDateTime = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30);
assert_eq!(DT.ymd_hms(), (2026, 7, 11, 14, 30, 0, 0));

const NEXT: BeijingDateTime = DT.cross(Period::from_months(3));
assert_eq!(NEXT.to_date_string(), "2026-10-11");

const LATER: BeijingDateTime = DT.add(Duration::from_hours(5));
assert_eq!(LATER.hour(), 19);
```

完整演示见 `cargo run --example const_magic`：提醒时间、季度推算、倒计时、时区转换、编译期日期字节。

## 统一基准点

`from_duration()` 与 `from_period()` 都从同一个基准点起算：**目标时区的 `2000-03-01 00:00:00.000`**。`from_duration()` 把它当作精确毫秒偏移，`from_period()` 把 2000 年 3 月当作第 0 月。如果要直接写绝对年月日，请用 `from_ymd()`。

## 1.0 范围

核心类型 `DateTime`、`Duration`、`Period`、`TimeRange`、`Timezone` 及其构造、运算、时区转换纳入 1.0 稳定性承诺。`src/datetime_string.rs` 中的字符串转换/解析扩展（`to_iso_string()`、`to_date_string()`、`from_*_date()` 等）功能可用且已测试，但**暂不纳入 1.0 API 稳定性承诺**，后续版本可能调整细节；这不影响当前使用。

## 安装

```toml
[dependencies]
const-time = "1.0"
```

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
assert_eq!(utc.hour(), 6); // 北京 14:00 → UTC 06:00
assert_eq!(Timezone::BEIJING, 8 * 3600 * 1000);

// 5) 区间 [start, end)
use const_time::TimeRange;
let r = TimeRange::new(D, D.add(Duration::from_days(1)));
assert!(r.contains(D));
assert!(!r.contains(D.add(Duration::from_days(1))));
```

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

常用别名：`BeijingDateTime` / `UtcDateTime` / `BeijingTimeRange` / `UtcTimeRange`，以及 `BEIJING_OFFSET_MS`。

## 设计约定

- 构造与取值用全写：`from_ymd` / `from_millis` / `as_days`
- 链式偏移用 SI 单位符号：`.d()` `.h()` `.min()` `.s()` `.ms()`，以及历法的 `.y()` `.m()`
- 月份穿越按 400 年周期精确计算，含闰年规则；`cross()` 按日历规则精确偏移年月，保留月内偏移，因此实际经过天数取决于目标月份长度（28–31 天），不是误差
- 支持 `+`/`-` 运算符重载、`Sum`、const 比较（`lt` / `le` / `eq`）

## 许可

MIT
