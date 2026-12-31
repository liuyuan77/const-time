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

use core::ops::{Add, Sub, Mul, Div, Neg, AddAssign, SubAssign};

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
    // ===== 对齐 std::time::Duration 的关联常量 =====

    /// 零时长，与 `std::time::Duration::ZERO` 对应
    pub const ZERO: Self = Self { ms: 0 };
    /// 最大时长（有符号 `i64` 毫秒上界）
    pub const MAX: Self = Self { ms: i64::MAX };
    /// 最负时长
    pub const MIN: Self = Self { ms: i64::MIN };

    /// 一毫秒（1 ms），对应 `std::time::Duration::MILLISECOND`
    pub const MILLISECOND: Self = Self { ms: 1 };
    /// 一秒（1_000 ms），对应 `std::time::Duration::SECOND`
    pub const SECOND: Self = Self { ms: MS_PER_SEC };
    /// 一分钟（60_000 ms），对应 `std::time::Duration::MINUTE`
    pub const MINUTE: Self = Self { ms: MS_PER_MIN };
    /// 一小时（3_600_000 ms），对应 `std::time::Duration::HOUR`
    pub const HOUR: Self = Self { ms: MS_PER_HOUR };
    /// 一天（86_400_000 ms），对应 `std::time::Duration::DAY`
    pub const DAY: Self = Self { ms: MS_PER_DAY };
    /// 一周（604_800_000 ms），对应 `std::time::Duration::WEEK`
    ///
    /// 最小刻度为 1 ms，`NANOSECOND` / `MICROSECOND` 无法无损表示，
    /// 需要亚毫秒单位请使用 [`crate::DurationNs`] 的同名常量。
    pub const WEEK: Self = Self { ms: MS_PER_WEEK };

    // ===== 对齐 std::time::Duration 的构造（亚毫秒截断到 ms，详见各方法） =====

    /// 由微秒创建，截断到毫秒（不足 1 ms 的部分丢弃）
    pub const fn from_micros(micros: u64) -> Self {
        let ms = (micros / 1_000) as i128;
        assert!(ms <= i64::MAX as i128, "overflow when converting micros to Duration");
        Self { ms: ms as i64 }
    }

    /// 由纳秒创建，截断到毫秒（不足 1 ms 的部分丢弃）
    pub const fn from_nanos(nanos: u64) -> Self {
        let ms = (nanos / 1_000_000) as i128;
        assert!(ms <= i64::MAX as i128, "overflow when converting nanos to Duration");
        Self { ms: ms as i64 }
    }

    /// 由 `u128` 纳秒创建，截断到毫秒（超出 `i64` 毫秒范围时 panic）
    pub const fn from_nanos_u128(nanos: u128) -> Self {
        let ms = nanos / 1_000_000;
        assert!(ms <= i64::MAX as u128, "overflow when converting u128 nanos to Duration");
        Self { ms: ms as i64 }
    }

    // ===== 构造方法 =====
    pub const fn from_millis(ms: i64) -> Self { Self { ms } }
    pub const fn from_secs(secs: i64) -> Self { Self { ms: secs * MS_PER_SEC } }
    pub const fn from_mins(mins: i64) -> Self { Self { ms: mins * MS_PER_MIN } }
    pub const fn from_hours(hours: i64) -> Self { Self { ms: hours * MS_PER_HOUR } }
    pub const fn from_days(days: i64) -> Self { Self { ms: days * MS_PER_DAY } }
    pub const fn from_weeks(weeks: i64) -> Self { Self { ms: weeks * MS_PER_WEEK } }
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
    // 字段提取方法（一周内的天 0-6 / 一天内的值 0-23 / 0-59 / 0-999）
    // ============================================================

    /// 一周内的天序（0..=6，0 表示第 0 天；与 [`Self::as_weeks`] 配套）
    ///
    /// 这是纯时长在 7 天周期内的天序（从 [`Self::ZERO`] 所在的第 0 天起算），
    /// 与具体日期的星期几无关；星期几由 [`crate::DateTime::weekday`] 结合时区计算。
    pub const fn subweek_day(&self) -> i64 {
        self.ms.rem_euclid(MS_PER_WEEK) / MS_PER_DAY
    }

    /// 一天内的小时数（0..=23；与 [`Self::as_days`] 配套）
    pub const fn subday_hour(&self) -> i64 {
        self.ms.rem_euclid(MS_PER_DAY) / MS_PER_HOUR
    }

    /// 一小时内的分钟数（0..=59；与 [`Self::as_hours`] 配套）
    pub const fn subhour_minute(&self) -> i64 {
        self.ms.rem_euclid(MS_PER_HOUR) / MS_PER_MIN
    }

    /// 一分钟内的秒数（0..=59；与 [`Self::as_mins`] 配套）
    pub const fn subminute_second(&self) -> i64 {
        self.ms.rem_euclid(MS_PER_MIN) / MS_PER_SEC
    }

    // 一秒内的毫秒部分由 std 对齐的 [`Self::subsec_millis`]（0..1000, u32）提供。

    // ===== 旧名称兼容（保留可用，编译期给出过时提示）=====

    /// 已更名为 [`Self::subday_hour`]
    #[deprecated(note = "use `subday_hour` instead")]
    pub const fn hour(&self) -> i64 { self.subday_hour() }

    /// 已更名为 [`Self::subhour_minute`]
    #[deprecated(note = "use `subhour_minute` instead")]
    pub const fn minute(&self) -> i64 { self.subhour_minute() }

    /// 已更名为 [`Self::subminute_second`]
    #[deprecated(note = "use `subminute_second` instead")]
    pub const fn second(&self) -> i64 { self.subminute_second() }

    /// 已更名为 [`Self::subsec_millis`]（返回 `u32`）
    #[deprecated(note = "use `subsec_millis` instead (returns u32)")]
    pub const fn millis(&self) -> i64 { self.subsec_millis() as i64 }

    // ============================================================
    // 重置方法（将指定字段设置为指定值，其他字段保持不变）
    // ============================================================

    /// 重置一周内的天序为指定值（0-6，0 表示第 0 天，保留周数与日内时间）
    ///
    /// 与 [`Self::with_hour`] 等同构，仅调整纯时长在 7 天周期内的天序，
    /// 与星期几无关；需要按日期设置星期几时请使用 [`crate::Weekday`] 与
    /// [`crate::DateTime::WEEK_ANCHOR`] 配合计算。
    pub const fn with_subweek_day(self, subweek_day: i64) -> Self {
        debug_assert!(subweek_day >= 0 && subweek_day <= 6, "subweek_day must be between 0 and 6");
        self.d(subweek_day - self.subweek_day())
    }

    /// 重置小时为指定值（保留天、分钟、秒、毫秒）
    pub const fn with_hour(self, hour: i64) -> Self {
        self.h(hour - self.subday_hour())
    }

    /// 重置分钟为指定值（保留天、小时、秒、毫秒）
    pub const fn with_minute(self, minute: i64) -> Self {
        debug_assert!(minute >= 0 && minute <= 59, "minute must be between 0 and 59");
        self.min(minute - self.subhour_minute())
    }

    /// 重置秒为指定值（保留天、小时、分钟、毫秒）
    pub const fn with_second(self, second: i64) -> Self {
        debug_assert!(second >= 0 && second <= 59, "second must be between 0 and 59");
        self.s(second - self.subminute_second())
    }

    /// 重置毫秒为指定值（保留天、小时、分钟、秒）
    pub const fn with_millis(self, millis: i64) -> Self {
        debug_assert!(millis >= 0 && millis <= 999, "millis must be between 0 and 999");
        self.ms(millis - self.subsec_millis() as i64)
    }
}

