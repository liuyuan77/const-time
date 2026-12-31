// ============================================================
// duration_ns.rs
// ============================================================

//! 纳秒精度时长（`DurationNs`）——对标 `std::time::Duration` 的精确补充类型
//!
//! 与 [`crate::Duration`]（单个 `i64` 毫秒，8 B、毫秒量化）不同，
//! `DurationNs` 以单个 `i128` 纳秒存储，最小刻度 1 ns，可无损表示
//! `std::time::Duration` 的全部值域（`u64::MAX` 秒 + 999_999_999 ns），
//! 并额外提供对称的负值区间与全部 `const` 化能力。
//!
//! # 与 std::time::Duration 的关系
//! - 同名方法的签名与语义在非负区间与 std 保持一致：`ZERO` / `MAX`、
//!   `new` / `from_*`、读取 / `checked_*` / `saturating_*` / 浮点运算 /
//!   `abs_diff` / `DisplaySeconds` / 运算符重载。
//! - 返回 `u64` / `u128` 的 std 对齐方法遇到负值时 panic；需要保留符号请使用
//!   `as_nanos_i128()`、`from_nanos_i128()`、`from_millis_i64()` 等扩展方法。
//! - checked / saturating 运算的值域边界为 `[-MAX_NANOS, +MAX_NANOS]`；
//!   对非负输入与 std 的 `Duration::MAX` 边界完全一致。
//! - `From<std::time::Duration> for DurationNs` 在 `std` feature 下无损；
//!   反向转换 [`TryFrom<DurationNs> for std::time::Duration`] 在负值或超界时返回错误。

use core::fmt;
use core::iter::Sum;
use core::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Sub, SubAssign};

use crate::Duration;

/// 每秒纳秒数
pub const NANOS_PER_SEC: i128 = 1_000_000_000;
/// `std::time::Duration::MAX` 对应的纳秒值：`18_446_744_073_709_551_615_999_999_999`
pub const MAX_NANOS: i128 = (u64::MAX as i128) * NANOS_PER_SEC + (NANOS_PER_SEC - 1);

/// 浮点秒转换失败（负数、非有限值或超出可表示范围）
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct TryFromFloatSecsError;

impl fmt::Display for TryFromFloatSecsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("cannot convert float seconds: value is negative, non-finite, or out of range")
    }
}

#[cfg(feature = "std")]
impl std::error::Error for TryFromFloatSecsError {}

/// `DurationNs` 与 [`crate::Duration`] / `std::time::Duration` 互转失败
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct DurationConversionError;

impl fmt::Display for DurationConversionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("duration cannot be converted: negative value, sub-millisecond remainder, or out of range")
    }
}

#[cfg(feature = "std")]
impl std::error::Error for DurationConversionError {}

/// 以纳秒为单位的精确时长（有符号 `i128` 单字段，16 B）
///
/// 内部不变量：`-MAX_NANOS <= nanos <= MAX_NANOS`。
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct DurationNs {
    nanos: i128,
}

impl DurationNs {
    // ============================================================
    // 常量
    // ============================================================

    /// 零时长
    pub const ZERO: Self = Self { nanos: 0 };
    /// 最大时长，与 `std::time::Duration::MAX` 相等
    pub const MAX: Self = Self { nanos: MAX_NANOS };
    /// 最小（最负）时长，`-MAX`
    pub const MIN: Self = Self { nanos: -MAX_NANOS };

    pub const NANOSECOND: Self = Self { nanos: 1 };
    pub const MICROSECOND: Self = Self { nanos: 1_000 };
    pub const MILLISECOND: Self = Self { nanos: 1_000_000 };
    pub const SECOND: Self = Self { nanos: NANOS_PER_SEC };
    pub const MINUTE: Self = Self { nanos: 60 * NANOS_PER_SEC };
    pub const HOUR: Self = Self { nanos: 3_600 * NANOS_PER_SEC };
    pub const DAY: Self = Self { nanos: 86_400 * NANOS_PER_SEC };
    pub const WEEK: Self = Self { nanos: 604_800 * NANOS_PER_SEC };

    // ============================================================
    // 构造（对齐 std 签名，全部 const）
    // ============================================================

