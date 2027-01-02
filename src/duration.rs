// ============================================================
// duration.rs
// ============================================================

//! 精确时长（Duration）
//!
//! 以毫秒（ms）为内部存储单位的连续时间长度。
//!
//! # 设计约定
//! - 构造/取值方法使用全写：`from_millis` / `as_millis`
//! - 链式操作方法使用 SI 单位符号：`.ms()`, `.s()`, `.min()`, `.h()`, `.d()`
//!

use core::ops::{Add, Sub, Mul, Div, Neg, AddAssign, SubAssign, MulAssign, DivAssign};

// ===== 公开常量（无方法支持，供外部使用）=====

// ===== 常量 =====
const MS_PER_SEC: i64 = 1000;
const MS_PER_MIN: i64 = 60 * MS_PER_SEC;
const MS_PER_HOUR: i64 = 60 * MS_PER_MIN;
const MS_PER_DAY: i64 = 24 * MS_PER_HOUR;
const MS_PER_WEEK: i64 = 7 * MS_PER_DAY;

/// 精确时长：以毫秒为单位的连续时间长度
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Duration {
    pub(crate) ms: i64,
}

impl Duration {
    // ===== 边界常量 =====
    /// 零时长（等价于 [`Self::zero`]）
    pub const ZERO: Self = Self { ms: 0 };
    /// 最小可表示时长：`i64::MIN` 毫秒（约 -292,277 年）
    pub const MIN: Self = Self { ms: i64::MIN };
    /// 最大可表示时长：`i64::MAX` 毫秒（约 +292,277 年）
    pub const MAX: Self = Self { ms: i64::MAX };

    // ===== 时间单位常量（与 std::time::Duration 同名同义，值为本类型 1 个单位）=====
    /// 一毫秒（1 ms）
    pub const MILLISECOND: Self = Self { ms: 1 };
    /// 一秒（1_000 ms）
    pub const SECOND: Self = Self { ms: MS_PER_SEC };
    /// 一分钟（60_000 ms）
    pub const MINUTE: Self = Self { ms: MS_PER_MIN };
    /// 一小时（3_600_000 ms）
    pub const HOUR: Self = Self { ms: MS_PER_HOUR };
    /// 一天（86_400_000 ms）
    pub const DAY: Self = Self { ms: MS_PER_DAY };
    /// 一周（604_800_000 ms）；最小刻度 1 ms，无法无损表示亚毫秒单位，
    /// 故不提供 `NANOSECOND` / `MICROSECOND`
    pub const WEEK: Self = Self { ms: MS_PER_WEEK };

    // ===== 构造方法 =====
    pub const fn from_millis(ms: i64) -> Self { Self { ms } }
    pub const fn from_secs(secs: i64) -> Self { Self { ms: secs * MS_PER_SEC } }
    pub const fn from_mins(mins: i64) -> Self { Self { ms: mins * MS_PER_MIN } }
    pub const fn from_hours(hours: i64) -> Self { Self { ms: hours * MS_PER_HOUR } }
    pub const fn from_days(days: i64) -> Self { Self { ms: days * MS_PER_DAY } }
    pub const fn from_weeks(weeks: i64) -> Self { Self { ms: weeks * MS_PER_WEEK } }
    pub const fn zero() -> Self { Self { ms: 0 } }

    // ===== 对齐 std::time::Duration 的亚毫秒构造（截断到 1 ms 刻度）=====

    /// 由微秒创建，不足 1 ms 的部分截断丢弃；超出 `i64` 毫秒范围时 panic
    pub const fn from_micros(micros: u64) -> Self {
        let ms = (micros / 1_000) as i128;
        assert!(ms <= i64::MAX as i128, "overflow when converting micros to Duration");
        Self { ms: ms as i64 }
    }

    /// 由纳秒创建，不足 1 ms 的部分截断丢弃；超出 `i64` 毫秒范围时 panic
    pub const fn from_nanos(nanos: u64) -> Self {
        let ms = (nanos / 1_000_000) as i128;
        assert!(ms <= i64::MAX as i128, "overflow when converting nanos to Duration");
        Self { ms: ms as i64 }
    }

    /// 由 `u128` 纳秒创建，不足 1 ms 的部分截断丢弃；超出 `i64` 毫秒范围时 panic
    pub const fn from_nanos_u128(nanos: u128) -> Self {
        let ms = nanos / 1_000_000;
        assert!(ms <= i64::MAX as u128, "overflow when converting u128 nanos to Duration");
        Self { ms: ms as i64 }
    }

