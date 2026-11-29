//! 编译期计算：本库的核心卖点——所有计算都可在 `const` 上下文完成
//!
//! 运行：`cargo run --example const_magic`
//!
//! 这些常量全部在编译期求值，运行时零开销。

use const_time::{BeijingDateTime, Duration, Period, Timezone, UtcDateTime};

// 编译期构造时间点
const DEADLINE: BeijingDateTime = BeijingDateTime::from_ymd(2026, 12, 31).h(18).min(0);

// 编译期精确偏移
const REMINDER: BeijingDateTime = DEADLINE.sub(Duration::from_days(7));

// 编译期历法偏移
const NEXT_QUARTER: BeijingDateTime = DEADLINE.cross(Period::from_quarters(1));

// 编译期计算差值
const COUNTDOWN: Duration = DEADLINE.diff(BeijingDateTime::from_ymd(2026, 7, 11));

// 编译期时区转换
const DEADLINE_UTC: UtcDateTime = DEADLINE.to_timezone::<{ Timezone::UTC }>();

fn main() {
    println!("截止（北京）:  {}", DEADLINE.to_iso_string());
    println!("提前 7 天提醒: {}", REMINDER.to_iso_string());
    println!("下个季度:      {}", NEXT_QUARTER.to_iso_string());
    println!("倒计时:        {} 天", COUNTDOWN.as_days());
    println!("截止（UTC）:   {}", DEADLINE_UTC.to_iso_string());

    // 编译期比较
    assert!(REMINDER.lt(DEADLINE));
    assert!(DEADLINE.eq(DEADLINE));

    // 编译期生成固定长度日期字节（无堆分配）
    const DATE: [u8; 10] = match DEADLINE.to_iso_date() {
        Some(b) => b,
        None => *b"0000-00-00",
    };
    println!("编译期日期:    {}", core::str::from_utf8(&DATE).unwrap());

    println!("\n以上全部为 const 求值，运行时零开销。");
}