    /// 内部构造：由秒与纳秒创建，`nanos >= 1e9` 自动向秒进位，超过 [`Self::MAX`] 时 panic
    const fn from_secs_nanos(secs: u64, nanos: u32) -> Self {
        let total = (secs as i128) * NANOS_PER_SEC + nanos as i128;
        assert!(total <= MAX_NANOS, "overflow when constructing DurationNs");
        Self { nanos: total }
    }

    /// 由秒与纳秒创建（`nanos >= 1e9` 自动进位，超过 [`Self::MAX`] 时 panic）。
    ///
    /// 仅为兼容 `std::time::Duration::new(secs, nanos)` 的双字段表示而保留；
    /// `DurationNs` 内部是单一 `i128` 纳秒值，请优先使用 [`Self::from_secs`]、
    /// [`Self::from_nanos`] 或 [`Self::from_nanos_i128`] 等具名入口。
    #[deprecated(note = "仅为对标 std::time::Duration 的 (secs, nanos) 表示；请使用 from_secs / from_nanos / from_nanos_i128")]
    pub const fn new(secs: u64, nanos: u32) -> Self {
        Self::from_secs_nanos(secs, nanos)
    }

    /// 有符号版本：`new_signed(-1, 500_000_000)` 表示 `-0.5s`
    pub const fn new_signed(secs: i64, nanos: u32) -> Self {
        let total = (secs as i128) * NANOS_PER_SEC + nanos as i128;
        assert!(
            total >= -MAX_NANOS && total <= MAX_NANOS,
            "overflow when constructing DurationNs"
        );
        Self { nanos: total }
    }

    pub const fn from_secs(secs: u64) -> Self {
        Self::from_secs_nanos(secs, 0)
    }

    pub const fn from_secs_i64(secs: i64) -> Self {
        Self::new_signed(secs, 0)
    }

    pub const fn from_millis(millis: u64) -> Self {
        let total = (millis as i128) * 1_000_000;
        assert!(total <= MAX_NANOS, "overflow when converting millis to DurationNs");
        Self { nanos: total }
    }

    pub const fn from_micros(micros: u64) -> Self {
        let total = (micros as i128) * 1_000;
        assert!(total <= MAX_NANOS, "overflow when converting micros to DurationNs");
        Self { nanos: total }
    }

    pub const fn from_nanos(nanos: u64) -> Self {
        let total = nanos as i128;
        assert!(total <= MAX_NANOS, "overflow when converting nanos to DurationNs");
        Self { nanos: total }
    }

    /// 由 `u128` 纳秒创建；超过 [`Self::MAX`] 时 panic
    pub const fn from_nanos_u128(nanos: u128) -> Self {
        assert!(nanos <= MAX_NANOS as u128, "overflow when converting u128 nanos to DurationNs");
        Self { nanos: nanos as i128 }
    }

    /// 由 `i128` 纳秒创建（有符号无损入口）；超出 `[-MAX_NANOS, MAX_NANOS]` 时 panic
    pub const fn from_nanos_i128(nanos: i128) -> Self {
        assert!(
            nanos >= -MAX_NANOS && nanos <= MAX_NANOS,
            "overflow when converting i128 nanos to DurationNs"
        );
        Self { nanos }
    }

    /// 由 `i64` 毫秒创建（与 [`crate::Duration`] 无损互转的有符号入口）
    pub const fn from_millis_i64(ms: i64) -> Self {
        Self::from_nanos_i128((ms as i128) * 1_000_000)
    }

    pub const fn from_mins(mins: u64) -> Self {
        Self::from_secs_nanos(mins.saturating_mul(60), 0)
    }

    pub const fn from_hours(hours: u64) -> Self {
        Self::from_secs_nanos(hours.saturating_mul(3_600), 0)
    }

    pub const fn from_days(days: u64) -> Self {
        Self::from_secs_nanos(days.saturating_mul(86_400), 0)
    }

    pub const fn from_weeks(weeks: u64) -> Self {
        Self::from_secs_nanos(weeks.saturating_mul(604_800), 0)
    }

    // ---- 浮点构造（非 const，与 std 一致；四舍五入 ties-to-even） ----

    pub fn from_secs_f64(secs: f64) -> Self {
        Self::try_from_secs_f64(secs)
            .expect("cannot convert float seconds to DurationNs")
    }

