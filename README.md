# const-time

[![crates.io](https://img.shields.io/crates/v/const-time.svg)](https://crates.io/crates/const-time) [![docs.rs](https://docs.rs/const-time/badge.svg)](https://docs.rs/const-time) [![license](https://img.shields.io/crates/l/const-time.svg)](https://github.com/liuyuan77/const-time/blob/master/LICENSE)

A zero-dependency, `const`-first date and time library for Rust.

It is production-ready: zero dependencies, a small auditable codebase, and deterministic `const` arithmetic.

> **This is the `1.3.1-nightly` branch:** API-compatible with the published `1.3.1` (including `from_iso_ywd` and ISO `1..=7` weekdays), plus non-breaking `std::time::Duration`-aligned additions, `Stopwatch`, `Sleep`, `pow2_floor`, and `Timer`. See [Nightly additions](#nightly-additions-131-nightly).

> **1.3.0 is deprecated.** Its `*_of_*` naming, deprecated legacy aliases, and the `Weekday<OFFSET_MS>` enum were removed in 1.3.1. Pin `"1.3.1"` — do **not** use `"1.3"`, which can still resolve to 1.3.0. See [Migration from 1.2.x and deprecated 1.3.0](#migration-from-12x-and-deprecated-130). If you need the previous API, pin `"1.2.2"`.

Fully tested on Windows; results on other platforms have not been verified yet.

Unlike `chrono`, `time`, and similar crates, `const-time` is designed from scratch around a **clean, concise, and idiomatic Rust codebase**:

- **Small and readable:** a compact total implementation with straightforward modules, easy to read, audit, and embed.
- **Idiomatic API:** const generics, operator overloading, and familiar Rust conventions; no macros or exotic abstractions.
- **Zero dependencies:** only the Rust standard library; no `chrono`, `time`, or `num-traits`.
- **Const-first:** construction, field access, arithmetic, and formatting are mostly `const fn`, so they can be used in `const` items.
- **Timezone as a type:** timezones are a const generic parameter, `DateTime<const OFFSET: i64>`, giving compile-time timezone correctness with no runtime overhead.
- **Single `i64` storage:** internally a millisecond timestamp relative to `2000-03-01 00:00:00.000` in the local timezone; copying is assignment.
- **Minimal time and memory:** every core operation is **O(1)** — no loops, no recursion, no heap allocation; `DateTime` is **8 bytes**, `TimeRange` **16 bytes**, and the only static table is 96 bytes.
- **Weekday & ISO week in O(1):** anchored at the explicit constant date `DateTime::WEEK_ANCHOR` (local `2000-02-28 00:00:00.000`, Monday), `weekday(self) -> i64` (`0..=6`, 0 = Monday) and `iso_ywd(self) -> (iso_year, week, iso_day)` compute from `self.diff(Self::WEEK_ANCHOR)` directly in the `i64` millisecond domain — remainder for the weekday, quotient for the ISO week number; plain `i64` throughout, no enum, no lookup table. `iso_day` follows ISO 8601 `1..=7` (`= weekday() + 1`), and `from_iso_ywd(iso_year, week, iso_day)` is its strict O(1) inverse.
- **Physical vs. calendar time:** `Duration` (exact milliseconds) and `Period` (exact calendar months) have distinct roles. A month has 28–31 days, so it is never treated as a fixed number of milliseconds.
- **Single-shot `Sleep` (`std` only):** monotonic `Instant` anchor, pollable (`is_done` / `remaining`) and blocking (`wait`), with no `std` types in its public API. `wait()` caps each step at `2^24 ms` to avoid the Windows `INFINITE` fallback; under `win32` on Windows 10 1803+ it uses a thread-local high-resolution waitable timer, falling back to `std::thread::sleep` on any failure.

## Why const-time

Dates, arithmetic, and timezone conversion can all be computed at **compile time** and stored in `const` items — zero runtime cost, zero dependencies:

```rust
use const_time::{BeijingDateTime, Duration, Period};

const DT: BeijingDateTime = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30);
assert_eq!(DT.ymd_hms(), (2026, 7, 11, 14, 30, 0, 0));

const NEXT: BeijingDateTime = DT.cross(Period::from_months(3));
assert_eq!(NEXT.to_date_string(), "2026-10-11");

const LATER: BeijingDateTime = DT.add(Duration::from_hours(5));
assert_eq!(LATER.subday_hour(), 19);
```

Run the full showcase with `cargo run --example const_magic` (reminders, quarter estimates, countdowns, timezone conversion, compile-time date bytes).

[中文文档](readme_cn.md)

## Epoch

Both `from_duration()` and `from_period()` are measured from the same epoch: **`2000-03-01 00:00:00.000` in the target timezone**. `from_duration()` treats it as an exact millisecond offset; `from_period()` treats March 2000 as month 0. Use `from_ymd()` when you want to specify an absolute date directly.

## 1.0 scope

The core types — `DateTime`, `Duration`, `Period`, `TimeRange`, `Timezone` — and their constructors, arithmetic, and timezone conversion are covered by the 1.0 stability commitment. `Sleep` (`std` only) is a newer runtime helper and is likewise outside the 1.0 stability commitment. All `1.3.1-nightly` additions (`Stopwatch`, `Timer`, `pow2_floor`, and the extended `Duration` API below) are also outside the 1.0 stability commitment. The string/byte conversion helpers (`to_iso_string()`, `to_date_string()` in `src/datetime.rs`; `to_iso_date()`, `from_compact_date()` etc. in `src/datetime_string.rs`) are functional and tested, but are **not yet covered by the 1.0 API stability guarantee**; their details may be adjusted in future releases. This does not affect current usage. Under `no_std`, the `String`-based helpers are not implemented at all (see Cargo features below).

## Installation

```toml
[dependencies]
const-time = "1.3.1"   # exact 1.3.x; do not write "1.3" (could resolve to deprecated 1.3.0)
# To stay on the last 1.2.x release instead: const-time = "1.2.2"
```

To use the `1.3.1-nightly` additions before they are published:

```toml
const-time = { git = "https://github.com/liuyuan77/const-time.git", branch = "nightly" }
```

## Migration from 1.2.x and deprecated 1.3.0

`1.3.0` introduced `Weekday<OFFSET_MS>` and `*_of_*` sub-unit names; `1.3.1` retracted all of those and unified the whole crate on plain `i64` with `sub<larger>_<unit>` names (aligned with std's `Duration::subsec_*`). **`1.3.0` is deprecated**; upgrading directly from `1.2.2` to `1.3.1` is recommended.

**New in 1.3.1 (over 1.2.x):**

- O(1) weekday / ISO week in the `i64` millisecond domain: `DateTime::WEEK_ANCHOR` (`2000-02-28`, local Monday), `weekday(self) -> i64` (`0..=6`, 0 = Monday), `iso_ywd(self) -> (iso_year, week, iso_day)` (`week` `1..=52/53`, `iso_day` `1..=7` per ISO 8601), and its strict inverse `from_iso_ywd(iso_year, week, iso_day)`. No enum, no lookup table.
- `Duration::ZERO`, `Duration::MIN`, `Duration::MAX` (const `i64`-ms bounds).
- Scalar operator symmetry: `i64 * Duration`, `MulAssign<i64>`, `DivAssign<i64>`.
- `Sleep` (`std` only): monotonic single-shot wait with polling and blocking APIs, `2^24 ms` chunking, and optional Win32 high-resolution timer under `win32`.
- Complexity / footprint guarantees documented below (O(1) core math, 8 B `DateTime`, 96 B static table).

**Renamed / removed methods (1.2.x → 1.3.1):**

| Type | 1.2.x | 1.3.1 | Range |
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
| `Period` | `remaining_months()` | *removed* (identical to `subyear_month()`) | — |

`DateTime::year()` / `with_year()`, `ymd()`, `ymd_hms()`, `from_ymd()`, and all `from_*` / `as_*` / chained-offset methods are unchanged. No deprecated compatibility aliases are kept: `1.3.0`'s `*_of_*` names, its four `#[deprecated]` aliases, and `Weekday<OFFSET_MS>` are all gone in `1.3.1` (`iso_ywd()` now returns `i64` as its third element, `= weekday() + 1`).

**Suffix `1` convention:** `1` marks the 1-based side only when a `sub*` family has both 0-based and 1-based variants — just four `DateTime` methods (`subyear_month1`, `with_subyear_month1`, `submonth_day1`, `with_submonth_day1`). All other `sub*` methods and `weekday()` are base0 (`year()` uses a virtual year 0, also base0); `from_ymd` / `ymd` / `iso_ywd` / `from_iso_ywd` follow calendar / ISO 1-based definitions without a suffix.

The `1.3.1-nightly` branch keeps all of the above and adds the [Nightly additions](#nightly-additions-131-nightly) below.

## Cargo features / no_std

The crate is `no_std` at its core. Only four things depend on the standard library — `now()`, `String` formatting, `Sleep`, and `Timer` — and all are gated behind `std`:

| Feature | Default | Effect |
| --- | --- | --- |
| `std` | ✅ | `now()` via `SystemTime`, `String` formatting APIs, `Sleep`, and `Timer` |
| `win32` | ❌ | Win32 platform optimization: on Windows, swaps in a Win32-backed clock (`GetSystemTimePreciseAsFileTime`) and a high-resolution waitable timer for `Sleep` (zero third-party deps); takes priority over `std` when both are enabled |
| `tz-beijing` | ✅ | Default timezone = Beijing (UTC+8) for the `Default*` aliases only; the library itself still uses the timezone generic parameter |
| `tz-utc` | ❌ | Default timezone = UTC; takes priority when both `tz-*` features are enabled |

```toml
# Pure no_std — core only; this is the "no wall-clock, no String" build
const-time = { version = "1.3.1", default-features = false }

# no_std + now() on Windows (zero-dependency Win32 FFI)
const-time = { version = "1.3.1", default-features = false, features = ["win32"] }
```

In pure `no_std`, neither `now()`, `Sleep`, `Timer`, nor the three `*_string()` methods exist. This is deliberate: these runtime/formatting helpers are outside the 1.0 stability commitment, so leaving them out of `no_std` entirely adds no future API baggage. Everything else is available, including all const arithmetic, timezone conversion, the nightly `Stopwatch` / `pow2_floor` / extended `Duration` API, and the byte-array date APIs in `datetime_string.rs` (`to_compact_date()`, `to_iso_date()`, `to_iso_date_ext::<N>()`, `from_compact_date()`, `from_iso_date_ext()`). On Windows, `win32` takes priority over `std` when both are enabled (`now()` uses the Win32 high-resolution clock).

## Quick start

```rust
use const_time::{BeijingDateTime, Duration, Period, Timezone, UtcDateTime};

// 1) Absolute time
let dt = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30).s(15).ms(500);
assert_eq!(dt.ymd_hms(), (2026, 7, 11, 14, 30, 15, 500));
assert_eq!(dt.to_iso_string(), "2026-07-11T14:30:15.500+08:00");

// 2) Compile-time constants
const D: BeijingDateTime = BeijingDateTime::from_ymd(2026, 7, 11);
const LATER: BeijingDateTime = D.add(Duration::from_days(5));
const DIFF: Duration = LATER.diff(D);
assert_eq!(DIFF.as_days(), 5);

// 3) Calendar offset (exact by calendar rules; elapsed days vary with 28–31-day months)
let next = D + Period::from_months(3);
assert_eq!(next.to_date_string(), "2026-10-11");

// 4) Timezone conversion
let utc: UtcDateTime = dt.to_timezone();
assert_eq!(utc.subday_hour(), 6); // Beijing 14:00 → UTC 06:00
assert_eq!(Timezone::BEIJING, 8 * 3600 * 1000);

// 5) Half-open interval [start, end)
use const_time::TimeRange;
let r = TimeRange::new(D, D.add(Duration::from_days(1)));
assert!(r.contains(D));
assert!(!r.contains(D.add(Duration::from_days(1))));
```

## Sleep (std only)

```rust
use const_time::{Duration, Sleep};

let s = Sleep::from_millis(20);
assert!(!s.is_done());
s.wait();
assert_eq!(s.remaining(), Duration::ZERO);
```

`Sleep` uses a private monotonic `std::time::Instant` anchor (no wall-clock jumps) and exposes only `Duration` / `i64` in its public API. `wait()` sleeps in bounded `2^24 ms` chunks and rechecks the remaining time after each wake-up; with `win32` on Windows 10 1803+, it uses a thread-local high-resolution waitable timer and falls back to `std::thread::sleep` if unavailable.

## Runnable examples

The `examples/` directory contains four complete programs. Run them directly to see the output:

```bash
cargo run --example basics        # construction, field access, arithmetic, ranges
cargo run --example const_magic   # START HERE: compile-time computation, zero runtime cost
cargo run --example timezones     # timezone conversion, half-hour zones, day rollover
cargo run --example dates_bytes   # const byte dates, extended years, round-trip parsing
```

- **basics:** three construction styles, field access, exact/calendar offsets, and half-open ranges `[start, end)`
- **const_magic (start here):** `const` items for reminder times, quarter estimation, countdowns, timezone conversion, and compile-time date bytes
- **timezones:** Beijing ↔ UTC ↔ New York ↔ India (UTC+5:30) ↔ Tokyo, including day rollover
- **dates_bytes:** `YYYYMMDD` / `YYYY-MM-DD` / extended-year byte dates, including negative years (BC) and round-trip parsing

> Note: the argument to `from_period` is "months relative to the `2000-03` epoch", not an absolute year and month. To construct an absolute date, use `from_ymd(y, m, d)`, or first subtract the epoch `Period::from_years(2000).m(3)`.
>
> `cross()` preserves the intra-month offset. For example, adding one month to Jan 31 lands on Mar 3 in a non-leap year because February has 28 days. This is deterministic calendar arithmetic, not an approximation.

## Type overview

| Type | Meaning | Internal representation |
| --- | --- | --- |
| `DateTime<OFFSET>` | point in time | `Duration` (milliseconds relative to `2000-03-01`) |
| `Duration` | exact duration | `i64` milliseconds |
| `Period` | calendar duration | `i64` months |
| `TimeRange<OFFSET>` | half-open range | two `DateTime` values |
| `Timezone` | timezone offset constants | `i64` milliseconds |
| `Sleep` (`std` only, nightly) | local single-shot wait | private `std::time::Instant` anchor |
| `Stopwatch` (nightly) | clockless pure accumulator | `i64` elapsed ms + running flag |
| `Timer<CAP>` (`std` only, nightly) | two-level scheduled dispatch | wall / monotonic slot arrays of `CAP` |

Common aliases: `BeijingDateTime` / `UtcDateTime` / `BeijingTimeRange` / `UtcTimeRange`, plus `BEIJING_OFFSET_MS`.

**Core model — local time, not a fixed zone:** `DateTime<const OFFSET_MS: i64>` stores the local-time reading of the zone named by its const generic parameter; the library does not bind to any specific timezone. Any zone is expressed directly as `DateTime<{ Timezone::XXX }>` and is unaffected by features.

**Default timezone (a convenience alias):** `DefaultDateTime` / `DefaultTimeRange` / `DEFAULT_OFFSET_MS` / `Timezone::DEFAULT` select one timezone as the default — Beijing (UTC+8) with `tz-beijing`, or UTC with `tz-utc`. This only picks the zone for the `Default*` aliases; it does not change the core model above. All are available in every feature combination, including pure `no_std`.

```rust
use const_time::{Timezone, DEFAULT_OFFSET_MS, DefaultDateTime};
assert_eq!(Timezone::DEFAULT, DEFAULT_OFFSET_MS);
const DT: DefaultDateTime = DefaultDateTime::from_ymd(2026, 7, 11);
```

```toml
# Default timezone = UTC (tz-utc wins if both are enabled)
const-time = { version = "1.3.1", features = ["tz-utc"] }
```

## Nightly additions (`1.3.1-nightly`)

Non-breaking `std::time::Duration`-aligned additions on top of 1.3.1, keeping the single `i64` millisecond representation (no enum types, no 128-bit duration struct):

- Unit constants: `MILLISECOND`, `SECOND`, `MINUTE`, `HOUR`, `DAY`, `WEEK` (typed `Duration` values)
- Sub-millisecond constructors (`from_micros`, `from_nanos`, `from_nanos_u128`, truncated to ms) and wide reads (`as_micros`, `as_nanos` → `i128`)
- `abs_diff`, `checked_*` / `saturating_*` (signed `i64` semantics, matching `Mul<i64>` / `Div<i64>`)
- `from_secs_f32`, `try_from_secs_f64/f32` (ties-to-even, rejects negative/non-finite/overflow), `as_secs_f32`, `mul_f64/f32`, `div_f64/f32`, `div_duration_f64/f32`, `TryFromFloatSecsError`
- `Stopwatch`: clockless pure accumulator (`const fn` start/tick/stop/reset, elapsed deltas fed by the caller; no `std` and no clock source)
- `Sleep` (`std` only): local single-shot wait with a private `Instant` anchor — `new` / `from_millis` / `reset` / `is_done` / `remaining` / `elapsed` / `wait`; public API uses only `Duration` / `i64`, and `wait` splits long sleeps into `2^24 ms` chunks to avoid Windows `INFINITE` fallback; with `win32` on Windows 10 1803+, uses a thread-local high-resolution waitable timer (zero third-party deps) with automatic fallback (see [Sleep (std only)](#sleep-std-only))
- `pow2_floor(gap)`: `const fn` quantization to the largest power of two ≤ `gap` (no division, `no_std` friendly), shared by countdown and sleep steps
- `Timer` (`std` only): two-level timer scheduler — wall clock orders far deadlines, monotonic clock handles the near window (`NEAR_WINDOW_MS = 1 << 26`, ≈18.6 h); always fires the earliest due task only; L1 sleep uses three discrete tiers `L1_TIERS = [16, 20, 24]` (`2^16` = 65.5 s minute heartbeat / `2^20` = 17.5 min / `2^24` = 4.66 h horizon rebuild), chosen by half-gap tier placement, so `NEAR_WINDOW_MS = 4 × 2^24`; per-task tier via `add_with_tier` / `add_datetime_with_tier` / `add_after_with_tier` snaps down to `L1_TIERS`; `countdown_ms` / `countdown_ms_with` give a `2^n` stepped display never below the sleep step; wall-clock recheck before firing

Existing `from_secs_f64` truncates and saturates as in 1.3.0; use `try_from_secs_f64` for std-compatible semantics.

## Design conventions

- Constructors and accessors use full names: `from_ymd` / `from_millis` / `as_days`
- Chained offsets use SI unit symbols: `.d()` `.h()` `.min()` `.s()` `.ms()`, and calendar `.y()` `.m()`
- Month crossing is computed precisely over a 400-year cycle, including leap years; `cross()` shifts by calendar months/years exactly, preserving the intra-month offset, so elapsed days depend on actual month lengths (28–31 days)
- Supports `+` / `-` operator overloading, `Sum`, and const comparisons (`lt` / `le` / `eq`)

## Performance and footprint

**Time — O(1) for all core operations.** Construction, field access, `split()`, arithmetic, timezone conversion, comparisons, and range checks are constant-time integer operations:

| Operation | Complexity | Work |
| --- | --- | --- |
| `from_duration` / `add` / `sub` / `diff` / comparisons / `to_timezone` | O(1) | one `i64` add, subtract, or compare |
| `from_period` | O(1) | one divide/remainder by 4800 + 12-entry `MONTH_DAYS` lookup |
| `split()` (`year` / `month` / `day` / `ymd`) | O(1) | average-month estimate + at most two `from_period` calls; no loop, no recursion |
| `ymd_hms` / `cross` / `with_*` | O(1) | one `split` + constant-time modulo |
| `Duration` / `Period` / `TimeRange` | O(1) | single `i64` / two comparisons |
| `to_compact_date` / `to_iso_date` / `from_compact_date` | O(1) | fixed width, year digits written/parsed by unrolling |
| `to_iso_date_ext::<N>` | O(N), `N ≤ 16` | fixed stack buffer; bounded year digits (≤ 10) |
| `from_iso_date_ext::<N>` | O(N) | single pass over the input bytes; linear is optimal; stops after 20 year digits |
| `now()` | O(1) | one system call (or Win32 clock read) |
| `Sleep::wait()` (`std`) | O(ceil(ms / 2^24)) | bounded chunked monotonic wait; no calendar math |
| `Timer::poll_with()` (`std`, nightly) | O(CAP) | at most `CAP` slots per layer scanned per call |

All calendar math is loop-free table lookup and arithmetic. The loops in the library are bounded: the ISO byte-string helpers (`to_iso_date_ext` / `from_iso_date_ext`, ≤ 20 digits), `Sleep::wait()` (`2^24 ms` per chunk), and `Timer`'s slot scans (`CAP` slots per layer). The only heap allocation is the single `String` returned by the `std`-only `to_*_string()` helpers.

**Memory — minimal representation.** No heap allocation, no reference counting, no dynamic containers in the core APIs:

| Type / data | Size | Notes |
| --- | --- | --- |
| `DateTime<OFFSET>` | **8 B** | one `i64` millisecond reading, `Copy` |
| `Duration` / `Period` | **8 B** | one `i64` |
| `TimeRange<OFFSET>` | **16 B** | two `DateTime` values |
| `Timezone` | **0 B** | zero-sized type; all offsets are associated constants |
| Byte-date buffer | ≤ 16 B | stack `[u8; N]` |
| Static lookup table | 96 B | `MONTH_DAYS: [i64; 12]`, the only static data |

8 bytes is the minimum for an `i64`-millisecond instant, so both time and space are at the practical lower bound for this model.

## License

MIT