// ============================================================
// 对齐 std::time::Duration 的读取与安全运算（非破坏性扩展）
// 注意：本类型最小刻度为 1 ms 且允许负值；亚毫秒构造会截断，
// 负值调用 std 风格无符号读取方法时按 rem_euclid 定义返回非负亚秒部分。
// 需要纳秒无损精度请使用 crate::DurationNs。
// ============================================================
impl Duration {
    /// 亚秒毫秒部分（0..1000，基于 `rem_euclid`，负时长也落在非负区间）
    pub const fn subsec_millis(&self) -> u32 {
        self.ms.rem_euclid(MS_PER_SEC) as u32
    }

    /// 亚秒微秒部分（0..1_000_000，始终为 1000 的倍数）
    pub const fn subsec_micros(&self) -> u32 {
        self.subsec_millis() * 1_000
    }

    /// 亚秒纳秒部分（0..1_000_000_000，始终为 1_000_000 的倍数）
    pub const fn subsec_nanos(&self) -> u32 {
        self.subsec_millis() * 1_000_000
    }

    /// 总微秒数（用 `i128` 避免 `i64` 毫秒乘法溢出）
    pub const fn as_micros(&self) -> i128 {
        (self.ms as i128) * 1_000
    }

    /// 总纳秒数（用 `i128` 避免 `i64` 毫秒乘法溢出）
    pub const fn as_nanos(&self) -> i128 {
        (self.ms as i128) * 1_000_000
    }

