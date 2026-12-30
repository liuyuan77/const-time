// ============================================================
// weekday.rs
// ============================================================

//! 星期几（叠加扩展，不改动核心算法）
//!
//! 以本库基准点 **`2000-03-01`（星期三）** 为第 0 天，按 **7 天一个循环** 直接推算。
//! 复用 `DateTime` 内部毫秒读数换算出的整日偏移，O(1)、`const fn`、无循环、无查表、零分配。

use super::DateTime;

impl<const OFFSET_MS: i64> DateTime<OFFSET_MS> {
    /// 星期几：`1 = 周一`，`2 = 周二`，…，`7 = 周日`（ISO 8601 顺序）
    ///
    /// 基准点 `2000-03-01` 是周三，故返回 `3`。对基准点之前的日期（含负日偏移、
    /// 公元前年份）同样有效，因为整日偏移用 `div_euclid` 向负无穷取整、
    /// 星期序号用 `rem_euclid` 保证非负。
    ///
    /// ```rust
    /// use const_time::BeijingDateTime;
    ///
    /// const BASE: BeijingDateTime = BeijingDateTime::from_ymd(2000, 3, 1);
    /// assert_eq!(BASE.weekday(), 3); // 周三
    ///
    /// const DAY: BeijingDateTime = BeijingDateTime::from_ymd(2026, 7, 11);
    /// assert_eq!(DAY.weekday(), 6); // 周六
    /// ```
    pub const fn weekday(&self) -> u8 {
        // 2000-03-01 = 0 天 = 周三：0 → 3，故 (days + 2).rem_euclid(7) + 1
        let days = self.as_duration().as_days();
        ((days + 2).rem_euclid(7) + 1) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::super::{BeijingDateTime, UtcDateTime};

    #[test]
    fn weekday_around_epoch() {
        // 2000-02-28 周一，02-29 周二，03-01 周三，03-05 周日，03-06 周一
        assert_eq!(BeijingDateTime::from_ymd(2000, 2, 28).weekday(), 1);
        assert_eq!(BeijingDateTime::from_ymd(2000, 2, 29).weekday(), 2);
        assert_eq!(BeijingDateTime::from_ymd(2000, 3, 1).weekday(), 3);
        assert_eq!(BeijingDateTime::from_ymd(2000, 3, 5).weekday(), 7);
        assert_eq!(BeijingDateTime::from_ymd(2000, 3, 6).weekday(), 1);
    }

    #[test]
    fn weekday_recent_and_const() {
        const D: BeijingDateTime = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30);
        const W: u8 = D.weekday();
        assert_eq!(W, 6); // 周六
        assert_eq!(BeijingDateTime::from_ymd(2026, 12, 30).weekday(), 3); // 周三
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
        assert_eq!(UtcDateTime::from_ymd(1600, 3, 1).weekday(), 3);
        assert_eq!(UtcDateTime::from_ymd(2000, 3, 1).weekday(), 3);
        assert_eq!(UtcDateTime::from_ymd(2400, 3, 1).weekday(), 3);
        // 公元前年份同样按 7 天循环外推，不会越界
        let _ = UtcDateTime::from_ymd(-1, 1, 1).weekday();
    }
}