    // ===== 便捷构造方法 =====
    pub const fn from_hms(hours: i64, minutes: i64, seconds: i64) -> Self {
        Self::from_hours(hours).min(minutes).s(seconds)
    }

    pub const fn from_hms_milli(hours: i64, minutes: i64, seconds: i64, millis: i64) -> Self {
        Self::from_hours(hours).min(minutes).s(seconds).ms(millis)
    }

    // ===== 视图方法 =====
    pub const fn as_millis(&self) -> i64 { self.ms }
    pub const fn as_secs(&self) -> i64 { self.ms.div_euclid(MS_PER_SEC) }
    pub const fn as_mins(&self) -> i64 { self.ms.div_euclid(MS_PER_MIN) }
    pub const fn as_hours(&self) -> i64 { self.ms.div_euclid(MS_PER_HOUR) }
    pub const fn as_days(&self) -> i64 { self.ms.div_euclid(MS_PER_DAY) }
    pub const fn as_weeks(&self) -> i64 { self.ms.div_euclid(MS_PER_WEEK) }

    pub const fn is_zero(&self) -> bool { self.ms == 0 }
    pub const fn is_positive(&self) -> bool { self.ms > 0 }
    pub const fn is_negative(&self) -> bool { self.ms < 0 }
    pub const fn is_non_negative(&self) -> bool { self.ms >= 0 }

    // ===== const 比较方法 =====
    pub const fn lt(self, other: Self) -> bool { self.ms < other.ms }
    pub const fn le(self, other: Self) -> bool { self.ms <= other.ms }
    pub const fn eq(self, other: Self) -> bool { self.ms == other.ms }

    // ===== 链式方法（周作为最大单位，仅由 from_weeks 构造） =====
    pub const fn ms(self, ms: i64) -> Self { Self { ms: self.ms + ms } }
    pub const fn s(self, secs: i64) -> Self { Self { ms: self.ms + secs * MS_PER_SEC } }
    pub const fn min(self, mins: i64) -> Self { Self { ms: self.ms + mins * MS_PER_MIN } }
    pub const fn h(self, hours: i64) -> Self { Self { ms: self.ms + hours * MS_PER_HOUR } }
    pub const fn d(self, days: i64) -> Self { Self { ms: self.ms + days * MS_PER_DAY } }

    pub const fn add(self, other: Duration) -> Self { Self { ms: self.ms + other.ms } }
    pub const fn sub(self, other: Duration) -> Self { Self { ms: self.ms - other.ms } }
    pub const fn neg(self) -> Self { Self { ms: -self.ms } }
    pub const fn abs(self) -> Self { Self { ms: self.ms.abs() } }

    pub const fn as_hms_tuple(&self) -> (i64, i64, i64) {
        let hours = self.as_hours();
        let rem_ms = self.ms.rem_euclid(MS_PER_HOUR);  // 剩余毫秒数 (0 ~ 3,599,999)
        let minutes = rem_ms / MS_PER_MIN;              // 分钟数 (0 ~ 59)
        let rem_ms = rem_ms % MS_PER_MIN;               // 剩余毫秒数 (0 ~ 59,999)
        let seconds = rem_ms / MS_PER_SEC;              // 秒数 (0 ~ 59)
        (hours, minutes, seconds)
    }

    /// 分解为 (小时, 分钟, 秒, 毫秒) 元组
    pub const fn as_hms_ms_tuple(&self) -> (i64, i64, i64, i64) {
        let hours = self.as_hours();
        let rem_ms = self.ms.rem_euclid(MS_PER_HOUR);
        let minutes = rem_ms / MS_PER_MIN;
        let rem_ms = rem_ms % MS_PER_MIN;
        let seconds = rem_ms / MS_PER_SEC;
        let millis = rem_ms % MS_PER_SEC;
        (hours, minutes, seconds, millis)
    }

    // ============================================================
    // 子单位字段提取（sub<更大单位>_<子单位>，与标准库 subsec_* 风格一致）
    // 一周内的天 0-6 / 一天内的小时 0-23 / 0-59 / 0-999
    // ============================================================

    /// 获取一周内的第几天（0-6，0 表示第 0 天；与 [`Self::as_weeks`] 配套）
    ///
    /// 这是纯时长在 7 天周期内的天序（从 [`Self::ZERO`] 所在的第 0 天起算），
    /// 与具体日期的星期几无关；星期几由 [`crate::DateTime::weekday`] 结合时区计算。
    pub const fn subweek_day(&self) -> i64 {
        self.ms.rem_euclid(MS_PER_WEEK) / MS_PER_DAY
    }