    /// 绝对差值；两端跨越 `i64::MIN`/`i64::MAX` 导致结果超界时饱和到 `MAX`
    pub const fn abs_diff(self, other: Self) -> Self {
        let d = self.ms.abs_diff(other.ms);
        if d > i64::MAX as u64 {
            Self::MAX
        } else {
            Self { ms: d as i64 }
        }
    }

    pub const fn checked_add(self, rhs: Self) -> Option<Self> {
        match self.ms.checked_add(rhs.ms) {
            Some(ms) => Some(Self { ms }),
            None => None,
        }
    }

    pub const fn saturating_add(self, rhs: Self) -> Self {
        Self { ms: self.ms.saturating_add(rhs.ms) }
    }

    /// 结果为负时返回 `None`（与 `std::time::Duration::checked_sub` 对齐）
    pub const fn checked_sub(self, rhs: Self) -> Option<Self> {
        match self.ms.checked_sub(rhs.ms) {
            Some(ms) if ms >= 0 => Some(Self { ms }),
            _ => None,
        }
    }

    /// 结果为负时返回 `ZERO`（与 `std::time::Duration::saturating_sub` 对齐）
    pub const fn saturating_sub(self, rhs: Self) -> Self {
        let ms = self.ms.saturating_sub(rhs.ms);
        Self { ms: if ms < 0 { 0 } else { ms } }
    }

    pub const fn checked_mul(self, rhs: u32) -> Option<Self> {
        match self.ms.checked_mul(rhs as i64) {
            Some(ms) => Some(Self { ms }),
            None => None,
        }
    }

    pub const fn saturating_mul(self, rhs: u32) -> Self {
        Self { ms: self.ms.saturating_mul(rhs as i64) }
    }

