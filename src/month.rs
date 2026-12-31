// ============================================================
// month.rs
// ============================================================

//! 一年中的月份（类型安全标签）
//!
//! 与 [`crate::Weekday`] 同构：`#[repr(i64)]`、数学 0 起步（0 = 一月 … 11 = 十二月），
//! 底层表示统一为 `i64`，全程 `const fn`、零分配、无循环、无查表。
//!
//! 两套口径的对应关系（与星期完全一致）：
//! - **枚举判别值（0-based）**：`Month::January as i64 == 0`，对应 [`crate::Period::subyear_month`] 的 `0..=11`
//! - **日历读数（1-based）**：「第几个月」`1..=12`，对应 [`crate::DateTime::from_ymd`] / [`Month::as_ordinal`]，
//!   由 [`Month::from_ordinal`] / [`Month::as_ordinal`] 衔接
//!
//! ```rust
//! use const_time::{BeijingDateTime, Month};
//!
//! const DT: BeijingDateTime = BeijingDateTime::from_ymd(2026, 7, 11);
//! assert_eq!(DT.subyear_month(), Month::July);            // 0-based 枚举
//! assert_eq!(DT.subyear_month().as_ordinal(), 7);         // 第 7 个月（1-based）
//! assert_eq!(Month::July as i64, 6);                      // 0-based 判别值
//! assert_eq!(Month::from_index(6), Month::July);
//! ```

/// 一年中的月份：`#[repr(i64)]`，0 = 一月 … 11 = 十二月
///
/// 与 [`crate::Weekday`] 一致采用 0 起步判别值；需要「第几个月」（1..=12）时用
/// [`Self::as_ordinal`]，或用 [`Self::from_ordinal`] 从 1-based 日历读数构造。
#[repr(i64)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Month {
    January = 0,
    February = 1,
    March = 2,
    April = 3,
    May = 4,
    June = 5,
    July = 6,
    August = 7,
    September = 8,
    October = 9,
    November = 10,
    December = 11,
}

impl Month {
    /// 由 `0..=11` 的年内月位映射到枚举（无 unsafe，非法值直接 panic）
    ///
    /// 可直接承接 [`crate::Period::subyear_month`] 的返回值。
    pub const fn from_index(n: i64) -> Self {
        match n {
            0 => Self::January,
            1 => Self::February,
            2 => Self::March,
            3 => Self::April,
            4 => Self::May,
            5 => Self::June,
            6 => Self::July,
            7 => Self::August,
            8 => Self::September,
            9 => Self::October,
            10 => Self::November,
            11 => Self::December,
            _ => panic!("invalid month index"), // n ∈ 0..=11，其余为非法值
        }
    }

    /// 由「第几个月」（1..=12，与 [`crate::DateTime::from_ymd`] 同口径）映射到枚举
    pub const fn from_ordinal(ordinal: i64) -> Self {
        Self::from_index(ordinal - 1)
    }

    /// 返回「第几个月」（1..=12）
    pub const fn as_ordinal(self) -> i64 {
        self as i64 + 1
    }
}

#[cfg(test)]
mod tests {
    use crate::{BeijingDateTime, Month, Period};

    const ALL: [Month; 12] = [
        Month::January,
        Month::February,
        Month::March,
        Month::April,
        Month::May,
        Month::June,
        Month::July,
        Month::August,
        Month::September,
        Month::October,
        Month::November,
        Month::December,
    ];

    #[test]
    fn index_and_ordinal_roundtrip() {
        for (i, month) in ALL.iter().enumerate() {
            let i = i as i64;
            assert_eq!(*month as i64, i);
            assert_eq!(Month::from_index(i), *month);
            assert_eq!(month.as_ordinal(), i + 1);
            assert_eq!(Month::from_ordinal(i + 1), *month);
        }
    }

    #[test]
    #[should_panic(expected = "invalid month index")]
    fn from_index_out_of_range() {
        let _ = Month::from_index(12);
    }

    #[test]
    #[should_panic(expected = "invalid month index")]
    fn from_ordinal_out_of_range() {
        let _ = Month::from_ordinal(0);
    }

    #[test]
    fn integrate_with_datetime_and_period() {
        const DT: BeijingDateTime = BeijingDateTime::from_ymd(2026, 7, 11);
        const M: Month = DT.subyear_month();
        // 2026 年 + 6 个月 = 2027 年 7 月，0-based 月位为 6
        const IDX: i64 = Period::from_years(2026).m(6).subyear_month();
        assert_eq!(M, Month::July);
        assert_eq!(M.as_ordinal(), 7);
        assert_eq!(IDX, 6);
        assert_eq!(Month::from_index(IDX), Month::July);
    }
}
