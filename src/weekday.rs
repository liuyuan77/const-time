// ============================================================
// weekday.rs
// ============================================================

//! 星期几与 ISO 8601 周（叠加扩展，不改动核心算法）
//!
//! 以显式常量日期 [`DateTime::WEEK_ANCHOR`]（`2000-02-28 00:00:00.000`，周一）为周循环零点，
//! 统一用 `self.diff(Self::WEEK_ANCHOR)` 在 `i64` 毫秒域推算：
//! 取余得星期几，整除得周一序号；ISO 年与周号再按「本周周四定 ISO 年、1 月 4 日所在周为第 1 周」求得。
//! `Weekday<const OFFSET_MS: i64>` 与 `DateTime<OFFSET_MS>` 共用同一时区泛型参数，
//! 在类型层面绑定星期所属的时区语境；复用 `Duration::day_of_week()` / `as_weeks()`，
//! 全程 i64、无循环、无查表、零分配，O(1) 且 `const fn`。

use crate::DateTime;

/// 星期几：`#[repr(i64)]`，0 = 周一 … 6 = 周日（ISO 周一开局、数学 0 起步，与中国习惯一致）
///
/// 泛型参数 `OFFSET_MS` 与产生它的 `DateTime<OFFSET_MS>` 一致，显式表达「某时区本地日期的星期」。
/// 底层表示就是 `i64`，与库内毫秒 `i64` 体系统一；直接用 `as i64` 取序号（`0..=6`）。
/// 换时区时先 `to_timezone::<TZ>()` 再取 `weekday()`，得到的就是 `Weekday<TZ>`。
#[repr(i64)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Weekday<const OFFSET_MS: i64> {
    Monday = 0,
    Tuesday = 1,
    Wednesday = 2,
    Thursday = 3,
    Friday = 4,
    Saturday = 5,
    Sunday = 6,
}

impl<const OFFSET_MS: i64> Weekday<OFFSET_MS> {
    /// 由 `0..=6` 的周内天序映射到枚举（无 unsafe，非法值直接 panic）
    const fn from_index(n: i64) -> Self {
        match n {
            0 => Self::Monday,
            1 => Self::Tuesday,
            2 => Self::Wednesday,
            3 => Self::Thursday,
            4 => Self::Friday,
            5 => Self::Saturday,
            6 => Self::Sunday,
            _ => panic!("invalid weekday index"), // n ∈ 0..=6，其余为非法值
        }
    }
}

impl<const OFFSET_MS: i64> DateTime<OFFSET_MS> {
    /// 星期与 ISO 周的周一零点锚点：本时区本地 `2000-02-28 00:00:00.000`（周一）
    ///
    /// 本库基准点为 `2000-03-01 00:00:00.000`（周三），向前 2 天即为该周一零点。
    /// 对任意时间 `t`，`t.diff(Self::WEEK_ANCHOR).as_millis()` 就是「自周一 00:00 起经过的毫秒数」，
    /// 后续按 7 天取余得星期、整除得周一序号。
    pub const WEEK_ANCHOR: Self = Self::from_ymd(2000, 2, 28);

    /// 星期几：在 `i64` 毫秒域按 7 天循环直接推算，返回同一时区泛型的 `Weekday<OFFSET_MS>`
    ///
    /// 基准点 `2000-03-01` 为周三，故返回 [`Weekday::Wednesday`]（2）。
    /// 对基准点之前的日期（含负毫秒偏移、公元前年份）同样有效：`rem_euclid` 保证序号落在 `0..=6`。
    ///
    /// ```rust
    /// use const_time::{BeijingDateTime, Timezone, Weekday};
    ///
    /// const BASE: BeijingDateTime = BeijingDateTime::from_ymd(2000, 3, 1);
    /// assert_eq!(BASE.weekday(), Weekday::Wednesday);
    /// assert_eq!(BASE.weekday() as i64, 2);
    ///
    /// const DAY: BeijingDateTime = BeijingDateTime::from_ymd(2026, 7, 11).h(1);
    /// assert_eq!(DAY.weekday(), Weekday::Saturday);
    /// // 同一时刻换到 UTC 后是前一天（周五），类型也随之变为 Weekday<{ Timezone::UTC }>
    /// let utc = DAY.to_timezone::<{ Timezone::UTC }>();
    /// assert_eq!(utc.weekday(), Weekday::<{ Timezone::UTC }>::Friday);
    /// ```
    ///
    /// 时区泛型必须一致，不能把北京时间日期的星期当作 UTC 的星期：
    ///
    /// ```compile_fail
    /// use const_time::{BeijingDateTime, Timezone, Weekday};
    /// let bj = BeijingDateTime::from_ymd(2026, 7, 11);
    /// let wrong: Weekday<{ Timezone::UTC }> = bj.weekday();
    /// ```
    pub const fn weekday(self) -> Weekday<OFFSET_MS> {
        Weekday::from_index(self.diff(Self::WEEK_ANCHOR).day_of_week())
    }