    pub const fn checked_div(self, rhs: u32) -> Option<Self> {
        if rhs == 0 {
            return None;
        }
        match self.ms.checked_div(rhs as i64) {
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
    fn mul(self, rhs: Duration) -> Duration { Duration { ms: self * rhs.ms } }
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

impl core::ops::MulAssign<i64> for Duration {
    fn mul_assign(&mut self, rhs: i64) {
        self.ms *= rhs;
    }
}

impl core::ops::DivAssign<i64> for Duration {
    fn div_assign(&mut self, rhs: i64) {
        self.ms /= rhs;
    }
}

impl core::iter::Sum for Duration {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Duration::ZERO, |acc, d| acc.add(d))
    }
}

impl<'a> core::iter::Sum<&'a Duration> for Duration {
    fn sum<I: Iterator<Item = &'a Duration>>(iter: I) -> Self {
        iter.fold(Duration::ZERO, |acc, d| acc.add(*d))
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
// 测试
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_construction() {
        assert_eq!(Duration::from_millis(1000).as_millis(), 1000);
        assert_eq!(Duration::from_secs(1).as_millis(), 1000);
        assert_eq!(Duration::from_mins(1).as_millis(), 60_000);
        assert_eq!(Duration::from_hours(1).as_millis(), 3_600_000);
        assert_eq!(Duration::from_days(1).as_millis(), 86_400_000);
        assert_eq!(Duration::from_weeks(1).as_millis(), 604_800_000);
        assert_eq!(Duration::ZERO.as_millis(), 0);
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
    fn test_abs() {
        let d = Duration::from_secs(-3);
        assert_eq!(d.abs().as_millis(), 3000);
        assert_eq!(d.abs().as_secs(), 3);
    }

    #[test]
    fn test_is_zero_positive_negative() {
        assert!(Duration::ZERO.is_zero());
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
        assert_eq!(d.subsec_millis(), 500);
        
        // 正常情况
        let d = Duration::from_millis(3_661_500);
        assert_eq!(d.subday_hour(), 1);
        assert_eq!(d.subhour_minute(), 1);
        assert_eq!(d.subminute_second(), 1);
        assert_eq!(d.subsec_millis(), 500);
        
        // 零值
        let d = Duration::ZERO;
        assert_eq!(d.subday_hour(), 0);
        assert_eq!(d.subhour_minute(), 0);
        assert_eq!(d.subminute_second(), 0);
        assert_eq!(d.subsec_millis(), 0);
    }

    #[test]
    #[allow(deprecated)]
    fn test_deprecated_field_names() {
        // 旧名称保留可用，返回值与新名称一致，调用时编译器给出过时提示
        let d = Duration::from_millis(3_661_500);
        assert_eq!(d.hour(), d.subday_hour());
        assert_eq!(d.minute(), d.subhour_minute());
        assert_eq!(d.second(), d.subminute_second());
        assert_eq!(d.millis(), d.subsec_millis() as i64);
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
        assert_eq!(Duration::ZERO.subweek_day(), 0);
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
        assert_eq!(FIRST.subsec_millis(), 500);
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
        
        assert_eq!(d.with_hour(5).as_hms_tuple(), (5, 30, 15));
        assert_eq!(d.with_minute(45).as_hms_tuple(), (2, 45, 15));
        assert_eq!(d.with_second(0).as_hms_tuple(), (2, 30, 0));
        assert_eq!(d.with_millis(0).as_millis(), 2 * 3_600_000 + 30 * 60_000 + 15 * 1000);
    }

    #[test]
    fn test_as_hms_signed() {
        // 正数
        assert_eq!(Duration::from_secs(3661).as_hms_signed(), (1, 1, 1, 1));
        assert_eq!(Duration::from_secs(3600).as_hms_signed(), (1, 1, 0, 0));
        assert_eq!(Duration::from_secs(60).as_hms_signed(),   (1, 0, 1, 0));
        assert_eq!(Duration::from_secs(1).as_hms_signed(),    (1, 0, 0, 1));
        assert_eq!(Duration::ZERO.as_hms_signed(),          (0, 0, 0, 0));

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
        assert_eq!(Duration::ZERO.as_hms_ms_signed(), (0, 0, 0, 0, 0));
    }

    #[test]
    fn test_std_aligned_constants_and_constructors() {
        assert_eq!(Duration::default(), Duration::ZERO);
        assert_eq!(Duration::MAX.as_millis(), i64::MAX);
        assert_eq!(Duration::from_secs(2).as_millis(), 2000);
        assert_eq!(Duration::from_micros(1500).as_millis(), 1);
        assert_eq!(Duration::from_nanos(1_500_000).as_millis(), 1);
        assert_eq!(Duration::from_nanos_u128(2_999_999).as_millis(), 2);
    }

    #[test]
    fn test_std_aligned_accessors() {
        let d = Duration::from_millis(1500);
        assert_eq!(d.subsec_millis(), 500);
        assert_eq!(d.subsec_micros(), 500_000);
        assert_eq!(d.subsec_nanos(), 500_000_000);
        assert_eq!(d.as_micros(), 1_500_000);
        assert_eq!(d.as_nanos(), 1_500_000_000);
        let neg = Duration::from_millis(-1);
        assert_eq!(neg.subsec_millis(), 999);
        assert_eq!(neg.as_nanos(), -1_000_000);
    }

    #[test]
    fn test_std_aligned_checked_saturating() {
        assert_eq!(Duration::from_secs(1).checked_add(Duration::from_secs(2)), Some(Duration::from_secs(3)));
        assert_eq!(Duration::MAX.checked_add(Duration::from_millis(1)), None);
        assert_eq!(Duration::MAX.saturating_add(Duration::from_millis(1)), Duration::MAX);
        assert_eq!(Duration::from_millis(1).checked_sub(Duration::from_millis(2)), None);
        assert_eq!(Duration::from_millis(1).saturating_sub(Duration::from_millis(2)), Duration::ZERO);
        assert_eq!(Duration::from_secs(1).checked_mul(3), Some(Duration::from_secs(3)));
        assert_eq!(Duration::checked_div(Duration::from_secs(1), 0), None);
        assert_eq!(Duration::from_secs(3).abs_diff(Duration::from_secs(1)), Duration::from_secs(2));
    }

    #[test]
    fn test_mul_div_assign() {
        let mut d = Duration::from_secs(2);
        d *= 3;
        d /= 2;
        assert_eq!(d, Duration::from_secs(3));
    }

    #[test]
    fn test_unit_constants() {
        const ONE_SECOND: Duration = Duration::SECOND;
        const ONE_WEEK: Duration = Duration::WEEK;

        assert_eq!(ONE_SECOND, Duration::from_millis(1_000));
        assert_eq!(ONE_WEEK, Duration::from_millis(604_800_000));
        assert_eq!(Duration::MILLISECOND, Duration::from_millis(1));
        assert_eq!(Duration::SECOND, Duration::from_millis(1_000));
        assert_eq!(Duration::MINUTE, Duration::from_millis(60_000));
        assert_eq!(Duration::HOUR, Duration::from_millis(3_600_000));
        assert_eq!(Duration::DAY, Duration::from_millis(86_400_000));
        assert_eq!(Duration::WEEK, Duration::DAY * 7);
        assert_eq!(Duration::WEEK, 7 * Duration::DAY);
        assert_eq!(Duration::SECOND * 5, Duration::from_millis(5_000));
        assert_eq!(5 * Duration::SECOND, Duration::from_millis(5_000));
        assert_eq!(-2 * Duration::MINUTE, Duration::from_millis(-120_000));
        assert_eq!(
            2 * Duration::HOUR + 30 * Duration::MINUTE,
            Duration::from_millis(9_000_000)
        );
    }
}