    pub fn from_secs_f32(secs: f32) -> Self {
        Self::try_from_secs_f32(secs)
            .expect("cannot convert float seconds to DurationNs")
    }

    pub fn try_from_secs_f64(secs: f64) -> Result<Self, TryFromFloatSecsError> {
        if !secs.is_finite() || secs < 0.0 {
            return Err(TryFromFloatSecsError);
        }
        let raw = secs * (NANOS_PER_SEC as f64);
        if raw > MAX_NANOS as f64 {
            return Err(TryFromFloatSecsError);
        }
        let nanos = round_ties_even_f64(raw) as i128;
        if nanos < 0 || nanos > MAX_NANOS {
            return Err(TryFromFloatSecsError);
        }
        Ok(Self { nanos })
    }

    pub fn try_from_secs_f32(secs: f32) -> Result<Self, TryFromFloatSecsError> {
        Self::try_from_secs_f64(secs as f64)
    }

    // ============================================================
    // 读取（对齐 std 签名，全部 const）
    // 返回无符号类型的 std 对齐方法在负值时 panic；有符号值请用 as_nanos_i128()
    // ============================================================

    pub const fn is_zero(&self) -> bool {
        self.nanos == 0
    }

    pub const fn is_positive(&self) -> bool {
        self.nanos > 0
    }

    pub const fn is_negative(&self) -> bool {
        self.nanos < 0
    }

    pub const fn is_non_negative(&self) -> bool {
        self.nanos >= 0
    }

    /// 精确的有符号纳秒值（无损，不做符号裁剪）
    pub const fn as_nanos_i128(&self) -> i128 {
        self.nanos
    }

    pub const fn as_secs(&self) -> u64 {
        assert!(self.nanos >= 0, "as_secs() on negative DurationNs");
        (self.nanos / NANOS_PER_SEC) as u64
    }

    pub const fn subsec_millis(&self) -> u32 {
        assert!(self.nanos >= 0, "subsec_millis() on negative DurationNs");
        ((self.nanos % NANOS_PER_SEC) / 1_000_000) as u32
    }

    pub const fn subsec_micros(&self) -> u32 {
        assert!(self.nanos >= 0, "subsec_micros() on negative DurationNs");
        ((self.nanos % NANOS_PER_SEC) / 1_000) as u32
    }

    pub const fn subsec_nanos(&self) -> u32 {
        assert!(self.nanos >= 0, "subsec_nanos() on negative DurationNs");
        (self.nanos % NANOS_PER_SEC) as u32
    }

    pub const fn as_millis(&self) -> u128 {
        assert!(self.nanos >= 0, "as_millis() on negative DurationNs");
        (self.nanos / 1_000_000) as u128
    }

    pub const fn as_micros(&self) -> u128 {
        assert!(self.nanos >= 0, "as_micros() on negative DurationNs");
        (self.nanos / 1_000) as u128
    }

    pub const fn as_nanos(&self) -> u128 {
        assert!(self.nanos >= 0, "as_nanos() on negative DurationNs");
        self.nanos as u128
    }

    pub fn as_secs_f64(&self) -> f64 {
        self.nanos as f64 / (NANOS_PER_SEC as f64)
    }

    pub fn as_secs_f32(&self) -> f32 {
        self.as_secs_f64() as f32
    }

    /// 总毫秒数（含亚毫秒小数），吸收 std nightly API
    pub fn as_millis_f64(&self) -> f64 {
        self.nanos as f64 / 1_000_000.0
    }

    pub fn as_millis_f32(&self) -> f32 {
        self.as_millis_f64() as f32
    }

    // ============================================================
    // Checked / Saturating（边界 [-MAX_NANOS, MAX_NANOS]，全部 const）
    // ============================================================

    pub const fn abs_diff(self, other: Self) -> Self {
        let d = self.nanos.abs_diff(other.nanos) as i128;
        // 对非负输入（std 兼容区间）结果绝不超过 MAX_NANOS；
        // 仅当两端分别跨越正负极限时截断到 MAX。
        Self { nanos: if d > MAX_NANOS { MAX_NANOS } else { d } }
    }

    pub const fn checked_add(self, rhs: Self) -> Option<Self> {
        match self.nanos.checked_add(rhs.nanos) {
            Some(v) if v >= -MAX_NANOS && v <= MAX_NANOS => Some(Self { nanos: v }),
            _ => None,
        }
    }