    /// ISO 8601 周日期：`(iso_year, week, Weekday<OFFSET_MS>)`
    ///
    /// - 周一为一周第一天，第 1 周是包含当年 1 月 4 日（等价于含当年第一个周四）的那一周；
    /// - `iso_year` 由**本周周四**的公历年决定，因此 1 月初可能归属上一 ISO 年、12 月末可能归属下一 ISO 年；
    /// - `week` 范围 `1..=52/53`，由周一序号之差求得（整除）；
    /// - 第三个分量复用 [`Weekday<OFFSET_MS>`]（`0 = 周一 … 6 = 周日`），由取余求得。
    ///   注意 ISO 字符串 `YYYY-Www-D` 中 `D = 1..=7`，本库沿用 0 起步口径，需 `+ 1` 转换。
    ///
    /// 全程 `O(1)`、`const fn`、无循环、无查表、零分配。
    ///
    /// ```rust
    /// use const_time::{BeijingDateTime, Weekday};
    ///
    /// const CROSS: BeijingDateTime = BeijingDateTime::from_ymd(2027, 1, 1);
    /// // 2027-01-01 属于 2026 年第 53 周周五（本库周五 = 4）
    /// assert_eq!(CROSS.iso_ywd(), (2026, 53, Weekday::Friday));
    ///
    /// const NEXT: BeijingDateTime = BeijingDateTime::from_ymd(2027, 1, 4);
    /// assert_eq!(NEXT.iso_ywd(), (2027, 1, Weekday::Monday));
    ///
    /// const BASE: BeijingDateTime = BeijingDateTime::from_ymd(2000, 3, 1);
    /// assert_eq!(BASE.iso_ywd(), (2000, 9, Weekday::Wednesday));
    /// ```
    pub const fn iso_ywd(self) -> (i64, i64, Weekday<OFFSET_MS>) {
        let delta = self.diff(Self::WEEK_ANCHOR); // 起点对齐周一
        let dow = delta.day_of_week(); // 0 = 周一 … 6 = 周日
        let q = delta.as_weeks();      // 自周一锚点起的周序号（整除）

        // ISO 周年 = 本周周四的公历年；dow 为 0..=6，故 3 - dow ∈ -3..=3
        let iso_year = self.d(3 - dow).year();

        // 第 1 周为包含 iso_year-01-04 的那一周
        let q1 = Self::from_ymd(iso_year, 1, 4)
            .diff(Self::WEEK_ANCHOR)
            .as_weeks();
        let week = q - q1 + 1;

        (iso_year, week, Weekday::from_index(dow))
    }
}

#[cfg(test)]
mod tests {
    use crate::{BeijingDateTime, Timezone, UtcDateTime, Weekday};

    #[test]
    fn weekday_around_epoch() {
        // 2000-02-28 周一，02-29 周二，03-01 周三，03-05 周日，03-06 周一
        assert_eq!(BeijingDateTime::from_ymd(2000, 2, 28).weekday(), Weekday::Monday);
        assert_eq!(BeijingDateTime::from_ymd(2000, 2, 29).weekday(), Weekday::Tuesday);
        assert_eq!(BeijingDateTime::from_ymd(2000, 3, 1).weekday(), Weekday::Wednesday);
        assert_eq!(BeijingDateTime::from_ymd(2000, 3, 5).weekday(), Weekday::Sunday);
        assert_eq!(BeijingDateTime::from_ymd(2000, 3, 6).weekday(), Weekday::Monday);
    }