    /// 获取一天内的小时数（0-23；与 [`Self::as_days`] 配套）
    pub const fn subday_hour(&self) -> i64 {
        self.ms.rem_euclid(MS_PER_DAY) / MS_PER_HOUR
    }

    /// 获取一小时内的分钟数（0-59；与 [`Self::as_hours`] 配套）
    pub const fn subhour_minute(&self) -> i64 {
        self.ms.rem_euclid(MS_PER_HOUR) / MS_PER_MIN
    }

    /// 获取一分钟内的秒数（0-59；与 [`Self::as_mins`] 配套）
    pub const fn subminute_second(&self) -> i64 {
        self.ms.rem_euclid(MS_PER_MIN) / MS_PER_SEC
    }

    /// 获取一秒内的毫秒数（0-999；与 [`Self::as_secs`] 配套）
    pub const fn subsecond_millis(&self) -> i64 {
        self.ms.rem_euclid(MS_PER_SEC)
    }

    // ============================================================
    // 重置方法（将指定子单位字段设置为指定值，其他字段保持不变）
    // ============================================================

    /// 重置一周内的第几天为指定值（0-6，0 表示第 0 天，保留周数与日内时间）
    ///
    /// 与 [`Self::with_subday_hour`] 等同构，仅调整纯时长在 7 天周期内的天序，
    /// 与星期几无关；需要按日期求星期几时请使用 [`crate::DateTime::weekday`]。
    pub const fn with_subweek_day(self, subweek_day: i64) -> Self {
        debug_assert!(subweek_day >= 0 && subweek_day <= 6, "subweek_day must be between 0 and 6");
        self.d(subweek_day - self.subweek_day())
    }

    /// 重置一天内的小时数为指定值（保留周数、天数、分钟、秒、毫秒；与 [`Self::subday_hour`] 对应）
    pub const fn with_subday_hour(self, subday_hour: i64) -> Self {
        self.h(subday_hour - self.subday_hour())
    }

    /// 重置一小时内的分钟数为指定值（保留天、小时、秒、毫秒；与 [`Self::subhour_minute`] 对应）
    pub const fn with_subhour_minute(self, subhour_minute: i64) -> Self {
        debug_assert!(subhour_minute >= 0 && subhour_minute <= 59, "subhour_minute must be between 0 and 59");
        self.min(subhour_minute - self.subhour_minute())
    }

    /// 重置一分钟内的秒数为指定值（保留天、小时、分钟、毫秒；与 [`Self::subminute_second`] 对应）
    pub const fn with_subminute_second(self, subminute_second: i64) -> Self {
        debug_assert!(subminute_second >= 0 && subminute_second <= 59, "subminute_second must be between 0 and 59");
        self.s(subminute_second - self.subminute_second())
    }

    /// 重置一秒内的毫秒数为指定值（保留天、小时、分钟、秒；与 [`Self::subsecond_millis`] 对应）
    pub const fn with_subsecond_millis(self, subsecond_millis: i64) -> Self {
        debug_assert!(subsecond_millis >= 0 && subsecond_millis <= 999, "subsecond_millis must be between 0 and 999");
        self.ms(subsecond_millis - self.subsecond_millis())
    }
}

// ============================================================
// 对齐 std::time::Duration 的扩展读取与安全运算（非破坏性）
// 全部沿用 i64 有符号语义：checked_* 只检查溢出，不禁止负值；
// saturating_* 在 [MIN, MAX] 内饱和；乘除标量与 Mul<i64>/Div<i64> 一致。
// 最小刻度 1 ms，亚毫秒构造会截断到毫秒。
// ============================================================
impl Duration {
    /// 总微秒数（用 `i128` 避免 `i64` 毫秒乘法溢出）
    pub const fn as_micros(&self) -> i128 {
        (self.ms as i128) * 1_000
    }

    /// 总纳秒数（用 `i128` 避免 `i64` 毫秒乘法溢出）
    pub const fn as_nanos(&self) -> i128 {
        (self.ms as i128) * 1_000_000
    }

    /// 绝对差值；跨越 `i64::MIN` / `i64::MAX` 导致结果超界时饱和到 [`Self::MAX`]
    pub const fn abs_diff(self, other: Self) -> Self {
        let d = self.ms.abs_diff(other.ms);
        if d > i64::MAX as u64 {
            Self::MAX
        } else {
            Self { ms: d as i64 }
        }
    }