    pub const fn saturating_add(self, rhs: Self) -> Self {
        match self.checked_add(rhs) {
            Some(v) => v,
            None if rhs.nanos >= 0 => Self::MAX,
            None => Self::MIN,
        }
    }

    pub const fn checked_sub(self, rhs: Self) -> Option<Self> {
        match self.nanos.checked_sub(rhs.nanos) {
            Some(v) if v >= -MAX_NANOS && v <= MAX_NANOS => Some(Self { nanos: v }),
            _ => None,
        }
    }

    pub const fn saturating_sub(self, rhs: Self) -> Self {
        match self.checked_sub(rhs) {
            Some(v) => v,
            None if rhs.nanos >= 0 => Self::MIN,
            None => Self::MAX,
        }
    }

    pub const fn checked_mul(self, rhs: u32) -> Option<Self> {
        match self.nanos.checked_mul(rhs as i128) {
            Some(v) if v >= -MAX_NANOS && v <= MAX_NANOS => Some(Self { nanos: v }),
            _ => None,
        }
    }

    pub const fn saturating_mul(self, rhs: u32) -> Self {
        match self.checked_mul(rhs) {
            Some(v) => v,
            None if self.nanos >= 0 => Self::MAX,
            None => Self::MIN,
        }
    }

    pub const fn checked_div(self, rhs: u32) -> Option<Self> {
        if rhs == 0 {
            return None;
        }
        Some(Self { nanos: self.nanos / rhs as i128 })
    }

    pub const fn abs(&self) -> Self {
        Self { nanos: self.nanos.abs() }
    }

    pub const fn neg(self) -> Self {
        Self { nanos: -self.nanos }
    }

    // ============================================================
    // 浮点乘除与 Duration 间比例
    // ============================================================

    pub fn mul_f64(self, rhs: f64) -> Self {
        assert!(
            rhs.is_finite() && rhs >= 0.0,
            "cannot multiply DurationNs by negative or non-finite f64"
        );
        let product = round_ties_even_f64(self.nanos as f64 * rhs) as i128;
        Self::from_nanos_i128(product)
    }

    pub fn mul_f32(self, rhs: f32) -> Self {
        self.mul_f64(rhs as f64)
    }

    pub fn div_f64(self, rhs: f64) -> Self {
        assert!(
            rhs.is_finite() && rhs > 0.0,
            "cannot divide DurationNs by non-positive or non-finite f64"
        );
        let quotient = round_ties_even_f64(self.nanos as f64 / rhs) as i128;
        Self::from_nanos_i128(quotient)
    }

    pub fn div_f32(self, rhs: f32) -> Self {
        self.div_f64(rhs as f64)
    }

    /// `self / rhs`，返回 `f64`
    pub fn div_duration_f64(self, rhs: Self) -> f64 {
        self.nanos as f64 / rhs.nanos as f64
    }

    pub fn div_duration_f32(self, rhs: Self) -> f32 {
        self.div_duration_f64(rhs) as f32
    }

    /// 向零取整的 Duration 间整数除法（吸收 std nightly API）
    pub const fn div_duration_floor(self, rhs: Self) -> u128 {
        assert!(self.nanos >= 0 && rhs.nanos > 0, "invalid operands for div_duration_floor");
        (self.nanos / rhs.nanos) as u128
    }

    /// 向上取整的 Duration 间整数除法（吸收 std nightly API）
    pub const fn div_duration_ceil(self, rhs: Self) -> u128 {
        assert!(self.nanos >= 0 && rhs.nanos > 0, "invalid operands for div_duration_ceil");
        let q = (self.nanos + rhs.nanos - 1) / rhs.nanos;
        q as u128
    }

    /// 以秒显示（精确十进制，不经过浮点）；支持 `{:.N}` 精度控制
    pub const fn display_seconds(&self) -> DisplaySeconds<'_> {
        DisplaySeconds(self)
    }

    // ============================================================
    // 转换到 crate::Duration（i64 ms）
    // ============================================================

    /// 是否可无损转换为 [`crate::Duration`]（整毫秒且在 `i64` 范围内）
    pub const fn is_exact_millis(&self) -> bool {
        self.nanos % 1_000_000 == 0 && self.nanos / 1_000_000 >= i64::MIN as i128
            && self.nanos / 1_000_000 <= i64::MAX as i128
    }

    /// 截断到毫秒（丢失亚毫秒部分），用于需要紧凑 8 B 表示的场景
    pub const fn trunc_to_millis(&self) -> Duration {
        Duration::from_millis((self.nanos / 1_000_000) as i64)
    }
}