    #[test]
    fn weekday_recent_and_const() {
        const D: BeijingDateTime = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30);
        const W: Weekday<{ Timezone::BEIJING }> = D.weekday();
        assert_eq!(W, Weekday::Saturday);
        assert_eq!(W as i64, 5);
        assert_eq!(BeijingDateTime::from_ymd(2026, 12, 30).weekday(), Weekday::Wednesday);
    }

    #[test]
    fn weekday_follows_timezone() {
        // 同一时刻：北京 2026-07-11 01:00 是周六，UTC 2026-07-10 17:00 是周五
        let bj = BeijingDateTime::from_ymd(2026, 7, 11).h(1);
        let utc = bj.to_timezone::<{ Timezone::UTC }>();
        assert_eq!(bj.weekday(), Weekday::<{ Timezone::BEIJING }>::Saturday);
        assert_eq!(utc.weekday(), Weekday::<{ Timezone::UTC }>::Friday);
        assert_eq!(utc.weekday(), UtcDateTime::from_ymd(2026, 7, 10).weekday());
    }

    #[test]
    fn weekday_400_year_cycle_and_negative_dates() {
        // 公历 400 年 = 146097 天 = 7 × 20871，星期几严格 400 年一循环
        for year in 1600..2000 {
            assert_eq!(
                UtcDateTime::from_ymd(year, 3, 1).weekday(),
                UtcDateTime::from_ymd(year + 400, 3, 1).weekday()
            );
        }
        assert_eq!(UtcDateTime::from_ymd(1600, 3, 1).weekday(), Weekday::Wednesday);
        assert_eq!(UtcDateTime::from_ymd(2000, 3, 1).weekday(), Weekday::Wednesday);
        assert_eq!(UtcDateTime::from_ymd(2400, 3, 1).weekday(), Weekday::Wednesday);
        // 公元前年份同样按 7 天循环外推，结果始终落在 0..=6
        let early = UtcDateTime::from_ymd(-1, 1, 1).weekday();
        assert!((0..=6).contains(&(early as i64)));
    }

    #[test]
    fn weekday_within_day_is_constant() {
        // 同一天的任意毫秒都得到相同星期（毫秒域推算不跨日）
        let d = BeijingDateTime::from_ymd(2026, 12, 30);
        assert_eq!(d.weekday(), d.h(23).min(59).s(59).ms(999).weekday());
    }

    #[test]
    fn iso_ywd_boundaries() {
        // 跨年边界：ISO 周年≠公历年
        assert_eq!(
            UtcDateTime::from_ymd(2027, 1, 1).iso_ywd(),
            (2026, 53, Weekday::Friday)
        );
        assert_eq!(
            UtcDateTime::from_ymd(2027, 1, 4).iso_ywd(),
            (2027, 1, Weekday::Monday)
        );
        assert_eq!(
            UtcDateTime::from_ymd(2019, 12, 30).iso_ywd(),
            (2020, 1, Weekday::Monday)
        );
        assert_eq!(
            UtcDateTime::from_ymd(2020, 12, 31).iso_ywd(),
            (2020, 53, Weekday::Thursday)
        );
        assert_eq!(
            UtcDateTime::from_ymd(2021, 1, 1).iso_ywd(),
            (2020, 53, Weekday::Friday)
        );
        assert_eq!(
            UtcDateTime::from_ymd(2026, 12, 31).iso_ywd(),
            (2026, 53, Weekday::Thursday)
        );
        assert_eq!(
            UtcDateTime::from_ymd(2026, 1, 1).iso_ywd(),
            (2026, 1, Weekday::Thursday)
        );
        // 锚点与基准点
        assert_eq!(
            UtcDateTime::from_ymd(2000, 2, 28).iso_ywd(),
            (2000, 9, Weekday::Monday)
        );
        assert_eq!(
            UtcDateTime::from_ymd(2000, 3, 1).iso_ywd(),
            (2000, 9, Weekday::Wednesday)
        );
    }

    #[test]
    fn iso_ywd_const_and_within_day_and_timezone() {
        const D: BeijingDateTime = BeijingDateTime::from_ymd(2026, 7, 11).h(1);
        const YWD: (i64, i64, Weekday<{ Timezone::BEIJING }>) = D.iso_ywd();
        assert_eq!(YWD, (2026, 28, Weekday::Saturday));
        // h/min/s/ms 是「添加」，01:00 + 22:59:59.999 仍在同一天
        assert_eq!(D.iso_ywd(), D.h(22).min(59).s(59).ms(999).iso_ywd());
        // 同一时刻换到 UTC 是 2026-07-10 17:00，仍在第 28 周但为周五，泛型随之变化
        let utc = D.to_timezone::<{ Timezone::UTC }>();
        assert_eq!(utc.iso_ywd(), (2026, 28, Weekday::<{ Timezone::UTC }>::Friday));
    }
}