    /// 溢出时返回 `None`
    pub const fn checked_add(self, rhs: Self) -> Option<Self> {
        match self.ms.checked_add(rhs.ms) {
            Some(ms) => Some(Self { ms }),
            None => None,
        }
    }

    /// 饱和到 [`Self::MIN`] / [`Self::MAX`]
    pub const fn saturating_add(self, rhs: Self) -> Self {
        Self { ms: self.ms.saturating_add(rhs.ms) }
    }

    /// 溢出时返回 `None`
    pub const fn checked_sub(self, rhs: Self) -> Option<Self> {
        match self.ms.checked_sub(rhs.ms) {
            Some(ms) => Some(Self { ms }),
            None => None,
        }
    }

    /// 饱和到 [`Self::MIN`] / [`Self::MAX`]
    pub const fn saturating_sub(self, rhs: Self) -> Self {
        Self { ms: self.ms.saturating_sub(rhs.ms) }
    }

    /// `Mul<i64>` 的溢出检查版本
    pub const fn checked_mul(self, rhs: i64) -> Option<Self> {
        match self.ms.checked_mul(rhs) {
            Some(ms) => Some(Self { ms }),
            None => None,
        }
    }

    /// `Mul<i64>` 的饱和版本
    pub const fn saturating_mul(self, rhs: i64) -> Self {
        Self { ms: self.ms.saturating_mul(rhs) }
    }

    /// `Div<i64>` 的除零/溢出检查版本
    pub const fn checked_div(self, rhs: i64) -> Option<Self> {
        if rhs == 0 {
            return None;
        }
        match self.ms.checked_div(rhs) {
            Some(ms) => Some(Self { ms }),
            None => None,
        }
    }
}

// ===== 运算符重载 =====
impl Add<Duration> for Duration {
    type Output = Self;
    fn add(self, rhs: Duration) -> Self { self.add(rhs) }
}

impl Sub<Duration> for Duration {
    type Output = Self;
    fn sub(self, rhs: Duration) -> Self { self.sub(rhs) }
}

impl Mul<i64> for Duration {
    type Output = Self;
    fn mul(self, rhs: i64) -> Self { Self { ms: self.ms * rhs } }
}

impl Mul<Duration> for i64 {
    type Output = Duration;
    fn mul(self, rhs: Duration) -> Duration { rhs * self }
}

impl Div<i64> for Duration {
    type Output = Self;
    fn div(self, rhs: i64) -> Self { Self { ms: self.ms / rhs } }
}

impl Neg for Duration {
    type Output = Self;
    fn neg(self) -> Self { self.neg() }
}

impl AddAssign<Duration> for Duration {
    fn add_assign(&mut self, rhs: Duration) {
        self.ms += rhs.ms;
    }
}

impl SubAssign<Duration> for Duration {
    fn sub_assign(&mut self, rhs: Duration) {
        self.ms -= rhs.ms;
    }
}

impl MulAssign<i64> for Duration {
    fn mul_assign(&mut self, rhs: i64) {
        self.ms *= rhs;
    }
}

impl DivAssign<i64> for Duration {
    fn div_assign(&mut self, rhs: i64) {
        self.ms /= rhs;
    }
}

impl core::iter::Sum for Duration {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Duration::zero(), |acc, d| acc.add(d))
    }
}

impl<'a> core::iter::Sum<&'a Duration> for Duration {
    fn sum<I: Iterator<Item = &'a Duration>>(iter: I) -> Self {
        iter.fold(Duration::zero(), |acc, d| acc.add(*d))
    }
}

// ============================================================
// 符号-绝对值分解（供展示 / ISO 输出使用）
// ============================================================
impl Duration {
    /// 分解为 (符号, |时|, |分|, |秒|)，符号 ∈ {-1, 0, +1}
    ///
    /// 与 `as_hms_tuple` 的区别：
    /// - `as_hms_tuple`：字段式，首位带符号、后续字段全正（如 -3661s → (-2, 58, 59)）
    /// - `as_hms_signed`：符号 + 绝对值（如 -3661s → (-1, 1, 1, 1)）
    ///
    /// 适合人类可读展示，如 "-(1h 1m 1s)"
    pub const fn as_hms_signed(&self) -> (i64, i64, i64, i64) {
        let sign = if self.ms < 0 { -1 } else if self.ms > 0 { 1 } else { 0 };
        let abs = self.ms.abs();
        let h = abs / MS_PER_HOUR;
        let rem = abs % MS_PER_HOUR;
        let m = rem / MS_PER_MIN;
        let rem = rem % MS_PER_MIN;
        let s = rem / MS_PER_SEC;
        (sign, h, m, s)
    }