// ============================================================
// 辅助：ties-to-even 四舍五入（MSRV 1.70 兼容，不依赖 f64::round_ties_even）
// ============================================================

pub(crate) fn round_ties_even_f64(x: f64) -> f64 {
    // 纯 core 实现（不依赖 std 的 f64::floor），仅用于已确认在值域内的非负 x
    let trunc_i = x as i128;
    let trunc = trunc_i as f64;
    let frac = x - trunc;
    if frac > 0.5 {
        trunc + 1.0
    } else if frac < 0.5 {
        trunc
    } else if trunc_i % 2 == 0 {
        trunc
    } else {
        trunc + 1.0
    }
}

// ============================================================
// DisplaySeconds / Debug
// ============================================================

/// [`DurationNs::display_seconds`] 返回的值适配器
#[derive(Copy, Clone, Debug)]
pub struct DisplaySeconds<'a>(&'a DurationNs);

impl fmt::Display for DisplaySeconds<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let nanos = self.0.nanos;
        if nanos < 0 {
            f.write_str("-")?;
        }
        let abs = nanos.unsigned_abs();
        let secs = abs / (NANOS_PER_SEC as u128);
        let frac = abs % (NANOS_PER_SEC as u128);

        match f.precision() {
            Some(prec) if prec < 9 => {
                let scale = 10u128.pow((9 - prec) as u32);
                let base = frac / scale;
                let rem = frac % scale;
                let half = scale / 2;
                let rounded = if rem > half || (rem == half && base % 2 == 1) {
                    base + 1
                } else {
                    base
                };
                let (secs, frac_part) = if rounded == 10u128.pow(prec as u32) {
                    (secs + 1, 0)
                } else {
                    (secs, rounded)
                };
                if prec == 0 {
                    write!(f, "{}s", secs)
                } else {
                    write!(f, "{}.{:0width$}s", secs, frac_part, width = prec)
                }
            }
            Some(prec) => {
                // prec >= 9：补尾随零
                write!(f, "{}.{:09}", secs, frac)?;
                for _ in 0..(prec - 9) {
                    f.write_str("0")?;
                }
                f.write_str("s")
            }
            None => {
                if frac == 0 {
                    write!(f, "{}s", secs)
                } else {
                    let mut trimmed = frac;
                    let mut digits = 9usize;
                    while trimmed % 10 == 0 {
                        trimmed /= 10;
                        digits -= 1;
                    }
                    write!(f, "{}.{:0width$}s", secs, trimmed, width = digits)
                }
            }
        }
    }
}

impl fmt::Debug for DurationNs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // 与 std::time::Duration 的 Debug 规则一致：
        // secs > 0 → s（带小数秒）；否则按 ms / µs / ns 选单位。
        if self.nanos < 0 {
            f.write_str("-")?;
        }
        if f.sign_plus() && self.nanos >= 0 {
            f.write_str("+")?;
        }
        let abs = self.nanos.unsigned_abs();
        let secs = abs / (NANOS_PER_SEC as u128);
        let sub = (abs % (NANOS_PER_SEC as u128)) as u32;
        if secs > 0 {
            fmt_decimal(f, secs, sub, 9, "s")
        } else if sub >= 1_000_000 {
            fmt_decimal(f, (sub / 1_000_000) as u128, sub % 1_000_000, 6, "ms")
        } else if sub >= 1_000 {
            fmt_decimal(f, (sub / 1_000) as u128, sub % 1_000, 3, "µs")
        } else {
            fmt_decimal(f, sub as u128, 0, 0, "ns")
        }
    }
}

