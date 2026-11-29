//! 时区转换与 ISO 输出：验证半小时时区、负时区、跨日换算
//!
//! 运行：`cargo run --example timezones`

use const_time::{BeijingDateTime, DateTime, Timezone, UtcDateTime};

fn main() {
    // 同一时刻在不同时区的读数
    let bj = BeijingDateTime::from_ymd(2026, 7, 11).h(14).min(30);
    println!("北京 (UTC+8):  {}", bj.to_iso_string());

    let utc: UtcDateTime = bj.to_timezone();
    println!("UTC  (UTC+0):  {}", utc.to_iso_string());

    let ny: DateTime<{ Timezone::NEWYORK }> = bj.to_timezone();
    println!("纽约 (UTC-5):  {}", ny.to_iso_string());

    let india: DateTime<{ Timezone::INDIA }> = bj.to_timezone();
    println!("印度 (UTC+5:30): {}", india.to_iso_string());

    let tokyo: DateTime<{ Timezone::TOKYO }> = bj.to_timezone();
    println!("东京 (UTC+9):  {}", tokyo.to_iso_string());

    // 跨日换算：北京凌晨 → 纽约前一天下午
    let bj_morning = BeijingDateTime::from_ymd(2026, 7, 11).h(8);
    let ny_prev: DateTime<{ Timezone::NEWYORK }> = bj_morning.to_timezone();
    println!("\n北京 07-11 08:00 → 纽约 {}", ny_prev.to_iso_string());

    // 时区偏移常量可以参与 const 泛型
    const OFFSET: i64 = Timezone::BEIJING;
    assert_eq!(OFFSET, 8 * 3600 * 1000);
    println!("\n北京偏移常量: {} ms", OFFSET);
}
