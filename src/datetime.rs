// ============================================================
// datetime.rs
// ============================================================

//! 时间点（DateTime）
//!
//! 以**当前时区 2000-03-01 00:00:00.000** 为零点的本地时间读数。
//! `from_duration()` 与 `from_period()` 都从这个基准点起算：前者按精确毫秒，
//! 后者按年月（2000 年 3 月为第 0 月）。
//!
//! # 三种构造方式
//!
//! 1. **绝对时间**：直接指定年月日时分秒毫秒
//!    `BeijingDateTime::from_ymd(2026, 7, 11).h(1).min(1).s(1).ms(1)`
//!
//! 2. **相对月数**：`from_period` 的参数是「相对基准点 2000-03 的月数」，
//!    不是绝对年月；要表达绝对年月需先减去基准（或直接用法 1 的 `from_ymd`）：
//!    `BeijingDateTime::from_period(
//!        Period::from_years(2026).m(7).sub(Period::from_years(2000).m(3))
//!     ).d(10).h(1)` 表示 2026-07-11 01:00
//!
//! 3. **精确时间段**：从指定时区的基准点（2000-03-01）起算的精确时长(物理时间单位)
//!    `BeijingDateTime::from_duration(Duration::from_days(30).h(17).min(45).s(11).ms(200))`
//!
//! # 后缀 `1` 与基数约定
//!
//! 方法名末尾的 `1` **只用于消歧**：当同一 `sub*` 命名体系里同时存在 0-based 与 1-based
//! 两套口径时，1-based 一侧带后缀 `1`。本类型中仅 4 个方法带 `1`：
//!
//! - `subyear_month1()` / `with_subyear_month1()`：1..=12（对应 [`crate::Period`] 的
//!   `subyear_month()` / `with_subyear_month()` 为 0..=11）
//! - `submonth_day1()` / `with_submonth_day1()`：1..=31（对应 `Duration` / `Period`
//!   全部子单位的 0-based 体系）
//!
//! 其余方法不带 `1`，但按各自口径分为三类，勿以上述后缀反推基数：
//!
//! - **base0**：`subday_hour()`（0..=23）、`subhour_minute()`（0..=59）、
//!   `subminute_second()`（0..=59）、`subsecond_millis()`（0..=999）及对应 `with_*`，
//!   `weekday()`（0..=6，0 = 周一），以及 `Duration` / `Period` 的全部子单位；
//!   `year()` 采用虚拟 0 年，同样按 base0 处理
//! - **依公历 / ISO 标准 1-based、无 0-based 同名对手**：`from_ymd()`、`ymd()`、
//!   `ymd_hms()`（月、日为 1-based，时/分/秒/毫秒仍为 0-based），`iso_ywd()` /
//!   `from_iso_ywd()`（ISO 8601 `YYYY-Www-D`，`week` 1..=52/53、`iso_day` 1..=7），
//!   以及日期字符串格式化方法
//! - **偏移量 / 运算**：`y()` / `m()` / `d()` / `h()` 等链式增减，参数为有符号增量，无基数概念

//! # 公开 API 速查
//!
//! | 分类 | 方法 | 说明 |
//! |------|------|------|
//! | 构造 | `from_ymd(y,m,d)` | 从公历日期创建（指定时间） |
//! |      | `from_duration(d)` | 从基准点偏移量创建 |
//! |      | `from_period(p)` | 从月数创建（月初） |
//! |      | `now()` | 获取当前时间 |
//! | 读取 | `ymd()` | 一次性获取年、月、日 |
//! |      | `ymd_hms()` | 一次性获取年、月、日、时、分、秒、毫秒 |
//! |      | `year()`, `subyear_month1()`, `submonth_day1()` | 单独获取各字段 |
//! |      | `subday_hour()`, `subhour_minute()`, `subminute_second()`, `subsecond_millis()` | 获取时间字段 |
//! | 设置 | `with_year()`, `with_subyear_month1()`, … | 链式设置字段 |
//! | 偏移 | `y()`, `m()`, `d()`, `h()`, … | 链式增减 |
//! |      | `cross(period)` | 历法时段偏移（按日历精确计算，月长 28–31 天） |
//! |      | `add(duration)` | 精确时长偏移 |
//! | 时区 | `to_timezone<TZ>()` | 转换为指定时区时间 |
//! | 格式化 | `to_iso_string()` | ISO 8601 格式 |
//! |       | `to_date_string()` | 日期部分 |
//! |       | `to_time_string()` | 时间部分 |
//! | 视图 | `as_duration()` | 获取内部 Duration 值 |
//! | 星期 | `WEEK_ANCHOR`, `weekday()`, `iso_ywd()`, `from_iso_ywd()` | 星期几（0-6）与 ISO 周日期（`week`/`D` 均为 1 起步，见上文约定）互转 |
//! | 运算 | `diff(other)` | 返回 Duration |
//! |      | `sub(duration)` | 精确时长减 |
//! |      | `lt()`, `le()`, `eq()` | const 比较 |
//! |      | `+` / `-` | 运算符重载（Duration / Period） |

use core::ops::{Add, Sub};
use super::{Duration, Period, Timezone};

// ============================================================
// 常量
// ============================================================

/// 基准年（指定时间 2000 年）
const BASE_YEAR: i64 = 2000;

/// 基准月（1-based，传统历法）
const BASE_MONTH: i64 = 3;

/// 历法基准（1-based）
///
/// 用于将用户输入的绝对年月转换为内部相对月数。
/// 例如：`from_ymd(2026, 7, 11)` → `(2026年7月 - 2000年3月)` 得到相对月数。
const BASE_CALENDAR: Period = Period::from_years(BASE_YEAR).m(BASE_MONTH);
// = Period { months: 2000*12 + 3 } → 代表 2000 年 3 月（1-based）

/// 存储基准（0-based）
///
/// 用于将内部的 0-based 相对月数还原为绝对年月。
/// 与 `split()` 配合：`split()` 返回从该基准起算的月数。
/// 2000年3月 = 2000年第2个月（0-based: 0=1月, 1=2月, 2=3月）
const BASE_STORAGE: Period = Period::from_years(BASE_YEAR).m(BASE_MONTH - 1);
// = Period { months: 2000*12 + 2 } → 代表 2000 年第 2 个月（0-based）

/// 基准日补偿：1天
///
/// 基准点是 1 号，因此日历 1 号 = 内部偏移 0 天。
/// 即：day = 内部偏移 + BASE_IN_MONTH，使 0 → 1, 1 → 2, ...
const BASE_IN_MONTH: Duration = Duration::from_days(1);

/// 400 年的月数（用于 400 年周期计算）
const MONTHS_PER_400_YEARS: i64 = 4800;

/// 400 年的天数（公历 400 年周期 = 146,097 天）
const DAYS_PER_400_YEARS: i64 = 146097;

/// 平均每月毫秒数（146097 * 86_400_000 / 4800）
pub const AVG_MS_PER_MONTH: i64 = 2_629_746_000;

/// 公历月份累积天数（从 3 月 1 日开始）
/// 索引：0→3月, 1→4月, 2→5月, 3→6月, 4→7月, 5→8月,6→9月, 7→10月, 8→11月, 9→12月, 10→1月, 11→2月
const MONTH_DAYS: [i64; 12] = [0, 31, 61, 92, 122, 153, 184, 214, 245, 275, 306, 337];



// ============================================================
// 时间点结构体
// ============================================================

/// 时间点：以当前时区 2000-03-01 00:00:00.000 为零点的本地读数
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DateTime<const OFFSET_MS: i64> {
    pub(crate) timestamp: Duration,  // 当前时区的"本地读数"
}

#[allow(dead_code)]
pub type BeijingDateTime = DateTime<{ Timezone::BEIJING }>;
pub type UtcDateTime     = DateTime<{ Timezone::UTC }>;
/// 默认时区下的当地时间：默认取北京时间（UTC+8），开启 `tz-utc` 时取 UTC。
/// 时区仍由 const 泛型参数确定，本别名只是选中默认时区；任意时区用 `DateTime<{ Timezone::XXX }>` 表达。
pub type DefaultDateTime = DateTime<{ crate::DEFAULT_OFFSET_MS }>;