/// 以整数十进制输出 `integer + frac / 10^digits`，支持精度与 ties-to-even 舍入，无需浮点
fn fmt_decimal(
    f: &mut fmt::Formatter<'_>,
    mut integer: u128,
    frac: u32,
    digits: usize,
    unit: &str,
) -> fmt::Result {
    let max_prec = f.precision().unwrap_or(digits).min(digits);
    let mut frac = frac;
    if max_prec < digits {
        let cut = 10u32.pow((digits - max_prec) as u32);
        let base = frac / cut;
        let rem = frac % cut;
        let half = cut / 2;
        let round_up = rem > half || (rem == half && base % 2 == 1);
        frac = if round_up { base + 1 } else { base };
        if frac == cut {
            frac = 0;
            integer += 1;
        }
    }
    write!(f, "{}", integer)?;
    let mut end = 0;
    if max_prec > 0 {
        let mut buf = [b'0'; 9];
        let mut rest = frac;
        let mut div = 10u32.pow((max_prec - 1) as u32);
        for slot in buf.iter_mut().take(max_prec) {
            *slot = b'0' + (rest / div) as u8;
            rest %= div;
            div /= 10;
        }
        end = match f.precision() {
            Some(_) => max_prec,
            None => {
                let mut e = max_prec;
                while e > 0 && buf[e - 1] == b'0' {
                    e -= 1;
                }
                e
            }
        };
        if end > 0 {
            // buf 仅含 ASCII 数字
            let s = core::str::from_utf8(&buf[..end]).unwrap_or("");
            f.write_str(".")?;
            f.write_str(s)?;
        }
    }
    if let Some(p) = f.precision() {
        if p > digits {
            if end == 0 {
                f.write_str(".")?;
                for _ in 0..p {
                    f.write_str("0")?;
                }
            } else {
                for _ in 0..(p - digits) {
                    f.write_str("0")?;
                }
            }
        }
    }
    f.write_str(unit)
}

// ============================================================
// 运算符重载
// ============================================================

impl Add for DurationNs {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        self.checked_add(rhs).expect("overflow when adding DurationNs")
    }
}

impl AddAssign for DurationNs {
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl Sub for DurationNs {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        self.checked_sub(rhs).expect("overflow when subtracting DurationNs")
    }
}

impl SubAssign for DurationNs {
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

impl Mul<u32> for DurationNs {
    type Output = Self;
    fn mul(self, rhs: u32) -> Self {
        self.checked_mul(rhs).expect("overflow when multiplying DurationNs by scalar")
    }
}

impl Mul<DurationNs> for u32 {
    type Output = DurationNs;
    fn mul(self, rhs: DurationNs) -> DurationNs {
        rhs * self
    }
}

impl MulAssign<u32> for DurationNs {
    fn mul_assign(&mut self, rhs: u32) {
        *self = *self * rhs;
    }
}

impl Div<u32> for DurationNs {
    type Output = Self;
    fn div(self, rhs: u32) -> Self {
        self.checked_div(rhs).expect("divide by zero when dividing DurationNs by scalar")
    }
}

impl DivAssign<u32> for DurationNs {
    fn div_assign(&mut self, rhs: u32) {
        *self = *self / rhs;
    }
}

impl Neg for DurationNs {
    type Output = Self;
    fn neg(self) -> Self {
        assert!(self.nanos >= -MAX_NANOS && self.nanos <= MAX_NANOS);
        Self { nanos: -self.nanos }
    }
}

impl Sum for DurationNs {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::ZERO, |acc, d| acc + d)
    }
}

impl<'a> Sum<&'a DurationNs> for DurationNs {
    fn sum<I: Iterator<Item = &'a DurationNs>>(iter: I) -> Self {
        iter.fold(Self::ZERO, |acc, d| acc + *d)
    }
}

// ============================================================
// 与 crate::Duration (i64 ms) 互转
// ============================================================

impl From<Duration> for DurationNs {
    fn from(d: Duration) -> Self {
        Self::from_millis_i64(d.as_millis())
    }
}

impl TryFrom<DurationNs> for Duration {
    type Error = DurationConversionError;

    fn try_from(d: DurationNs) -> Result<Self, Self::Error> {
        if !d.is_exact_millis() {
            return Err(DurationConversionError);
        }
        Ok(Duration::from_millis((d.as_nanos_i128() / 1_000_000) as i64))
    }
}

// ============================================================
// 与 std::time::Duration / Instant / SystemTime 互操作（std feature）
// ============================================================

#[cfg(feature = "std")]
impl From<std::time::Duration> for DurationNs {
    fn from(d: std::time::Duration) -> Self {
        Self::from_secs_nanos(d.as_secs(), d.subsec_nanos())
    }
}

