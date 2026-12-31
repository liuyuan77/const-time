//! 基础用法：构造、读取、运算、格式化、星期几与 ISO 周
//!
//! 运行：`cargo run --example basics`

use const_time::{BeijingDateTime, Duration, Period, TimeRange, Timezone, Weekday};

fn main() {
    // 1) 三种构造方式
    let dt = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30).s(15).ms(500);
    println!("绝对时间:      {:?}", dt.ymd_hms());
    println!("ISO 8601:      {}", dt.to_iso_string());
    println!("日期:          {}", dt.to_date_string());
    println!("时间:          {}", dt.to_time_string());

    // from_period 接收「相对基准点 2000-03 的月数」，需先减去基准年月
    let base = Period::from_years(2000).m(3);
    let rel_months = Period::from_years(2026).m(7).sub(base);
    let from_period = BeijingDateTime::from_period(rel_months).d(10).h(14);
    println!("Period 构造:   {}", from_period.to_iso_string());

    // from_duration 同样以 2000-03-01 00:00:00.000 为基准，单位是精确毫秒
    let from_dur = BeijingDateTime::from_duration(Duration::from_days(30).h(17));
    println!("Duration 构造: {}", from_dur.to_iso_string());

    // 2) 字段读取
    println!("\n年/月/日:      {}/{}/{}", dt.year(), dt.subyear_month().as_ordinal(), dt.day());
    println!("时/分/秒/毫秒: {}:{}:{}.{}", dt.hour(), dt.minute(), dt.second(), dt.millis());

    // 3) 精确时长偏移（物理单位，毫秒精确）
    let later = dt.add(Duration::from_hours(5).min(30));
    println!("\n+5h30m:        {}", later.to_iso_string());
    println!("差值:          {} 小时", later.diff(dt).as_hours());

    // 4) 历法偏移（按日历精确计算，月长 28–31 天）
    let next_month = dt + Period::from_months(1);
    println!("+1 个月:       {}", next_month.to_iso_string());

    // 5) 时间区间 [start, end)
    let range = TimeRange::new(dt, dt.add(Duration::from_days(1)));
    println!("\n区间:          {} ~ {}", range.start().to_iso_string(), range.end().to_iso_string());
    println!("时长:          {} 小时", range.duration().as_hours());
    println!("含起点:        {}", range.contains(dt));
    println!("含终点:        {}", range.contains(dt.add(Duration::from_days(1))));

    // 6) 星期几与 ISO 8601 周（0 = 周一 … 6 = 周日；全 const、O(1)）
    let wd: Weekday<{ Timezone::BEIJING }> = dt.weekday();
    let (iso_year, iso_week, iso_wd) = dt.iso_ywd();
    println!("\n星期几:        {:?} ({})", wd, wd as i64);
    println!("ISO 周:        {:04}-W{:02}-{}", iso_year, iso_week, iso_wd as i64 + 1);

    // Weekday<OFFSET_MS> 绑定时区语境：同一时刻换到 UTC，本地日期与星期可能差一天
    let early = BeijingDateTime::from_ymd(2026, 7, 11).h(1);
    let early_utc = early.to_timezone::<{ Timezone::UTC }>();
    println!("北京凌晨:      {} {:?}", early.to_date_string(), early.weekday());
    println!("同一时刻 UTC:  {} {:?}", early_utc.to_date_string(), early_utc.weekday());
}