impl<const OFFSET_MS: i64> DateTime<OFFSET_MS> {

    /// Unix 纪元：UTC 1970-01-01 00:00:00
    /// 在 OFFSET_MS 时区下的本地读数为：
    ///   UtcDateTime::from_ymd(1970,1,1).to_timezone::<OFFSET_MS>()
    /// 北京视角 = 1970-01-01 08:00，UTC 视角 = 1970-01-01 00:00
    const UNIX_EPOCH: Self = UtcDateTime::from_ymd(1970, 1, 1).to_timezone::<OFFSET_MS>();

    /// FILETIME 纪元：UTC 1601-01-01 00:00:00，在 OFFSET_MS 时区下的本地读数。
    ///
    /// 由 `to_timezone::<OFFSET_MS>()` 在编译期换算到当前时区基准，完全不用 Unix 中转、
    /// 也没有硬编码偏移常量。Win32 时钟读到的是自 1601 起的 100ns ticks，
    /// `/10_000` 转成毫秒后直接加在本基准上即得当前时间。
    #[allow(dead_code)] // 仅 win32 + Windows 分支使用（std + win32 同开时亦走此分支）
    const FILETIME_EPOCH: Self = UtcDateTime::from_ymd(1601, 1, 1).to_timezone::<OFFSET_MS>();

    // ============================================================
    // 构造方法
    // ============================================================

    /// 从 Duration 构造：相对基准点 2000-03-01 00:00:00.000（指定时区）的精确毫秒偏移，这是最底层构建方法
    pub const fn from_duration(duration: Duration) -> Self {
        Self { timestamp: duration }
    }

    /// 从 Period 构造：返回相对基准点 2000-03 的第 N 月第一天 00:00:00.000（指定时区）
    /// 即 `Period::from_months(0)` = 2000-03-01；有更小单位可以使用链式方法调用
    ///
    /// # 算法说明
    /// 1. 将月数按 400 年周期（4800 个月）分段
    /// 2. 在周期内按年、月累加天数
    /// 3. 闰年规则：每 4 年一闰，每 100 年不闰，每 400 年又闰
    pub const fn from_period(period: Period) -> Self {
        let month_id = period.months;
        let cycles = month_id.div_euclid(MONTHS_PER_400_YEARS);
        let remain = month_id.rem_euclid(MONTHS_PER_400_YEARS);
        
        let mut days = cycles * DAYS_PER_400_YEARS;
        let years = remain / 12;
        let month = remain % 12;
        // 计算从 2000 年 3 月到目标年 3 月的总天数（包含闰年）
        let days_since_2000 = years * 365 + years / 4 - years / 100; // years ∈ [0, 399]，years/400 恒为 0，故省略
        days += days_since_2000 + MONTH_DAYS[month as usize];

        Self { timestamp: Duration::from_days(days), }
    }

    /// 从绝对日期构造
    ///
    /// # 算法说明
    /// 1. 将年月转换为从 BASE_CALENDAR 起算的月数（1-based → 相对月数）
    /// 2. 获取该月第一天的 DateTime
    /// 3. 加上日偏移（日 - 1）
    pub const fn from_ymd(year: i64,month: i64,day: i64) -> Self {
        let month = Period::from_years(year).m(month).sub(BASE_CALENDAR);
        Self::from_period(month).add(Duration::from_days(day).sub(BASE_IN_MONTH))
    }

    /// 获取当前时间（std 实现，与 1.0 完全一致）
    ///
    /// 需要 `std` feature（默认开启）。纯 `no_std` 下不提供此方法。
    /// Windows 目标上若同时开启 `win32`，本方法让位给 Win32 版 `now()`。
    #[cfg(all(feature = "std", not(all(feature = "win32", target_os = "windows"))))]
    pub fn now() -> DateTime<OFFSET_MS> {
        let now = std::time::SystemTime::now();
        let dur = now.duration_since(std::time::UNIX_EPOCH).unwrap();
        Self::UNIX_EPOCH + Duration::from_millis(dur.as_millis() as i64)
    }

    /// 获取当前时间（Win32 高精度时钟，Windows 专用）
    ///
    /// 开启 `win32` 且目标为 Windows 时提供；与 std 版互斥，同开时本实现优先
    /// （无论 `std` 是否开启），`now()` 走 `GetSystemTimePreciseAsFileTime`。
    /// FILETIME 从 1601 基准换算，时区偏移由关联常量 [`Self::FILETIME_EPOCH`] 在编译期叠加。
    #[cfg(all(feature = "win32", target_os = "windows"))]
    pub fn now() -> DateTime<OFFSET_MS> {
        // Win32 高精度时钟：零依赖、仅供此处使用。
        // FILETIME 是两个 DWORD（低 32 位在前、高 32 位在后），在小端
        // Windows 上其内存布局与单个 u64 完全相同，故直接以 *mut u64
        // 接收，省去 low/high 的手动拼接（端序由 lib.rs 的编译期校验保证）。
        #[allow(unsafe_code)]
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetSystemTimePreciseAsFileTime(lpSystemTimeAsFileTime: *mut u64);
        }