#[cfg(feature = "std")]
impl TryFrom<DurationNs> for std::time::Duration {
    type Error = DurationConversionError;

    fn try_from(d: DurationNs) -> Result<Self, Self::Error> {
        if d.is_negative() || d.nanos > MAX_NANOS {
            return Err(DurationConversionError);
        }
        Ok(std::time::Duration::new(
            (d.nanos / NANOS_PER_SEC) as u64,
            (d.nanos % NANOS_PER_SEC) as u32,
        ))
    }
}

#[cfg(feature = "std")]
impl Add<DurationNs> for std::time::Instant {
    type Output = std::time::Instant;
    fn add(self, rhs: DurationNs) -> Self::Output {
        let d = std::time::Duration::try_from(rhs)
            .expect("cannot add negative or out-of-range DurationNs to Instant");
        self + d
    }
}

#[cfg(feature = "std")]
impl Sub<DurationNs> for std::time::Instant {
    type Output = std::time::Instant;
    fn sub(self, rhs: DurationNs) -> Self::Output {
        let d = std::time::Duration::try_from(rhs)
            .expect("cannot subtract negative or out-of-range DurationNs from Instant");
        self - d
    }
}

#[cfg(feature = "std")]
impl Add<DurationNs> for std::time::SystemTime {
    type Output = std::time::SystemTime;
    fn add(self, rhs: DurationNs) -> Self::Output {
        let d = std::time::Duration::try_from(rhs)
            .expect("cannot add negative or out-of-range DurationNs to SystemTime");
        self + d
    }
}

#[cfg(feature = "std")]
impl Sub<DurationNs> for std::time::SystemTime {
    type Output = std::time::SystemTime;
    fn sub(self, rhs: DurationNs) -> Self::Output {
        let d = std::time::Duration::try_from(rhs)
            .expect("cannot subtract negative or out-of-range DurationNs from SystemTime");
        self - d
    }
}