    /// 分解为 (符号, |时|, |分|, |秒|, |毫秒|)，符号 ∈ {-1, 0, +1}
    pub const fn as_hms_ms_signed(&self) -> (i64, i64, i64, i64, i64) {
        let sign = if self.ms < 0 { -1 } else if self.ms > 0 { 1 } else { 0 };
        let abs = self.ms.abs();
        let h = abs / MS_PER_HOUR;
        let rem = abs % MS_PER_HOUR;
        let m = rem / MS_PER_MIN;
        let rem = rem % MS_PER_MIN;
        let s = rem / MS_PER_SEC;
        let ms = rem % MS_PER_SEC;
        (sign, h, m, s, ms)
    }
}



// ============================================================
// 2 的幂档位量化（倒计时 / 休眠阶梯共用）
// ============================================================

/// 不超过 `gap` 的最大 2 的幂（毫秒档位），`gap <= 0` 时返回 0
///
/// 例如 `pow2_floor(65_535) = 32_768`、`pow2_floor(1) = 1`、
/// `pow2_floor(i64::MAX) = 1 << 62`。只做最高位定位与一次移位，无整数除法，
/// 可在 `const` 上下文中直接求值；`no_std` 下同样可用，也可独立用于任意倒计时显示。
pub const fn pow2_floor(gap: i64) -> i64 {
    if gap <= 0 {
        return 0;
    }
    let mut shift = 63 - gap.leading_zeros() as i64;
    if shift > 62 { shift = 62; } // i64::MAX 时避免 1i64 << 63 溢出
    1i64 << shift
}