        // FILETIME 自 1601-01-01 起算（100ns 单位）。/10_000 得到自 FILETIME 纪元
        // 起的毫秒，直接叠加到编译期算好的 FILETIME_EPOCH（当前时区基准）。
        // 全程不经过 Unix 中转，时区偏移已在常量里编译期确定。
        #[allow(unsafe_code)]
        let filetime_ms: i64 = unsafe {
            let mut ticks: u64 = 0;
            GetSystemTimePreciseAsFileTime(&mut ticks);
            (ticks / 10_000) as i64
        };
        Self::FILETIME_EPOCH.add(Duration::from_millis(filetime_ms))
    }

    //从UNIX时间构建
    pub const fn from_unix_duration(d:Duration) -> DateTime<OFFSET_MS> {
        Self::UNIX_EPOCH.add(d)
    }

    //从UNIX时间换算
    pub const fn unix_duration_to_internal(d:Duration) -> Duration {
        d.add(Self::UNIX_EPOCH.as_duration())
    }

    // ============================================================
    // 分解方法（将时间点拆解为月索引部分和月内偏移）
    // ============================================================

    /// 获取月时段和月内偏移（内部方法）
    /// 
    /// 将时间点拆解为：
    ///  - `Period`：从 BASE_STORAGE（0-based）起算的月数
    /// - `Duration`：该月内的精确偏移（从该月1日0时起算）
    ///
    /// # 算法说明
    /// 1. 用平均月（30.436875天）估算当前月份
    /// 2. 计算时间点相对于该月第一天的偏移 `offset`
    /// 3. 根据 `offset` 判断实际月份：
    ///    - `offset < 0`：估算偏大，月份减1
    ///    - `offset >= 0`：检查是否超出该月
    ///      - 超出（`next_offset >= 0`）：估算偏小，月份加1
    ///      - 未超出：月份正确
    const fn split(self) -> (Period, Duration) {
        let ms = self.timestamp.as_millis();

        // 1. 用平均月估算月份
        let mut month_id = ms.div_euclid(AVG_MS_PER_MONTH);
        let mut month_start = Self::from_period(Period::from_months(month_id));
        let mut offset = self.diff(month_start);
        
        // 2. 修正月份估算误差（最多 ±1 个月）
        if offset.is_negative() {
            // 情况1：offset < 0 → 估算偏大，实际月份 = 估算 - 1
            month_id -= 1;
            month_start = Self::from_period(Period::from_months(month_id));
            offset = self.diff(month_start);
        } else {
            // 情况2：offset >= 0，检查是否超出该月
            let next_month_start = Self::from_period(Period::from_months(month_id + 1));
            let next_offset = self.diff(next_month_start);

            if next_offset.is_non_negative() {
                // 情况2a：next_offset >= 0 → 估算偏小，实际月份 = 估算 + 1
                month_id += 1;
                offset = next_offset;
            }
            // 情况2b：next_offset < 0 → 实际月份 = 估算，offset 正确
        }

        (Period::from_months(month_id), offset)
    }

    // ============================================================
    // 字段读取
    // ============================================================

    

    /// 获取年份
    pub const fn year(&self) -> i64 {
        let (period, _) = self.split();
        // 转换为绝对 Period（0-based）
        let abs = BASE_STORAGE.add(period);
        // 0-based 下 1 月（month=0）是当年第一个月，年份无需调整
        abs.as_years()
    }

    /// 获取月份（1-12；后缀 `1` 表示 1-based，与 [`Self::with_subyear_month1`] 对应）
    pub const fn subyear_month1(&self) -> i64 {
        let (period, _) = self.split();
        let abs = BASE_STORAGE.add(period);
        abs.subyear_month() + 1 // 0-based → 1-based: 0→1月, 11→12月
    }

    /// 获取日期（1-31；后缀 `1` 表示 1-based，与 [`Self::with_submonth_day1`] 对应）
    pub const fn submonth_day1(&self) -> i64 {
        let (_, offset) = self.split();
        BASE_IN_MONTH.add(offset).as_days()
    }

    /// 获取小时（0-23；与 [`Self::with_subday_hour`] 对应）
    pub const fn subday_hour(&self) -> i64 { self.timestamp.subday_hour() }
    /// 获取分钟（0-59；与 [`Self::with_subhour_minute`] 对应）
    pub const fn subhour_minute(&self) -> i64 { self.timestamp.subhour_minute() }
    /// 获取秒（0-59；与 [`Self::with_subminute_second`] 对应）
    pub const fn subminute_second(&self) -> i64 { self.timestamp.subminute_second() }
    /// 获取毫秒（0-999；与 [`Self::with_subsecond_millis`] 对应）
    pub const fn subsecond_millis(&self) -> i64 { self.timestamp.subsecond_millis() }

    /// 获取年、月、日三元组（一次性计算，避免重复 split）
    pub const fn ymd(&self) -> (i64, i64, i64) {
        let (period, offset) = self.split();
        let abs = BASE_STORAGE.add(period);
        let year = abs.as_years();
        let month = abs.subyear_month() + 1; // 0-based → 1-based
        let day = BASE_IN_MONTH.add(offset).as_days();
        (year, month, day)
    }

    /// 获取日期时间元组 (年,月,日,时,分,秒,毫秒)
    pub const fn ymd_hms(&self) -> (i64, i64, i64, i64, i64, i64, i64) {
        let (year, month, day) = self.ymd();
        (year, month, day, self.subday_hour(), self.subhour_minute(), self.subminute_second(), self.subsecond_millis())
    }

    // ============================================================
    // 字段设置（链式调用，返回新的 DateTime）
    // ============================================================

    /// 设置年份（保留月、日、时间）
    pub const fn with_year(self, v: i64) -> Self {
        let (period, offset) = self.split();
        let abs = BASE_STORAGE.add(period);
        let month_0based = abs.subyear_month(); // 0-based

        // from_years(v) 定位到 v 年 0 月，m() 增量到目标月
        let new_period = Period::from_years(v)
            .m(month_0based)  // 增量，0-based，无需修正
            .sub(BASE_STORAGE);  // 0-based → 相对月数

        Self::from_period(new_period).add(offset)
    }

    /// 设置一年中的月份（保留年、日、时间；与 [`Self::subyear_month1`] 对应）
    ///
    /// 后缀 `1` 表示 1-based 输入（1-12），以区别于 [`crate::Period::with_subyear_month`] 的 0-based（0-11）；
    /// 走输入路径用 BASE_CALENDAR 修正。
    pub const fn with_subyear_month1(self, subyear_month1: i64) -> Self {
        let (period, offset) = self.split();
        let abs = BASE_STORAGE.add(period);
        let year = abs.as_years();

        // from_years(year).m(subyear_month1)：构造 1-based 绝对年月
        // .sub(BASE_CALENDAR)：1-based → 相对月数
        let new_period = Period::from_years(year)
            .m(subyear_month1)    // 1-based，用户输入
            .sub(BASE_CALENDAR);  // 1-based 基准修正

        Self::from_period(new_period).add(offset)
    }

    /// 设置一月中的日期（保留年、月、时间；与 [`Self::submonth_day1`] 对应）
    ///
    /// 后缀 `1` 表示 1-based 输入（1-31），与 [`Self::with_subyear_month1`] 一致，
    /// 以区别于 0-based 的子单位设置方法。
    pub const fn with_submonth_day1(self, submonth_day1: i64) -> Self {
        self.d(submonth_day1 - self.submonth_day1())
    }

    /// 设置一天中的小时（与 [`Self::subday_hour`] 对应）
    pub const fn with_subday_hour(self, subday_hour: i64) -> Self {
        Self {
            timestamp: self.timestamp.with_subday_hour(subday_hour)
        }
    }

    /// 设置一小时中的分钟（与 [`Self::subhour_minute`] 对应）
    pub const fn with_subhour_minute(self, subhour_minute: i64) -> Self {
        Self {
            timestamp: self.timestamp.with_subhour_minute(subhour_minute)
        }
    }

    /// 设置一分钟中的秒（与 [`Self::subminute_second`] 对应）
    pub const fn with_subminute_second(self, subminute_second: i64) -> Self {
        Self {
            timestamp: self.timestamp.with_subminute_second(subminute_second)
        }
    }

    /// 设置一秒中的毫秒（与 [`Self::subsecond_millis`] 对应）
    pub const fn with_subsecond_millis(self, subsecond_millis: i64) -> Self {
        Self {
            timestamp: self.timestamp.with_subsecond_millis(subsecond_millis)
        }
    }
  
    // ============================================================
    // 偏移操作（链式调用，返回新的 DateTime）
    // ============================================================

    /// 穿越指定时段（const 版本的 `+ Period`）
    ///
    /// 按日历规则精确偏移年月，月份有 28-31 天，实际经过天数取决于目标月份长度。
    /// 该方法保留月内偏移：例如非闰年 1 月 31 日加 1 个月得到 3 月 3 日，不是误差。
    /// 月份穿越按 400 年周期计算，含闰年规则。
    pub const fn cross(self, period: Period) -> Self {
        let (period_part, offset) = self.split();
        let new_period = period_part.add(period);
        Self::from_period(new_period).add(offset)
    }

    /// 按日历精确添加年
    pub const fn y(self, years: i64) -> Self {
         self.cross(Period::from_years(years))
    }

    /// 按日历精确添加月
    pub const fn m(self, months: i64) -> Self {
        self.cross(Period::from_months(months))
    }

    /// 添加天
    pub const fn d(self, days: i64) -> Self {
        Self { timestamp: self.timestamp.d(days) }
    }

    /// 添加小时
    pub const fn h(self, hours: i64) -> Self {
        Self { timestamp: self.timestamp.h(hours) }
    }

    /// 添加分钟
    pub const fn min(self, mins: i64) -> Self {
        Self { timestamp: self.timestamp.min(mins) }
    }

    /// 添加秒
    pub const fn s(self, secs: i64) -> Self {
        Self { timestamp: self.timestamp.s(secs) }
    }

    /// 添加毫秒
    pub const fn ms(self, ms: i64) -> Self {
        Self { timestamp: self.timestamp.ms(ms) }
    }

    /// 添加精确时长
    pub const fn add(self, duration: Duration) -> Self {
        Self{ timestamp: self.timestamp.add(duration)}
    }

    /// 减少精确时长
    pub const fn sub(self, duration: Duration) -> Self {
        Self{ timestamp: self.timestamp.sub(duration)}
    }

    // ============================================================
    // 比较与计算
    // ============================================================

    /// 计算两个时间点的差值
    pub const fn diff(self, other: Self) -> Duration {
        self.timestamp.sub(other.timestamp)
    }

    // ============================================================
    // const 比较方法
    // ============================================================

    /// const 版本的小于比较
    pub const fn lt(self, other: Self) -> bool {
        self.timestamp.lt(other.timestamp)
    }

    /// const 版本的小于等于比较
    pub const fn le(self, other: Self) -> bool {
        self.timestamp.le(other.timestamp)
    }

    /// const 版本的等于比较
    pub const fn eq(self, other: Self) -> bool {
        self.timestamp.eq(other.timestamp)
    }

    // ============================================================
    // 时区转换
    // ============================================================

    /// 显示为目标时区（指定时间 → 目标时区）
    #[inline(always)]
    pub const fn to_timezone<const TARGET_MS: i64>(self) -> DateTime<TARGET_MS> {
        let offset: Duration = Duration::from_millis(TARGET_MS-OFFSET_MS);
        DateTime::<TARGET_MS> { timestamp: self.timestamp.add(offset) }
    }

    //显示为UNIX时间
    pub const fn to_unix_duration(self) -> Duration {
        self.timestamp.sub(Self::UNIX_EPOCH.as_duration())
    }

    // ============================================================
    // 视图方法
    // ============================================================

    /// 获取内部 Duration（指定时间）
    pub const fn as_duration(&self) -> Duration {
        self.timestamp
    }

    // ============================================================
    // 星期几与 ISO 8601 周
    // ============================================================

    /// 星期与 ISO 周的周一零点锚点：本时区本地 `2000-02-28 00:00:00.000`（周一）
    ///
    /// 本库基准点为 `2000-03-01 00:00:00.000`（周三），向前 2 天即为该周一零点。
    /// 对任意时间 `t`，`t.diff(Self::WEEK_ANCHOR).as_millis()` 就是「自周一 00:00 起经过的毫秒数」，
    /// 后续按 7 天取余得星期、整除得周一序号。
    pub const WEEK_ANCHOR: Self = Self::from_ymd(2000, 2, 28);

    /// 星期几：在 `i64` 毫秒域按 7 天循环直接推算，返回 `0..=6`（0 = 周一 … 6 = 周日）
    ///
    /// 基准点 `2000-03-01` 为周三，故返回 `2`。
    /// 对基准点之前的日期（含负毫秒偏移、公元前年份）同样有效：`rem_euclid` 保证结果落在 `0..=6`。
    /// 结果属于调用方 `DateTime<OFFSET_MS>` 的本地日期；换时区时先 `to_timezone::<TZ>()` 再取。
    ///
    /// ```rust
    /// use const_time::BeijingDateTime;
    ///
    /// const BASE: BeijingDateTime = BeijingDateTime::from_ymd(2000, 3, 1);
    /// assert_eq!(BASE.weekday(), 2); // 周三
    ///
    /// const DAY: BeijingDateTime = BeijingDateTime::from_ymd(2026, 7, 11).h(1);
    /// assert_eq!(DAY.weekday(), 5); // 周六
    /// // 同一时刻换到 UTC 后是前一天（周五，4）
    /// assert_eq!(DAY.to_timezone::<{ const_time::Timezone::UTC }>().weekday(), 4);
    /// ```
    pub const fn weekday(self) -> i64 {
        self.diff(Self::WEEK_ANCHOR).subweek_day()
    }

    /// ISO 8601 周日期：`(iso_year, week, iso_day)`
    ///
    /// `week` 与 `iso_day` 遵循 ISO 8601 标准的 1-based 定义（对应 `YYYY-Www-D`），
    /// 与 [`Self::weekday`] 的 0-based 星期索引相差 1；无 0-based 同名版本，故方法名不带后缀 `1`。
    ///
    /// - 周一为一周第一天，第 1 周是包含当年 1 月 4 日（等价于含当年第一个周四）的那一周；
    /// - `iso_year` 由**本周周四**的公历年决定，因此 1 月初可能归属上一 ISO 年、12 月末可能归属下一 ISO 年；
    /// - `week` 范围 `1..=52/53`，由周一序号之差求得（整除）；
    /// - 第三个分量 `iso_day` 为 ISO 标准 `1..=7`（周一 = 1 … 周日 = 7），
    ///   直接对应 ISO 字符串 `YYYY-Www-D` 的 `D`，即 `weekday() + 1`。
    ///
    /// 与 [`Self::from_iso_ywd`] 严格互逆：`from_iso_ywd(dt.iso_ywd()) == dt`。
    /// 全程 `O(1)`、`const fn`、无循环、无查表、零分配。
    ///
    /// ```rust
    /// use const_time::BeijingDateTime;
    ///
    /// const CROSS: BeijingDateTime = BeijingDateTime::from_ymd(2027, 1, 1);
    /// // 2027-01-01 属于 2026 年第 53 周周五（周五 = 5）
    /// assert_eq!(CROSS.iso_ywd(), (2026, 53, 5));
    ///
    /// const NEXT: BeijingDateTime = BeijingDateTime::from_ymd(2027, 1, 4);
    /// assert_eq!(NEXT.iso_ywd(), (2027, 1, 1));
    ///
    /// const BASE: BeijingDateTime = BeijingDateTime::from_ymd(2000, 3, 1);
    /// assert_eq!(BASE.iso_ywd(), (2000, 9, 3));
    /// ```
    pub const fn iso_ywd(self) -> (i64, i64, i64) {
        let delta = self.diff(Self::WEEK_ANCHOR); // 起点对齐周一
        let dow = delta.subweek_day(); // 0 = 周一 … 6 = 周日
        let q = delta.as_weeks();      // 自周一锚点起的周序号（整除）

        // ISO 周年 = 本周周四的公历年；dow 为 0..=6，故 3 - dow ∈ -3..=3
        let iso_year = self.d(3 - dow).year();

        // 第 1 周为包含 iso_year-01-04 的那一周
        let q1 = Self::from_ymd(iso_year, 1, 4)
            .diff(Self::WEEK_ANCHOR)
            .as_weeks();
        let week = q - q1 + 1;

        (iso_year, week, dow + 1)
    }

    /// 由 ISO 8601 周日期构造本时区的本地零点：`(iso_year, week, iso_day)`
    ///
    /// `week` 与 `iso_day` 遵循 ISO 8601 标准的 1-based 输入（与 [`Self::iso_ywd`] 同口径）。
    /// 严格互逆：`from_iso_ywd(dt.iso_ywd()) == dt`。
    /// 星期参数采用 ISO 标准 `1..=7`（周一 = 1 … 周日 = 7），直接对应 ISO 字符串
    /// `YYYY-Www-D` 的第三段；`week` 为 `1..=52/53`，第 1 周即包含当年 1 月 4 日的那一周。
    ///
    /// 全程 `O(1)`、`const fn`、无循环、无查表、零分配。
    ///
    /// ```rust
    /// use const_time::BeijingDateTime;
    ///
    /// const CROSS: BeijingDateTime = BeijingDateTime::from_iso_ywd(2026, 53, 5);
    /// assert_eq!(CROSS.ymd(), (2027, 1, 1)); // 2026-W53-5
    /// assert_eq!(CROSS.iso_ywd(), (2026, 53, 5));
    ///
    /// const NEXT: BeijingDateTime = BeijingDateTime::from_iso_ywd(2027, 1, 1);
    /// assert_eq!(NEXT.ymd(), (2027, 1, 4)); // 2027-W01-1
    ///
    /// const BASE: BeijingDateTime = BeijingDateTime::from_iso_ywd(2000, 9, 3);
    /// assert_eq!(BASE.ymd(), (2000, 3, 1)); // 2000-W09-3
    /// ```
    pub const fn from_iso_ywd(iso_year: i64, week: i64, iso_day: i64) -> Self {
        debug_assert!(week >= 1 && week <= 53, "ISO week must be between 1 and 53");
        debug_assert!(iso_day >= 1 && iso_day <= 7, "ISO day must be between 1 and 7");
        // 第 1 周为包含 iso_year-01-04 的那一周，其周一 = 1 月 4 日 - 当日 dow(0..=6)
        let jan4 = Self::from_ymd(iso_year, 1, 4);
        let week1_monday = jan4.d(-jan4.weekday());
        week1_monday.d((week - 1) * 7 + (iso_day - 1))
    }

    // ============================================================
    // 字符串格式化（仅 std feature；no_std 下完全不实现，请用
    // datetime_string.rs 中的 to_iso_date() 等字节数组 API）
    // ============================================================

    /// 格式化为 ISO 8601 字符串（带时区偏移后缀）
    ///
    /// - `Timezone::BEIJING` → `+08:00`
    /// - `Timezone::UTC`     → `+00:00`
    /// - `Timezone::NEWYORK` → `-05:00`
    /// - `Timezone::INDIA`   → `+05:30`
    #[cfg(feature = "std")]
    pub fn to_iso_string(&self) -> String {
        let (y, m, d, h, min, s, ms) = self.ymd_hms();

        // 用 Duration 分解偏移：符号 + 绝对值
        let (sign, oh, om, _) = Duration::from_millis(OFFSET_MS).as_hms_signed();
        let sign_char = if sign < 0 { '-' } else { '+' };

        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}{}{:02}:{:02}",
            y, m, d, h, min, s, ms, sign_char, oh, om
        )
    }

    /// 格式化为日期字符串
    ///
    /// 格式：`YYYY-MM-DD`
    #[cfg(feature = "std")]
    pub fn to_date_string(&self) -> String {
        let (y, m, d) = self.ymd();
        format!("{:04}-{:02}-{:02}", y, m, d)
    }

    /// 格式化为时间字符串
    ///
    /// 格式：`hh:mm:ss.sss`
    #[cfg(feature = "std")]
    pub fn to_time_string(&self) -> String {
        format!("{:02}:{:02}:{:02}.{:03}", self.subday_hour(), self.subhour_minute(), self.subminute_second(), self.subsecond_millis())
    }
}

