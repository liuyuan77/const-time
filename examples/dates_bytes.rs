//! const 字节数组日期转换：紧凑格式 / ISO 格式 / 扩展年份（公元前）
//!
//! 运行：`cargo run --example dates_bytes`
//!
//! 这些方法返回定长 `[u8; N]`（栈上、无堆分配、可 const），适合嵌入式 / 固定缓冲区场景。

use const_time::BeijingDateTime;

fn main() {
    let dt = BeijingDateTime::from_ymd(2026, 7, 11);

    // 紧凑日期 YYYYMMDD（8 字节）
    let compact = dt.to_compact_date().unwrap();
    println!("紧凑日期:  {}", core::str::from_utf8(&compact).unwrap());

    // ISO 日期 YYYY-MM-DD（10 字节）
    let iso = dt.to_iso_date().unwrap();
    println!("ISO 日期:  {}", core::str::from_utf8(&iso).unwrap());

    // 扩展年份：N 可变，支持公元前负年、前导补 0
    let ext10 = dt.to_iso_date_ext::<10>().unwrap();
    println!("扩展(10):  {}", core::str::from_utf8(&ext10).unwrap());

    let ext16 = dt.to_iso_date_ext::<16>().unwrap();
    println!("扩展(16):  {}", core::str::from_utf8(&ext16).unwrap());

    let ancient = BeijingDateTime::from_ymd(-1, 7, 11).to_iso_date_ext::<10>().unwrap();
    println!("公元前 1 年: {}", core::str::from_utf8(&ancient).unwrap());

    // 反向解析：生成 → 解析，往返一致
    let back = BeijingDateTime::from_compact_date(compact).unwrap();
    println!("\n紧凑往返:  {:?} → {:?}", dt.ymd(), back.ymd());
    assert_eq!(back.ymd(), dt.ymd());

    let back_iso = BeijingDateTime::from_iso_date_ext(iso).unwrap();
    println!("ISO 往返:   {:?} → {:?}", dt.ymd(), back_iso.ymd());
    assert_eq!(back_iso.ymd(), dt.ymd());
}