// ============================================================
// 测试
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_std_parity_constructors() {
        assert_eq!(DurationNs::ZERO.as_nanos(), 0);
        assert_eq!(DurationNs::MAX.as_nanos(), MAX_NANOS as u128);
        assert_eq!(DurationNs::from_secs_f64(0.999e-9), DurationNs::from_nanos(1));
        assert_eq!(DurationNs::from_secs_f32(2.7), DurationNs::from_nanos_i128(2_700_000_048));
        assert!(DurationNs::try_from_secs_f64(f64::NAN).is_err());
        assert!(DurationNs::try_from_secs_f64(-1.0).is_err());
        assert!(DurationNs::try_from_secs_f64(f64::INFINITY).is_err());
    }

    #[test]
    #[allow(deprecated)]
    fn test_deprecated_new() {
        assert_eq!(DurationNs::MAX, DurationNs::new(u64::MAX, 999_999_999));
        assert_eq!(DurationNs::new(1, 1_500_000_000), DurationNs::new(2, 500_000_000));
    }

    #[test]
    fn test_const_context() {
        const D: DurationNs = DurationNs::from_hours(2).checked_add(DurationNs::from_mins(30)).unwrap();
        const S: u64 = D.as_secs();
        const N: u128 = D.as_nanos();
        const SUB: u32 = D.subsec_nanos();
        assert_eq!(S, 9000);
        assert_eq!(N, 9_000_000_000_000);
        assert_eq!(SUB, 0);
    }

    #[test]
    fn test_nanosecond_roundtrip() {
        let d = DurationNs::from_nanos(1_000_000_001);
        assert_eq!(d.as_secs(), 1);
        assert_eq!(d.subsec_nanos(), 1);
        assert_eq!(d.as_nanos(), 1_000_000_001);
        assert_eq!(DurationNs::from_nanos_u128(d.as_nanos()), d);
    }

    #[test]
    fn test_std_max_exact() {
        let d = DurationNs::MAX;
        assert_eq!(d.as_secs(), u64::MAX);
        assert_eq!(d.subsec_nanos(), 999_999_999);
        assert_eq!(d.as_nanos(), 18_446_744_073_709_551_615_999_999_999);
    }

    #[test]
    fn test_signed_extension() {
        let d = DurationNs::new_signed(-1, 500_000_000);
        assert!(d.is_negative());
        assert_eq!(d.as_nanos_i128(), -500_000_000);
        assert_eq!((-d).as_nanos_i128(), 500_000_000);
        assert_eq!(d.abs(), DurationNs::from_millis(500));
    }

    #[test]
    fn test_checked_saturating() {
        assert_eq!(DurationNs::MAX.checked_add(DurationNs::NANOSECOND), None);
        assert_eq!(DurationNs::MAX.saturating_add(DurationNs::NANOSECOND), DurationNs::MAX);
        assert_eq!(DurationNs::MIN.checked_sub(DurationNs::NANOSECOND), None);
        assert_eq!(DurationNs::MIN.saturating_sub(DurationNs::NANOSECOND), DurationNs::MIN);
        assert_eq!(DurationNs::ZERO.checked_sub(DurationNs::NANOSECOND), Some(DurationNs::from_nanos_i128(-1)));
        assert_eq!(DurationNs::MAX.saturating_sub(DurationNs::MIN), DurationNs::MAX);
        assert_eq!(DurationNs::from_secs(2).checked_div(0), None);
        assert_eq!(DurationNs::MAX.checked_mul(2), None);
    }

    #[test]
    fn test_abs_diff() {
        assert_eq!(
            DurationNs::from_nanos(2).abs_diff(DurationNs::from_nanos(5)),
            DurationNs::from_nanos(3)
        );
        assert_eq!(
            DurationNs::new_signed(-1, 0).abs_diff(DurationNs::new_signed(1, 0)),
            DurationNs::from_secs(2)
        );
    }

    #[test]
    fn test_float_ops() {
        assert_eq!(DurationNs::from_secs_f64(1.5).mul_f64(2.0), DurationNs::from_secs(3));
        assert_eq!(DurationNs::from_secs(3).div_f64(2.0), DurationNs::from_millis(1500));
        assert_eq!(DurationNs::from_secs(1).div_duration_f64(DurationNs::from_millis(500)), 2.0);
        assert_eq!(DurationNs::from_secs(1).div_duration_floor(DurationNs::from_millis(300)), 3);
        assert_eq!(DurationNs::from_secs(1).div_duration_ceil(DurationNs::from_millis(300)), 4);
    }

    #[test]
    fn test_debug_and_display_seconds() {
        assert_eq!(format!("{:?}", DurationNs::from_millis(1500)), "1.5s");
        assert_eq!(format!("{:?}", DurationNs::from_millis(500)), "500ms");
        assert_eq!(format!("{:?}", DurationNs::from_nanos(1)), "1ns");
        assert_eq!(format!("{:?}", DurationNs::new_signed(-2, 0)), "-2s");
        assert_eq!(format!("{}", DurationNs::from_millis(1500).display_seconds()), "1.5s");
        assert_eq!(format!("{:.3}", DurationNs::from_millis(1500).display_seconds()), "1.500s");
    }

    #[test]
    fn test_operators_and_sum() {
        let mut d = DurationNs::from_secs(2);
        d += DurationNs::from_millis(500);
        d *= 2;
        d /= 2;
        d -= DurationNs::from_millis(500);
        assert_eq!(d, DurationNs::from_secs(2));
        assert_eq!(
            [DurationNs::from_nanos(1), DurationNs::from_nanos(2)].into_iter().sum::<DurationNs>(),
            DurationNs::from_nanos(3)
        );
    }

    #[test]
    fn test_conversions() {
        let ms = Duration::from_millis(1234);
        let ns: DurationNs = ms.into();
        assert_eq!(ns.as_nanos(), 1_234_000_000);
        assert_eq!(Duration::try_from(ns), Ok(ms));
        assert!(Duration::try_from(DurationNs::from_nanos(1)).is_err());
        assert_eq!(ns.trunc_to_millis(), ms);
    }

    #[cfg(feature = "std")]
    #[test]
    fn test_std_conversions() {
        let s = std::time::Duration::new(1, 1);
        let ns = DurationNs::from(s);
        assert_eq!(ns.as_nanos(), 1_000_000_001);
        assert_eq!(std::time::Duration::try_from(ns), Ok(s));
        assert!(std::time::Duration::try_from(DurationNs::new_signed(-1, 0)).is_err());
        let now = std::time::Instant::now();
        assert!(now + ns >= now);
    }
}