// ============================================================
// 测试
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pow2_floor_boundaries() {
        const C1: i64 = pow2_floor(65_535);
        const C2: i64 = pow2_floor(i64::MAX);
        assert_eq!(C1, 32_768);
        assert_eq!(C2, 1 << 62);
        assert_eq!(pow2_floor(-1), 0);
        assert_eq!(pow2_floor(0), 0);
        assert_eq!(pow2_floor(1), 1);
        assert_eq!(pow2_floor(3), 2);
        assert_eq!(pow2_floor(7), 4);
        assert_eq!(pow2_floor(8), 8);
        assert_eq!(pow2_floor(65_536), 65_536);
        assert_eq!(pow2_floor(1 << 26), 1 << 26);
    }

    #[test]
    fn pow2_floor_quantization() {
        for gap in 1..=100_000 {
            let q = pow2_floor(gap);
            assert!(q > 0 && q <= gap, "gap={gap} q={q}");
            assert_eq!(q.count_ones(), 1, "gap={gap} q={q}");
            assert!(gap < 2 * q, "gap={gap} q={q}");
        }
    }

    #[test]
    fn test_boundary_constants() {
        const Z: Duration = Duration::ZERO;
        const MIN: Duration = Duration::MIN;
        const MAX: Duration = Duration::MAX;

        assert_eq!(Z, Duration::zero());
        assert!(Z.is_zero());
        assert_eq!(MIN.as_millis(), i64::MIN);
        assert_eq!(MAX.as_millis(), i64::MAX);
        assert!(MIN.lt(Z) && Z.lt(MAX));
        // 边界值在字段提取与周域计算中同样安全（rem_euclid / div_euclid 不溢出）
        assert!((0..=6).contains(&MIN.subweek_day()));
        assert_eq!(MAX.subsecond_millis(), 807);
    }

    #[test]
    fn test_construction() {
        assert_eq!(Duration::from_millis(1000).as_millis(), 1000);
        assert_eq!(Duration::from_secs(1).as_millis(), 1000);
        assert_eq!(Duration::from_mins(1).as_millis(), 60_000);
        assert_eq!(Duration::from_hours(1).as_millis(), 3_600_000);
        assert_eq!(Duration::from_days(1).as_millis(), 86_400_000);
        assert_eq!(Duration::from_weeks(1).as_millis(), 604_800_000);
        assert_eq!(Duration::zero().as_millis(), 0);
    }

    #[test]
    fn test_chain() {
        let d = Duration::from_hours(3).min(45).s(5);
        assert_eq!(d.as_millis(), 3 * 3_600_000 + 45 * 60_000 + 5 * 1000);

        let d = Duration::from_days(1).h(2).min(30);
        assert_eq!(d.as_millis(), 86_400_000 + 2 * 3_600_000 + 30 * 60_000);

        let d = Duration::from_weeks(2).d(3);
        assert_eq!(d.as_millis(), 2 * 604_800_000 + 3 * 86_400_000);

        let d = Duration::from_secs(1).ms(500);
        assert_eq!(d.as_millis(), 1500);
    }

    #[test]
    fn test_to_methods() {
        let d = Duration::from_secs(3661);
        assert_eq!(d.as_secs(), 3661);
        assert_eq!(d.as_mins(), 61);
        assert_eq!(d.as_hours(), 1);
        assert_eq!(d.as_days(), 0);

        // 负数向下取整
        let d = Duration::from_secs(-3661);
        assert_eq!(d.as_secs(), -3661);
        assert_eq!(d.as_mins(), -62);
        assert_eq!(d.as_hours(), -2);

        let d = Duration::from_millis(-500);
        assert_eq!(d.as_secs(), -1);
    }

    #[test]
    fn test_operators() {
        let d1 = Duration::from_secs(3);
        let d2 = Duration::from_secs(5);

        assert_eq!((d1 + d2).as_millis(), 8000);
        assert_eq!((d2 - d1).as_millis(), 2000);
        assert_eq!((d1 * 2).as_millis(), 6000);
        assert_eq!((d2 / 2).as_millis(), 2500);

        assert_eq!((-d1).as_millis(), -3000);
        assert_eq!(d1.neg().as_millis(), -3000);
    }

    #[test]
    fn test_scalar_operator_forms() {
        let d = Duration::from_secs(3);
        assert_eq!((2 * d).as_millis(), 6000);
        assert_eq!((-2 * d).as_millis(), -6000);

        let mut x = Duration::from_secs(3);
        x *= 2;
        assert_eq!(x.as_millis(), 6000);
        x /= 3;
        assert_eq!(x.as_millis(), 2000);

        // 负数整数除法向零截断，与 Div<i64> 一致
        let mut y = Duration::from_millis(-5);
        y /= 2;
        assert_eq!(y.as_millis(), -2);
    }

    #[test]
    fn test_abs() {
        let d = Duration::from_secs(-3);
        assert_eq!(d.abs().as_millis(), 3000);
        assert_eq!(d.abs().as_secs(), 3);
    }

    #[test]
    fn test_is_zero_positive_negative() {
        assert!(Duration::zero().is_zero());
        assert!(Duration::from_secs(1).is_positive());
        assert!(Duration::from_secs(-1).is_negative());
    }

    #[test]
    fn test_sum() {
        let durations = vec![
            Duration::from_secs(1),
            Duration::from_secs(2),
            Duration::from_secs(3),
        ];
        let total: Duration = durations.iter().sum();
        assert_eq!(total.as_secs(), 6);

        let total: Duration = durations.into_iter().sum();
        assert_eq!(total.as_secs(), 6);
    }

    #[test]
    fn test_from_hms() {
        let d = Duration::from_hms(1, 30, 15);
        assert_eq!(d.as_secs(), 5415);
        assert_eq!(d.as_millis(), 5_415_000);
        
        let d = Duration::from_hms_milli(1, 30, 15, 500);
        assert_eq!(d.as_millis(), 5_415_500);
    }

    #[test]
    fn test_add_assign() {
        let mut d1 = Duration::from_secs(3);
        let d2 = Duration::from_secs(5);
        d1 += d2;
        assert_eq!(d1.as_secs(), 8);
    }

    #[test]
    fn test_sub_assign() {
        let mut d1 = Duration::from_secs(8);
        let d2 = Duration::from_secs(5);
        d1 -= d2;
        assert_eq!(d1.as_secs(), 3);
    }

    #[test]
    fn test_as_hms_tuple() {
        // 正数
        assert_eq!(Duration::from_secs(3661).as_hms_tuple(), (1, 1, 1));
        assert_eq!(Duration::from_secs(3600).as_hms_tuple(), (1, 0, 0));
        assert_eq!(Duration::from_secs(60).as_hms_tuple(), (0, 1, 0));
        assert_eq!(Duration::from_secs(1).as_hms_tuple(), (0, 0, 1));
        assert_eq!(Duration::from_secs(0).as_hms_tuple(), (0, 0, 0));
        
        // 负数（div_euclid 语义）
        assert_eq!(Duration::from_secs(-3661).as_hms_tuple(), (-2, 58, 59));
        assert_eq!(Duration::from_secs(-3600).as_hms_tuple(), (-1, 0, 0));
        assert_eq!(Duration::from_secs(-60).as_hms_tuple(), (-1, 59, 0));  // -3600 + 3540
        assert_eq!(Duration::from_secs(-1).as_hms_tuple(), (-1, 59, 59));
        assert_eq!(Duration::from_secs(-59).as_hms_tuple(), (-1, 59, 1));
        
        // 混合
        let d = Duration::from_hms(2, 30, 15).ms(500);
        assert_eq!(d.as_hms_tuple(), (2, 30, 15));
    }

    #[test]
    fn test_duration_field_methods() {
        // 跨天测试：25小时1分1秒500毫秒
        let d = Duration::from_secs(25 * 3600 + 61).ms(500);
        
        assert_eq!(d.as_hours(), 25);      // 总小时数
        assert_eq!(d.subday_hour(), 1);    // 一天内小时数 (25-24=1)
        assert_eq!(d.subhour_minute(), 1);
        assert_eq!(d.subminute_second(), 1);
        assert_eq!(d.subsecond_millis(), 500);
        
        // 正常情况
        let d = Duration::from_millis(3_661_500);
        assert_eq!(d.subday_hour(), 1);
        assert_eq!(d.subhour_minute(), 1);
        assert_eq!(d.subminute_second(), 1);
        assert_eq!(d.subsecond_millis(), 500);
        
        // 零值
        let d = Duration::zero();
        assert_eq!(d.subday_hour(), 0);
        assert_eq!(d.subhour_minute(), 0);
        assert_eq!(d.subminute_second(), 0);
        assert_eq!(d.subsecond_millis(), 0);
    }

    #[test]
    fn test_subweek_day() {
        // 一周内第 0..=6 天，按 7 天循环，负时长同样落在 0..=6
        const D: Duration = Duration::from_days(9);
        const DOW: i64 = D.subweek_day();
        assert_eq!(DOW, 2);
        assert_eq!(D.as_weeks(), 1);
        assert_eq!(Duration::from_days(7).subweek_day(), 0);
        assert_eq!(Duration::from_days(6).subweek_day(), 6);
        assert_eq!(Duration::from_days(-1).subweek_day(), 6);
        assert_eq!(Duration::from_days(-7).subweek_day(), 0);
        assert_eq!(Duration::from_days(-8).subweek_day(), 6);
        assert_eq!(Duration::from_days(-9).subweek_day(), 5);
        assert_eq!(Duration::from_millis(MS_PER_WEEK - 1).subweek_day(), 6);
        assert_eq!(Duration::zero().subweek_day(), 0);
    }

    #[test]
    fn test_with_subweek_day() {
        // 一周内第 0..=6 天；仅重置周内天序，保留周数与日内时间
        const D: Duration = Duration::from_days(9).h(9).min(30).s(15).ms(500); // 第 1 周第 2 天
        const FIRST: Duration = D.with_subweek_day(0);
        const LAST: Duration = D.with_subweek_day(6);
        assert_eq!(FIRST.as_weeks(), 1);
        assert_eq!(FIRST.subweek_day(), 0);
        assert_eq!(FIRST.subday_hour(), 9);
        assert_eq!(FIRST.subhour_minute(), 30);
        assert_eq!(FIRST.subminute_second(), 15);
        assert_eq!(FIRST.subsecond_millis(), 500);
        assert_eq!(LAST.subweek_day(), 6);
        assert_eq!(LAST.as_weeks(), 1);
        assert_eq!(D.with_subweek_day(2), D);
        // 负时长同样按 7 天周期归位
        let neg = Duration::from_days(-1).with_subweek_day(0);
        assert_eq!(neg.as_weeks(), -1);
        assert_eq!(neg.subweek_day(), 0);
    }
    #[test]
    fn test_chain_const() {
        const D: Duration = Duration::from_hours(3).min(45).s(5);
        assert_eq!(D.as_millis(), 3 * 3_600_000 + 45 * 60_000 + 5 * 1000);
    }

    #[test]
    fn test_from_hms_const() {
        const D: Duration = Duration::from_hms(1, 30, 15);
        assert_eq!(D.as_secs(), 5415);
    }
    
    #[test]
    fn test_with_methods() {
        let d = Duration::from_hms(2, 30, 15).ms(500);
        
        assert_eq!(d.with_subday_hour(5).as_hms_tuple(), (5, 30, 15));
        assert_eq!(d.with_subhour_minute(45).as_hms_tuple(), (2, 45, 15));
        assert_eq!(d.with_subminute_second(0).as_hms_tuple(), (2, 30, 0));
        assert_eq!(d.with_subsecond_millis(0).as_millis(), 2 * 3_600_000 + 30 * 60_000 + 15 * 1000);
    }

    #[test]
    fn test_as_hms_signed() {
        // 正数
        assert_eq!(Duration::from_secs(3661).as_hms_signed(), (1, 1, 1, 1));
        assert_eq!(Duration::from_secs(3600).as_hms_signed(), (1, 1, 0, 0));
        assert_eq!(Duration::from_secs(60).as_hms_signed(),   (1, 0, 1, 0));
        assert_eq!(Duration::from_secs(1).as_hms_signed(),    (1, 0, 0, 1));
        assert_eq!(Duration::zero().as_hms_signed(),          (0, 0, 0, 0));

        // 负数：符号统一为 -1，其余为绝对值
        assert_eq!(Duration::from_secs(-3661).as_hms_signed(), (-1, 1, 1, 1));
        assert_eq!(Duration::from_secs(-3600).as_hms_signed(), (-1, 1, 0, 0));
        assert_eq!(Duration::from_secs(-60).as_hms_signed(),   (-1, 0, 1, 0));
        assert_eq!(Duration::from_secs(-1).as_hms_signed(),    (-1, 0, 0, 1));
    }

    #[test]
    fn test_as_hms_ms_signed() {
        let d = Duration::from_hms_milli(2, 30, 15, 500);
        assert_eq!(d.as_hms_ms_signed(),          (1, 2, 30, 15, 500));
        assert_eq!((-d).as_hms_ms_signed(),       (-1, 2, 30, 15, 500));
        assert_eq!(Duration::zero().as_hms_ms_signed(), (0, 0, 0, 0, 0));
    }

    #[test]
    fn test_unit_constants() {
        assert_eq!(Duration::MILLISECOND, Duration::from_millis(1));
        assert_eq!(Duration::SECOND, Duration::from_millis(1_000));
        assert_eq!(Duration::MINUTE, Duration::from_millis(60_000));
        assert_eq!(Duration::HOUR, Duration::from_millis(3_600_000));
        assert_eq!(Duration::DAY, Duration::from_millis(86_400_000));
        assert_eq!(Duration::WEEK, Duration::from_millis(604_800_000));
        const W: Option<Duration> = Duration::DAY.checked_mul(7);
        assert_eq!(W, Some(Duration::WEEK));
        assert_eq!(5 * Duration::SECOND, Duration::from_millis(5_000));
        const ONE_MIN: Option<Duration> = Duration::SECOND.checked_mul(60);
        assert_eq!(ONE_MIN, Some(Duration::MINUTE));
    }

    #[test]
    fn test_std_aligned_submillis_and_i128_reads() {
        assert_eq!(Duration::from_micros(1_999).as_millis(), 1);
        assert_eq!(Duration::from_nanos(2_999_999_999).as_millis(), 2999);
        assert_eq!(Duration::from_nanos_u128(2_999_999_999).as_millis(), 2999);
        assert_eq!(Duration::from_millis(-1).as_micros(), -1_000);
        assert_eq!(Duration::from_millis(-1).as_nanos(), -1_000_000);
        assert_eq!(Duration::MAX.as_nanos(), i64::MAX as i128 * 1_000_000);
    }

    #[test]
    fn test_checked_saturating_abs_diff() {
        assert_eq!(Duration::MAX.checked_add(Duration::from_millis(1)), None);
        assert_eq!(Duration::MAX.saturating_add(Duration::from_millis(1)), Duration::MAX);
        assert_eq!(Duration::MIN.checked_sub(Duration::from_millis(1)), None);
        assert_eq!(Duration::MIN.saturating_sub(Duration::from_millis(1)), Duration::MIN);
        // 有符号语义：允许负值结果
        assert_eq!(
            Duration::from_millis(1).checked_sub(Duration::from_millis(2)),
            Some(Duration::from_millis(-1))
        );
        assert_eq!(Duration::MAX.checked_mul(2), None);
        assert_eq!(Duration::MIN.saturating_mul(2), Duration::MIN);
        assert_eq!(Duration::from_millis(4).checked_div(0), None);
        assert_eq!(Duration::from_millis(-5).checked_div(2), Some(Duration::from_millis(-2)));
        assert_eq!(
            Duration::from_millis(i64::MIN).abs_diff(Duration::from_millis(i64::MAX)),
            Duration::MAX
        );
        assert_eq!(
            Duration::from_millis(10).abs_diff(Duration::from_millis(-5)),
            Duration::from_millis(15)
        );
    }
}