// ============================================================
// 运算符重载
// ============================================================

impl<const OFFSET_MS: i64> Add<Duration> for DateTime<OFFSET_MS> {
    type Output = Self;
    fn add(self, rhs: Duration) -> Self {
        Self {
            timestamp: self.timestamp + rhs,
        }
    }
}

impl<const OFFSET_MS: i64> Sub<Duration> for DateTime<OFFSET_MS> {
    type Output = Self;
    fn sub(self, rhs: Duration) -> Self {
        self.sub(rhs)
    }
}

impl<const OFFSET_MS: i64> Sub<DateTime<OFFSET_MS>> for DateTime<OFFSET_MS> {
    type Output = Duration;
    fn sub(self, rhs: DateTime<OFFSET_MS>) -> Duration {
        self.timestamp - rhs.timestamp
    }
}

impl<const OFFSET_MS: i64> Add<Period> for DateTime<OFFSET_MS> {
    type Output = Self;
    fn add(self, rhs: Period) -> Self {
        self.cross(rhs)  // 委托给 const 方法
    }
}


// ============================================================
// 工具方法（验证 split 中平均月估算的修正范围）
// ============================================================
#[cfg(test)]
mod stats {
    use super::*;
    /// 统计 4800个月（400年）中每个月的偏差
    /// 返回：(总月数, 偏小月数, 刚好月数, 偏大月数, 最大正偏差ms, 最大负偏差ms, 刚好月份列表)
    #[test]
    fn analyze_4800_months(){
        let mut less = 0;     // diff < 0
        let mut exact = 0;    // diff = 0
        let mut greater = 0;  // diff > 0
        let mut max_positive = 0;
        let mut max_negative = 0;
        
        for month_id in 0..MONTHS_PER_400_YEARS {
            let theory = month_id * AVG_MS_PER_MONTH;
            let start = BeijingDateTime::from_period(Period::from_months(month_id)).timestamp.as_millis();
            let diff = start - theory;
            
            if diff < 0 {
                less += 1;
                if diff < max_negative { max_negative = diff; }
            } else if diff > 0 {
                greater += 1;
                if diff > max_positive { max_positive = diff; }
            } else {
                exact += 1;
            }
        }
        assert_eq!((less, exact, greater, max_positive, max_negative), (1227, 2, 3571, 251802000, -127656000)); // 确认平均月法，正偏差小于3天，负偏差小于1.5天 
    }
}

// ============================================================
// 测试
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    // ============================================================
    // 构造方法测试
    // ============================================================

    #[test]
    fn test_from_duration() {
        let dt = BeijingDateTime::from_duration(Duration::from_days(0));
        assert_eq!(dt.as_duration().as_millis(), 0);
        assert_eq!(dt.ymd_hms(), (2000, 3, 1, 0, 0, 0, 0));
    }

    #[test]
    fn test_from_period() {
        // 2000年3月
        let dt = BeijingDateTime::from_period(Period::from_months(0));
        assert_eq!(dt.ymd_hms(), (2000, 3, 1, 0, 0, 0, 0));

        // 2000年4月
        let dt = BeijingDateTime::from_period(Period::from_months(1));
        assert_eq!(dt.ymd_hms(), (2000, 4, 1, 0, 0, 0, 0));

        // 2001年1月
        let dt = BeijingDateTime::from_period(Period::from_months(10));
        assert_eq!(dt.ymd_hms(), (2001, 1, 1, 0, 0, 0, 0));

        // 2001年2月
        let dt = BeijingDateTime::from_period(Period::from_months(11));
        assert_eq!(dt.ymd_hms(), (2001, 2, 1, 0, 0, 0, 0));

        // 2001年3月
        let dt = BeijingDateTime::from_period(Period::from_months(12));
        assert_eq!(dt.ymd_hms(), (2001, 3, 1, 0, 0, 0, 0));
    }

    #[test]
    fn test_from_ymd() {
        // 基准点
        let dt = BeijingDateTime::from_ymd(2000, 3, 1);
        assert_eq!(dt.as_duration().as_millis(), 0);
        assert_eq!(dt.ymd_hms(), (2000, 3, 1, 0, 0, 0, 0));

        // 普通日期
        let dt = BeijingDateTime::from_ymd(2026, 7, 11);
        assert_eq!(dt.ymd_hms(), (2026, 7, 11, 0, 0, 0, 0));

        // 年末
        let dt = BeijingDateTime::from_ymd(2026, 12, 31);
        assert_eq!(dt.ymd_hms(), (2026, 12, 31, 0, 0, 0, 0));

        // 年初
        let dt = BeijingDateTime::from_ymd(2026, 1, 1);
        assert_eq!(dt.ymd_hms(), (2026, 1, 1, 0, 0, 0, 0));

        // 闰年2月29日
        let dt = BeijingDateTime::from_ymd(2024, 2, 29);
        assert_eq!(dt.ymd_hms(), (2024, 2, 29, 0, 0, 0, 0));
    }

    // ============================================================
    // 字段读取测试
    // ============================================================

    #[test]
    fn test_fields() {
        let dt = BeijingDateTime::from_ymd(2026, 7, 11)
            .h(14)
            .min(30)
            .s(15)
            .ms(500);

        assert_eq!(dt.year(), 2026);
        assert_eq!(dt.subyear_month1(), 7);
        assert_eq!(dt.submonth_day1(), 11);
        assert_eq!(dt.subday_hour(), 14);
        assert_eq!(dt.subhour_minute(), 30);
        assert_eq!(dt.subminute_second(), 15);
        assert_eq!(dt.subsecond_millis(), 500);
    }

    #[test]
    fn test_ymd() {
        let dt = BeijingDateTime::from_ymd(2026, 7, 11);
        assert_eq!(dt.ymd(), (2026, 7, 11));

        let dt = BeijingDateTime::from_ymd(2026, 1, 1);
        assert_eq!(dt.ymd(), (2026, 1, 1));
    }

    #[test]
    fn test_field_read_performance() {
        // 验证单字段读取的正确性
        let dt = BeijingDateTime::from_ymd(2024, 1, 1);
        assert_eq!(dt.year(), 2024);
        assert_eq!(dt.subyear_month1(), 1);
        assert_eq!(dt.submonth_day1(), 1);

        let dt = BeijingDateTime::from_ymd(2024, 12, 31);
        assert_eq!(dt.year(), 2024);
        assert_eq!(dt.subyear_month1(), 12);
        assert_eq!(dt.submonth_day1(), 31);
    }

    // ============================================================
    // 字段设置测试
    // ============================================================

    #[test]
    fn test_with_year() {
        let dt = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30);
        let dt2 = dt.with_year(2027);
        assert_eq!(dt2.ymd_hms(), (2027, 7, 11, 14, 30, 0, 0));
    }

    #[test]
    fn test_with_subyear_month1() {
        let dt = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30);
        let dt2 = dt.with_subyear_month1(12);
        assert_eq!(dt2.ymd_hms(), (2026, 12, 11, 14, 30, 0, 0));
    }

    #[test]
    fn test_with_submonth_day1() {
        let dt = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30);
        let dt2 = dt.with_submonth_day1(20);
        assert_eq!(dt2.ymd_hms(), (2026, 7, 20, 14, 30, 0, 0));
    }

    #[test]
    fn test_with_subday_hour() {
        let dt = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30);
        let dt2 = dt.with_subday_hour(8);
        assert_eq!(dt2.ymd_hms(), (2026, 7, 11, 8, 30, 0, 0));
    }

    #[test]
    fn test_with_subhour_minute() {
        let dt = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30);
        let dt2 = dt.with_subhour_minute(45);
        assert_eq!(dt2.ymd_hms(), (2026, 7, 11, 14, 45, 0, 0));
    }

    #[test]
    fn test_with_subminute_second() {
        let dt = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30).s(15);
        let dt2 = dt.with_subminute_second(0);
        assert_eq!(dt2.ymd_hms(), (2026, 7, 11, 14, 30, 0, 0));
    }

    #[test]
    fn test_with_subsecond_millis() {
        let dt = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30).s(15).ms(500);
        let dt2 = dt.with_subsecond_millis(0);
        assert_eq!(dt2.ymd_hms(), (2026, 7, 11, 14, 30, 15, 0));
    }

    // ============================================================
    // 链式偏移测试
    // ============================================================

    #[test]
    fn test_chain_physical() {
        let dt = BeijingDateTime::from_ymd(2026, 7, 11)
            .h(5)
            .min(30)
            .s(15)
            .ms(500);

        assert_eq!(dt.ymd_hms(), (2026, 7, 11, 5, 30, 15, 500));
    }

    #[test]
    fn test_chain_calendar() {
        // 月份穿越（1月31日 + 1月 → 3月3日，因为2月只有28天）
        let dt = BeijingDateTime::from_ymd(2026, 1, 31)
            .m(1);
        assert_eq!(dt.ymd_hms(), (2026, 3, 3, 0, 0, 0, 0));

        // 年份穿越（闰年2月29日 + 1年 → 下一年3月1日）
        let dt = BeijingDateTime::from_ymd(2024, 2, 29)
            .y(1);
        assert_eq!(dt.ymd_hms(), (2025, 3, 1, 0, 0, 0, 0));

        // 混合穿越
        let dt = BeijingDateTime::from_ymd(2026, 7, 11)
            .m(3)
            .y(1)
            .h(5)
            .min(30);
        assert_eq!(dt.ymd_hms(), (2027, 10, 11, 5, 30, 0, 0));
    }

    #[test]
    fn test_cross() {
        let dt = BeijingDateTime::from_ymd(2026, 7, 11);
        let dt2 = dt.cross(Period::from_months(3));
        assert_eq!(dt2.ymd_hms(), (2026, 10, 11, 0, 0, 0, 0));

        let dt3 = dt.cross(Period::from_years(1));
        assert_eq!(dt3.ymd_hms(), (2027, 7, 11, 0, 0, 0, 0));
    }

    #[test]
    fn test_cross_preserves_intra_month_offset() {
        let jan31 = BeijingDateTime::from_ymd(2026, 1, 31);
        assert_eq!(jan31.cross(Period::from_months(1)).ymd(), (2026, 3, 3));

        let leap_jan31 = BeijingDateTime::from_ymd(2028, 1, 31);
        assert_eq!(leap_jan31.cross(Period::from_months(1)).ymd(), (2028, 3, 2));
    }

    #[test]
    fn test_add() {
        let dt = BeijingDateTime::from_ymd(2026, 7, 11);
        let dt2 = dt.add(Duration::from_days(5).h(3).min(30));
        assert_eq!(dt2.ymd_hms(), (2026, 7, 16, 3, 30, 0, 0));
    }

    // ============================================================
    // 运算测试
    // ============================================================

    #[test]
    fn test_diff() {
        let dt1 = BeijingDateTime::from_ymd(2026, 7, 11);
        let dt2 = dt1.add(Duration::from_days(5).h(3));
        let diff = dt2.diff(dt1);
        assert_eq!(diff.as_days(), 5);
        assert_eq!(diff.as_hours(), 5 * 24 + 3);
    }

    #[test]
    fn test_operator_add() {
        let dt = BeijingDateTime::from_ymd(2026, 7, 11);
        let dt2 = dt + Duration::from_days(5).h(3).min(30);
        assert_eq!(dt2.ymd_hms(), (2026, 7, 16, 3, 30, 0, 0));
    }

    #[test]
    fn test_operator_sub_duration() {
        let dt = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30);
        let dt2 = dt - Duration::from_hours(5).min(30);
        assert_eq!(dt2.ymd_hms(), (2026, 7, 11, 9, 0, 0, 0));
    }

    #[test]
    fn test_operator_sub_datetime() {
        let dt1 = BeijingDateTime::from_ymd(2026, 7, 11);
        let dt2 = dt1.add(Duration::from_days(5).h(3));
        let diff = dt2 - dt1;
        assert_eq!(diff.as_days(), 5);
        assert_eq!(diff.as_hours(), 5 * 24 + 3);
    }

    #[test]
    fn test_operator_add_period() {
        let dt = BeijingDateTime::from_ymd(2026, 7, 11);
        let dt2 = dt + Period::from_months(3);
        assert_eq!(dt2.ymd_hms(), (2026, 10, 11, 0, 0, 0, 0));

        // 月末边界：1月31日 + 1月 = 3月3日（2月只有28天，溢出3天）
        let dt = BeijingDateTime::from_ymd(2026, 1, 31);
        let dt2 = dt + Period::from_months(1);
        assert_eq!(dt2.ymd_hms(), (2026, 3, 3, 0, 0, 0, 0));
    }

    // ============================================================
    // 时区转换测试
    // ============================================================

    #[test]
    fn test_to_timezone() {
        // 指定时间 → UTC（UTC+8 减去 8 小时）
        let dt = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30);
        let dt_utc: UtcDateTime = dt.to_timezone();
        assert_eq!(dt_utc.ymd_hms(), (2026, 7, 11, 6, 30, 0, 0));
    }

    // ============================================================
    // 字符串格式化测试
    // ============================================================

    #[cfg(feature = "std")]
    #[test]
    fn test_to_iso_string() {
        let dt = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30).s(15).ms(500);
        assert_eq!(dt.to_iso_string(), "2026-07-11T14:30:15.500+08:00");
    }

    #[cfg(feature = "std")]
    #[test]
    fn test_to_iso_string_utc() {
        let dt = UtcDateTime::from_ymd(2026, 7, 11).h(6).min(30).s(15).ms(500);
        assert_eq!(dt.to_iso_string(), "2026-07-11T06:30:15.500+00:00");
    }

    #[cfg(feature = "std")]
    #[test]
    fn test_to_iso_string_india() {
        let dt = DateTime::<{ Timezone::INDIA }>::from_ymd(2026, 7, 11).h(12);
        assert_eq!(dt.to_iso_string(), "2026-07-11T12:00:00.000+05:30");
    }

    #[cfg(feature = "std")]
    #[test]
    fn test_to_iso_string_newyork() {
        let dt = DateTime::<{ Timezone::NEWYORK }>::from_ymd(2026, 7, 11).h(1).min(30);
        assert_eq!(dt.to_iso_string(), "2026-07-11T01:30:00.000-05:00");
    }

    #[cfg(feature = "std")]
    #[test]
    fn test_to_date_string() {
        let dt = BeijingDateTime::from_ymd(2026, 7, 11);
        assert_eq!(dt.to_date_string(), "2026-07-11");
    }

    #[cfg(feature = "std")]
    #[test]
    fn test_to_time_string() {
        let dt = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30).s(15).ms(500);
        assert_eq!(dt.to_time_string(), "14:30:15.500");
    }

    // ============================================================
    // Const 上下文测试
    // ============================================================

    #[test]
    fn test_const_context() {
        const DT: BeijingDateTime = BeijingDateTime::from_ymd(2026, 7, 11);
        const DT2: BeijingDateTime = DT.add(Duration::from_hours(5));
        const DT3: BeijingDateTime = DT.cross(Period::from_months(3));
        const DIFF: Duration = DT2.diff(DT);

        assert_eq!(DT.ymd_hms(), (2026, 7, 11, 0, 0, 0, 0));
        assert_eq!(DT2.ymd_hms(), (2026, 7, 11, 5, 0, 0, 0));
        assert_eq!(DT3.ymd_hms(), (2026, 10, 11, 0, 0, 0, 0));
        assert_eq!(DIFF.as_hours(), 5);
    }

    // ============================================================
    // 边界情况测试
    // ============================================================

    #[test]
    fn test_boundary_dates() {
        // 闰年2月29日
        let dt = BeijingDateTime::from_ymd(2024, 2, 29);
        assert_eq!(dt.ymd_hms(), (2024, 2, 29, 0, 0, 0, 0));

        // 跨年
        let dt = BeijingDateTime::from_ymd(2026, 12, 31);
        assert_eq!(dt.ymd_hms(), (2026, 12, 31, 0, 0, 0, 0));

        // 跨月边界：1月31日 + 1月（2月只有28天，溢出到3月3日）
        let dt = BeijingDateTime::from_ymd(2026, 1, 31)
            .m(1);
        assert_eq!(dt.ymd_hms(), (2026, 3, 3, 0, 0, 0, 0));

        // 大月 → 小月：1月31日 + 2月 = 3月31日（正常）
        let dt = BeijingDateTime::from_ymd(2026, 1, 31)
            .m(2);
        assert_eq!(dt.ymd_hms(), (2026, 3, 31, 0, 0, 0, 0));
    }

    // ============================================================
    // 一致性测试
    // ============================================================

    #[test]
    fn test_roundtrip() {
        // BeijingDateTime → ymd → BeijingDateTime 往返转换应保持一致
        let original = BeijingDateTime::from_ymd(2026, 7, 11)
            .h(14)
            .min(30)
            .s(15)
            .ms(500);

        let (y, m, d, h, min, s, ms) = original.ymd_hms();
        let reconstructed = BeijingDateTime::from_ymd(y, m, d)
            .h(h)
            .min(min)
            .s(s)
            .ms(ms);

        assert_eq!(original.timestamp.as_millis(), reconstructed.timestamp.as_millis());
    }

    #[test]
    fn test_ymd_consistency() {
        // 验证 ymd() 和 ymd_hms() 的前三个字段一致
        let dt = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30);
        let (y1, m1, d1) = dt.ymd();
        let (y2, m2, d2, _, _, _, _) = dt.ymd_hms();
        assert_eq!((y1, m1, d1), (y2, m2, d2));
    }

    #[test]
    fn test_to_timezone_chain() {
        let bj = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30);
        let utc: UtcDateTime = bj.to_timezone();
        let ny: DateTime<{ Timezone::NEWYORK }> = utc.to_timezone();
        assert_eq!(ny.ymd_hms(), (2026, 7, 11, 1, 30, 0, 0));

        // 同类型调用恒等
        let utc2: UtcDateTime = utc.to_timezone();
        assert_eq!(utc2.ymd_hms(), utc.ymd_hms());
    }

    // ============================================================
    // UNIX 时间测试
    // ============================================================

    #[test]
    fn test_unix_epoch() {
        // UNIX 纪元在北京时区 = 1970-01-01 08:00
        let epoch_bj = BeijingDateTime::from_ymd(1970, 1, 1).h(8);
        assert_eq!(epoch_bj.ymd_hms(), (1970, 1, 1, 8, 0, 0, 0));
        // UNIX 纪元在 UTC = 1970-01-01 00:00
        let epoch_utc = UtcDateTime::from_ymd(1970, 1, 1);
        assert_eq!(epoch_utc.ymd_hms(), (1970, 1, 1, 0, 0, 0, 0));
    }

    #[test]
    fn test_from_unix_duration() {
        // UNIX +0 → 北京 1970-01-01 08:00
        let dt = BeijingDateTime::from_unix_duration(Duration::zero());
        assert_eq!(dt.ymd_hms(), (1970, 1, 1, 8, 0, 0, 0));
        // UNIX +1 天 → 北京 1970-01-02 08:00
        let dt = BeijingDateTime::from_unix_duration(Duration::from_days(1));
        assert_eq!(dt.ymd_hms(), (1970, 1, 2, 8, 0, 0, 0));
        // UTC +0 → 1970-01-01 00:00
        let dt = UtcDateTime::from_unix_duration(Duration::zero());
        assert_eq!(dt.ymd_hms(), (1970, 1, 1, 0, 0, 0, 0));
    }

    #[test]
    fn test_to_unix_duration() {
        let epoch_bj = BeijingDateTime::from_ymd(1970, 1, 1).h(8);
        assert_eq!(epoch_bj.to_unix_duration(), Duration::zero());

        let one_day_later = epoch_bj.add(Duration::from_days(1));
        assert_eq!(one_day_later.to_unix_duration(), Duration::from_days(1));
    }

    #[test]
    fn test_unix_roundtrip() {
        let dt = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30).s(15).ms(500);
        let unix = dt.to_unix_duration();
        let back = BeijingDateTime::from_unix_duration(unix);
        assert_eq!(back.ymd_hms(), dt.ymd_hms());
    }

    #[test]
    fn test_unix_duration_to_internal() {
        // 内部 Duration = UNIX 时长 + 纪元内部偏移
        let one_day = Duration::from_days(1);
        let internal = BeijingDateTime::unix_duration_to_internal(one_day);
        let epoch_internal = BeijingDateTime::from_ymd(1970, 1, 1).h(8).as_duration();
        assert_eq!(internal, epoch_internal.add(one_day));
    }

    #[test]
    fn test_unix_const() {
        const DT: BeijingDateTime = BeijingDateTime::from_unix_duration(Duration::from_days(1));
        const UNIX: Duration = DT.to_unix_duration();
        assert_eq!(DT.ymd_hms(), (1970, 1, 2, 8, 0, 0, 0));
        assert_eq!(UNIX, Duration::from_days(1));
    }

    // ============================================================
    // const 比较方法测试
    // ============================================================

    #[test]
    fn test_const_compare() {
        let d1 = BeijingDateTime::from_ymd(2026, 7, 11);
        let d2 = BeijingDateTime::from_ymd(2026, 7, 12);
        let d1_copy = BeijingDateTime::from_ymd(2026, 7, 11);

        assert!(d1.lt(d2));
        assert!(d1.le(d2));
        assert!(d1.le(d1_copy));
        assert!(d1.eq(d1_copy));
        assert!(!d1.eq(d2));
        assert!(!d2.lt(d1));
        assert!(!d2.le(d1));
    }

    #[test]
    fn test_const_compare_in_const() {
        const A: BeijingDateTime = BeijingDateTime::from_ymd(2026, 7, 11);
        const B: BeijingDateTime = BeijingDateTime::from_ymd(2026, 7, 12);
        const LT: bool = A.lt(B);
        const EQ: bool = A.eq(A);
        const LE: bool = A.le(A);
        const _: () = {
            assert!(LT);
            assert!(EQ);
            assert!(LE);
        };
    }

    // ============================================================
    // now() 测试
    // ============================================================

    // 两个编译期时区基准的关系：FILETIME 纪元(1601) + 1601→1970 毫秒 == Unix 纪元(1970)。
    // 锁定 Win32 now() 走 FILETIME_EPOCH 基准与走 Unix 中转完全等价。
    #[test]
    fn test_filetime_epoch_matches_unix_epoch() {
        const UNIX_EPOCH_TICKS: u64 = 116_444_736_000_000_000;
        let shifted = UtcDateTime::FILETIME_EPOCH
            .add(Duration::from_millis((UNIX_EPOCH_TICKS / 10_000) as i64));
        assert_eq!(shifted.as_duration(), UtcDateTime::UNIX_EPOCH.as_duration());
        // 再做一次跨时区抽查（北京），确保 to_timezone 基准在所有时区下一致
        let bj_shifted = BeijingDateTime::FILETIME_EPOCH
            .add(Duration::from_millis((UNIX_EPOCH_TICKS / 10_000) as i64));
        assert_eq!(bj_shifted.as_duration(), BeijingDateTime::UNIX_EPOCH.as_duration());
    }

    #[cfg(any(feature = "std", all(feature = "win32", target_os = "windows")))]
    #[test]
    fn test_now() {
        let now = BeijingDateTime::now();
        let (y, m, d) = now.ymd();
        //  sanity check：年份落在合理区间、月日在合法范围
        assert!((2020..=2100).contains(&y), "unexpected year {y}");
        assert!((1..=12).contains(&m), "unexpected month {m}");
        assert!((1..=31).contains(&d), "unexpected day {d}");

        // now() 与 UNIX 换算自洽
        let unix = now.to_unix_duration();
        let back = BeijingDateTime::from_unix_duration(unix);
        assert_eq!(back.as_duration(), now.as_duration());
    }

    // ============================================================
    // 星期几与 ISO 周测试
    // ============================================================

    #[test]
    fn weekday_around_epoch() {
        // 2000-02-28 周一(0)，02-29 周二(1)，03-01 周三(2)，03-05 周日(6)，03-06 周一(0)
        assert_eq!(BeijingDateTime::from_ymd(2000, 2, 28).weekday(), 0);
        assert_eq!(BeijingDateTime::from_ymd(2000, 2, 29).weekday(), 1);
        assert_eq!(BeijingDateTime::from_ymd(2000, 3, 1).weekday(), 2);
        assert_eq!(BeijingDateTime::from_ymd(2000, 3, 5).weekday(), 6);
        assert_eq!(BeijingDateTime::from_ymd(2000, 3, 6).weekday(), 0);
    }

    #[test]
    fn weekday_recent_and_const() {
        const D: BeijingDateTime = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30);
        const W: i64 = D.weekday();
        assert_eq!(W, 5); // 周六
        assert_eq!(BeijingDateTime::from_ymd(2026, 12, 30).weekday(), 2); // 周三
    }

    #[test]
    fn weekday_follows_timezone() {
        // 同一时刻：北京 2026-07-11 01:00 是周六(5)，UTC 2026-07-10 17:00 是周五(4)
        let bj = BeijingDateTime::from_ymd(2026, 7, 11).h(1);
        let utc = bj.to_timezone::<{ Timezone::UTC }>();
        assert_eq!(bj.weekday(), 5);
        assert_eq!(utc.weekday(), 4);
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
        assert_eq!(UtcDateTime::from_ymd(1600, 3, 1).weekday(), 2);
        assert_eq!(UtcDateTime::from_ymd(2000, 3, 1).weekday(), 2);
        assert_eq!(UtcDateTime::from_ymd(2400, 3, 1).weekday(), 2);
        // 公元前年份同样按 7 天循环外推，结果始终落在 0..=6
        let early = UtcDateTime::from_ymd(-1, 1, 1).weekday();
        assert!((0..=6).contains(&early));
    }

    #[test]
    fn weekday_within_day_is_constant() {
        // 同一天的任意毫秒都得到相同星期（毫秒域推算不跨日）
        let d = BeijingDateTime::from_ymd(2026, 12, 30);
        assert_eq!(d.weekday(), d.h(23).min(59).s(59).ms(999).weekday());
    }

    #[test]
    fn iso_ywd_boundaries() {
        // 跨年边界：ISO 周年≠公历年，D 为 ISO 标准 1..=7
        assert_eq!(UtcDateTime::from_ymd(2027, 1, 1).iso_ywd(), (2026, 53, 5));
        assert_eq!(UtcDateTime::from_ymd(2027, 1, 4).iso_ywd(), (2027, 1, 1));
        assert_eq!(UtcDateTime::from_ymd(2019, 12, 30).iso_ywd(), (2020, 1, 1));
        assert_eq!(UtcDateTime::from_ymd(2020, 12, 31).iso_ywd(), (2020, 53, 4));
        assert_eq!(UtcDateTime::from_ymd(2021, 1, 1).iso_ywd(), (2020, 53, 5));
        assert_eq!(UtcDateTime::from_ymd(2026, 12, 31).iso_ywd(), (2026, 53, 4));
        assert_eq!(UtcDateTime::from_ymd(2026, 1, 1).iso_ywd(), (2026, 1, 4));
        // 锚点与基准点
        assert_eq!(UtcDateTime::from_ymd(2000, 2, 28).iso_ywd(), (2000, 9, 1));
        assert_eq!(UtcDateTime::from_ymd(2000, 3, 1).iso_ywd(), (2000, 9, 3));
    }

    #[test]
    fn iso_ywd_const_and_within_day_and_timezone() {
        const D: BeijingDateTime = BeijingDateTime::from_ymd(2026, 7, 11).h(1);
        const YWD: (i64, i64, i64) = D.iso_ywd();
        assert_eq!(YWD, (2026, 28, 6));
        assert_eq!(YWD.2, D.weekday() + 1);
        // h/min/s/ms 是「添加」，01:00 + 22:59:59.999 仍在同一天
        assert_eq!(D.iso_ywd(), D.h(22).min(59).s(59).ms(999).iso_ywd());
        // 同一时刻换到 UTC 是 2026-07-10 17:00，仍在第 28 周但为周五(5)
        let utc = D.to_timezone::<{ Timezone::UTC }>();
        assert_eq!(utc.iso_ywd(), (2026, 28, 5));
    }

    #[test]
    fn from_iso_ywd_boundaries_and_const() {
        const CROSS: BeijingDateTime = BeijingDateTime::from_iso_ywd(2026, 53, 5);
        assert_eq!(CROSS.ymd(), (2027, 1, 1));
        assert_eq!(CROSS.iso_ywd(), (2026, 53, 5));

        const NEXT: BeijingDateTime = BeijingDateTime::from_iso_ywd(2027, 1, 1);
        assert_eq!(NEXT.ymd(), (2027, 1, 4));

        const PREV: BeijingDateTime = BeijingDateTime::from_iso_ywd(2020, 1, 1);
        assert_eq!(PREV.ymd(), (2019, 12, 30));

        const BASE: BeijingDateTime = BeijingDateTime::from_iso_ywd(2000, 9, 3);
        assert_eq!(BASE.ymd(), (2000, 3, 1));
        assert_eq!(BASE.iso_ywd(), (2000, 9, 3));
    }

    #[test]
    fn from_iso_ywd_roundtrip_over_years() {
        // 逐日覆盖 2015..2030，含 52/53 周年份与跨 ISO 年边界
        let start = UtcDateTime::from_ymd(2015, 1, 1);
        let days = 16 * 366;
        for i in 0..days {
            let dt = start.add(Duration::from_days(i));
            let (iso_year, week, iso_day) = dt.iso_ywd();
            let back = UtcDateTime::from_iso_ywd(iso_year, week, iso_day);
            assert_eq!(back.as_duration(), dt.as_duration(), "roundtrip failed at {i}");
        }
    }
}