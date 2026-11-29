// ============================================================
// datetime_string.rs
// ============================================================

//! DateTime 的 const 字符串/字节数组转换扩展。
//!
//! 注意：本模块目前不纳入 1.0 API 稳定性承诺。
//! 功能可用且已测试，但后续版本可能调整细节；不影响当前使用。

use super::DateTime;

/// 单个 ASCII 十进制数字 → i64；非数字返回 None（const 友好，无 panic）
const fn dec(c: u8) -> Option<i64> {
    let d = c.wrapping_sub(b'0');
    if d <= 9 { Some(d as i64) } else { None }
}

impl<const OFFSET_MS: i64> DateTime<OFFSET_MS> {
    pub const fn to_compact_date(&self) -> Option<[u8; 8]> {
        let (y, m, d) = self.ymd();

        // 年范围：四位无符号
        if y < 0 || y > 9999 { return None; }

        // 不用检查月、日的规范性，来源自带规范性规整

        let mut buf = [0u8; 8];

        // 日（2 位）
        buf[7] = b'0' + (d % 10) as u8;
        buf[6] = b'0' + (d / 10) as u8;

        // 月（2 位）
        buf[5] = b'0' + (m % 10) as u8;
        buf[4] = b'0' + (m / 10) as u8;

        // 年（4 位）
        let mut v = y;

        buf[3] = b'0' + (v % 10) as u8; v /= 10;
        buf[2] = b'0' + (v % 10) as u8; v /= 10;
        buf[1] = b'0' + (v % 10) as u8; v /= 10;
        buf[0] = b'0' + (v % 10) as u8;

        Some(buf)
    }

    pub const fn to_iso_date(&self) -> Option<[u8; 10]> {
        let (y, m, d) = self.ymd();

        // 年范围：四位无符号
        if y < 0 || y > 9999 { return None; }

        // 不用检查月、日的规范性，来源自带规范性规整

        let mut buf = [0u8; 10];

        // 日（2 位）
        buf[9] = b'0' + (d % 10) as u8;
        buf[8] = b'0' + (d / 10) as u8;
        buf[7] = b'-';

        // 月（2 位）
        buf[6] = b'0' + (m % 10) as u8;
        buf[5] = b'0' + (m / 10) as u8;
        buf[4] = b'-';

        // 年（4 位）
        let mut v = y;

        buf[3] = b'0' + (v % 10) as u8; v /= 10;
        buf[2] = b'0' + (v % 10) as u8; v /= 10;
        buf[1] = b'0' + (v % 10) as u8; v /= 10;
        buf[0] = b'0' + (v % 10) as u8;

        Some(buf)
    }

    /// 扩展 ISO 日期：`[年]-[月2]-[日2]`
    ///
    /// - 总长 `N`，年字段宽 = `N - 6`
    /// - 年：可选负号 + 数字，补 `'0'`（ISO 扩展年份）
    /// - 月、日：各 2 位，依赖 `ymd()` 的规范性
    /// - 负号在最左；若年数字占满字段，无位放负号 → `None`
    ///
    /// # 范围
    ///
    /// - `N ∈ [7, 16]`
    ///   - `7`：年 1 位
    ///   - `16`：年 9 位数字 + 1 符号
    /// - 年支持负数（公元前）
    pub const fn to_iso_date_ext<const N: usize>(&self) -> Option<[u8; N]> {
        // 年字段宽 = N - 6，至少 1 位；最多 10 位（9 数字 + 1 符号）
        if N < 7 || N > 16 { return None; }

        let (y, m, d) = self.ymd();

        let mut buf = [0u8; N];
        let mut pos: usize = N;      // 下一个待写位置（从右往左）

        // 1. 日（2 位）
        pos -= 1; buf[pos] = b'0' + (d % 10) as u8;
        pos -= 1; buf[pos] = b'0' + (d / 10) as u8;

        // 2. '-' + 月
        pos -= 1; buf[pos] = b'-';
        pos -= 1; buf[pos] = b'0' + (m % 10) as u8;
        pos -= 1; buf[pos] = b'0' + (m / 10) as u8;

        // 3. '-'
        pos -= 1; buf[pos] = b'-';
        // 此时 pos == N - 6，即年字段右边界

        // 4. 年数字（从右往左，低位到高位）
        let neg = y < 0;
        // y 来源于毫秒时间戳，受 i64 毫秒范围约束，不可能到 i64::MIN
        let mut v = if neg { -y } else { y };

        loop {
            if pos == 0 { return None; }   // 先检查，再写入
            pos -= 1;
            buf[pos] = b'0' + (v % 10) as u8;
            v /= 10;
            if v == 0 { break; }
        }

        // 5. 补 '0' 到 buf[0]
        while pos > 0 {
            pos -= 1;
            buf[pos] = b'0';
        }

        // 6. 负号：替换 buf[0]
        if neg {
            if buf[0] != b'0' { return None; }   // 无位放负号
            buf[0] = b'-';
        }

        Some(buf)
    }







    /// 从紧凑日期 `YYYYMMDD` 构造（固定 8 字节）
    ///
    /// - 年：4 位无符号，`0000`–`9999`
    /// - 月：2 位，`01`–`12`
    /// - 日：2 位，`01`–`31`
    /// - 全部必须为 ASCII 数字
    /// - 月长、闰年差异由 `from_ymd` 规范化，严格校验靠往返
    ///
    /// 越界或非法 → `None`
    pub const fn from_compact_date(b: [u8; 8]) -> Option<Self> {
        // ===== 1. 日（buf[6], buf[7]）=====
        let d1 = b[7].wrapping_sub(b'0');
        if d1 > 9 { return None; }
        let d0 = b[6].wrapping_sub(b'0');
        if d0 > 9 { return None; }
        let d = (d0 as i64) * 10 + (d1 as i64);

        // ===== 2. 月（buf[4], buf[5]）=====
        let m1 = b[5].wrapping_sub(b'0');
        if m1 > 9 { return None; }
        let m0 = b[4].wrapping_sub(b'0');
        if m0 > 9 { return None; }
        let m = (m0 as i64) * 10 + (m1 as i64);

        // ===== 3. 年（buf[0..4]）=====
        let y3 = b[3].wrapping_sub(b'0'); if y3 > 9 { return None; }
        let y2 = b[2].wrapping_sub(b'0'); if y2 > 9 { return None; }
        let y1 = b[1].wrapping_sub(b'0'); if y1 > 9 { return None; }
        let y0 = b[0].wrapping_sub(b'0'); if y0 > 9 { return None; }
        let y = (((y0 as i64) * 10 + (y1 as i64)) * 10 + (y2 as i64)) * 10 + (y3 as i64);

        // ===== 4. 月、日范围 =====
        if m < 1 || m > 12 { return None; }
        if d < 1 || d > 31 { return None; }

        Some(Self::from_ymd(y, m, d))
    }

    /// 解析 `to_iso_date_ext::<N>` 生成的扩展 ISO 日期（`[年]-[月2]-[日2]`）。
    ///
    /// 年字段宽 `N - 6`（N≥7），可为前导 0、前导空格及可选负号（公元前），
    /// 与 `to_iso_date_ext` 的补 0 / 负号输出对称，支持二者往返。
    pub const fn from_iso_date_ext<const N: usize>(b: [u8; N]) -> Option<Self> {
        if N < 7 { return None; }

        // 固定尾部：`-MM-DD`（6 字节），年字段在 [0, N-6)
        let yd = N - 6;

        // 1. 分隔符位置
        if b[N - 3] != b'-' || b[N - 6] != b'-' { return None; }

        // 2. 日（b[N-2], b[N-1]）
        let Some(d1) = dec(b[N - 1]) else { return None; };
        let Some(d0) = dec(b[N - 2]) else { return None; };
        let d = d0 * 10 + d1;
        if d < 1 || d > 31 { return None; }

        // 3. 月（b[N-5], b[N-4]）
        let Some(m1) = dec(b[N - 4]) else { return None; };
        let Some(m0) = dec(b[N - 5]) else { return None; };
        let m = m0 * 10 + m1;
        if m < 1 || m > 12 { return None; }

        // 4. 年字段 [0, yd)：前导空格 → 可选负号 → 数字（可含前导 0）
        let mut i: usize = 0;
        while i < yd && b[i] == b' ' { i += 1; }

        let mut neg = false;
        if i < yd && b[i] == b'-' { neg = true; i += 1; }

        let mut y: i128 = 0;
        let mut digits: usize = 0;
        while i < yd {
            let Some(v) = dec(b[i]) else { return None; };
            y = y * 10 + v as i128;
            digits += 1;
            if digits > 19 { return None; }   // 防 i128 溢出
            i += 1;
        }
        if digits == 0 { return None; }
        if neg { y = -y; }
        if y > i64::MAX as i128 || y < i64::MIN as i128 { return None; }

        Some(Self::from_ymd(y as i64, m, d))
    }
}

// ============================================================
// 测试
// ============================================================

#[cfg(test)]
mod tests {
    use crate::BeijingDateTime;

    // ------------------------------------------------------------
    // to_compact_date / to_iso_date
    // ------------------------------------------------------------

    #[test]
    fn test_to_compact_date() {
        let dt = BeijingDateTime::from_ymd(2026, 7, 11);
        assert_eq!(dt.to_compact_date(), Some(*b"20260711"));
    }

    #[test]
    fn test_to_compact_date_padded() {
        // 月、日均补零
        assert_eq!(
            BeijingDateTime::from_ymd(2000, 1, 1).to_compact_date(),
            Some(*b"20000101")
        );
        assert_eq!(
            BeijingDateTime::from_ymd(1999, 12, 31).to_compact_date(),
            Some(*b"19991231")
        );
    }

    #[test]
    fn test_to_compact_date_out_of_range() {
        // 年份超出 0000..=9999 → None
        assert_eq!(BeijingDateTime::from_ymd(-1, 1, 1).to_compact_date(), None);
        assert_eq!(BeijingDateTime::from_ymd(10000, 1, 1).to_compact_date(), None);
    }

    #[test]
    fn test_to_iso_date() {
        let dt = BeijingDateTime::from_ymd(2026, 7, 11);
        assert_eq!(dt.to_iso_date(), Some(*b"2026-07-11"));
        assert_eq!(
            BeijingDateTime::from_ymd(2000, 1, 1).to_iso_date(),
            Some(*b"2000-01-01")
        );
    }

    #[test]
    fn test_to_iso_date_out_of_range() {
        assert_eq!(BeijingDateTime::from_ymd(-1, 1, 1).to_iso_date(), None);
        assert_eq!(BeijingDateTime::from_ymd(10000, 1, 1).to_iso_date(), None);
    }

    // ------------------------------------------------------------
    // to_iso_date_ext
    // ------------------------------------------------------------

    #[test]
    fn test_to_iso_date_ext_default() {
        // N=10：年 4 位，与 to_iso_date 一致
        let dt = BeijingDateTime::from_ymd(2026, 7, 11);
        assert_eq!(dt.to_iso_date_ext::<10>(), Some(*b"2026-07-11"));
    }

    #[test]
    fn test_to_iso_date_ext_short_year() {
        // N=8：年字段仅 2 位，2026（4 位）放不下 → None（不截断）
        let dt = BeijingDateTime::from_ymd(2026, 7, 11);
        assert_eq!(dt.to_iso_date_ext::<8>(), None);
        // 2 位年份则恰好放下
        let dt = BeijingDateTime::from_ymd(26, 7, 11);
        assert_eq!(dt.to_iso_date_ext::<8>(), Some(*b"26-07-11"));
    }

    #[test]
    fn test_to_iso_date_ext_padded_year() {
        // N=16：年字段 10 位，高位补 0
        let dt = BeijingDateTime::from_ymd(2026, 7, 11);
        assert_eq!(dt.to_iso_date_ext::<16>(), Some(*b"0000002026-07-11"));
    }

    #[test]
    fn test_to_iso_date_ext_negative_year() {
        // 负年：最左放负号
        let dt = BeijingDateTime::from_ymd(-1, 7, 11);
        assert_eq!(dt.to_iso_date_ext::<10>(), Some(*b"-001-07-11"));
        // 年字段只有 1 位，放不下负号 → None
        assert_eq!(dt.to_iso_date_ext::<7>(), None);
    }

    #[test]
    fn test_to_iso_date_ext_bad_width() {
        let dt = BeijingDateTime::from_ymd(2026, 7, 11);
        assert_eq!(dt.to_iso_date_ext::<6>(), None);
        assert_eq!(dt.to_iso_date_ext::<17>(), None);
    }

    // ------------------------------------------------------------
    // from_compact_date
    // ------------------------------------------------------------

    #[test]
    fn test_from_compact_date() {
        let dt = BeijingDateTime::from_compact_date(*b"20260711").unwrap();
        assert_eq!(dt.ymd(), (2026, 7, 11));
    }

    #[test]
    fn test_from_compact_date_invalid() {
        // 非数字
        assert_eq!(BeijingDateTime::from_compact_date(*b"2026a711"), None);
        // 月越界
        assert_eq!(BeijingDateTime::from_compact_date(*b"20260011"), None);
        assert_eq!(BeijingDateTime::from_compact_date(*b"20261311"), None);
        // 日越界
        assert_eq!(BeijingDateTime::from_compact_date(*b"20260700"), None);
        assert_eq!(BeijingDateTime::from_compact_date(*b"20260732"), None);
    }

    #[test]
    fn test_compact_roundtrip() {
        for (y, m, d) in [(2026, 7, 11), (2000, 1, 1), (1999, 12, 31), (2024, 2, 29)] {
            let dt = BeijingDateTime::from_ymd(y, m, d);
            let bytes = dt.to_compact_date().unwrap();
            let back = BeijingDateTime::from_compact_date(bytes).unwrap();
            assert_eq!(back.ymd(), (y, m, d));
        }
    }

    // ------------------------------------------------------------
    // from_iso_date_ext
    // ------------------------------------------------------------

    #[test]
    fn test_from_iso_date_ext() {
        let dt = BeijingDateTime::from_iso_date_ext(*b"2026-07-11").unwrap();
        assert_eq!(dt.ymd(), (2026, 7, 11));
    }

    #[test]
    fn test_from_iso_date_ext_negative_year() {
        let dt = BeijingDateTime::from_iso_date_ext(*b"-001-07-11").unwrap();
        assert_eq!(dt.ymd(), (-1, 7, 11));
    }

    #[test]
    fn test_from_iso_date_ext_leading_spaces() {
        let dt = BeijingDateTime::from_iso_date_ext(*b"  2026-07-11").unwrap();
        assert_eq!(dt.ymd(), (2026, 7, 11));
    }

    #[test]
    fn test_from_iso_date_ext_invalid() {
        assert_eq!(BeijingDateTime::from_iso_date_ext::<4>(*b"abcd"), None);
        assert_eq!(BeijingDateTime::from_iso_date_ext(*b"2026-13-11"), None);
        assert_eq!(BeijingDateTime::from_iso_date_ext(*b"2026-07-00"), None);
        assert_eq!(BeijingDateTime::from_iso_date_ext(*b"2026-07-1x"), None);
    }

    #[test]
    fn test_iso_ext_roundtrip() {
        // to_iso_date_ext 的输出应能被 from_iso_date_ext 解析回来
        let original = BeijingDateTime::from_ymd(2026, 7, 11);
        let bytes = original.to_iso_date_ext::<10>().unwrap();
        let back = BeijingDateTime::from_iso_date_ext(bytes).unwrap();
        assert_eq!(back.ymd(), original.ymd());
    }

    // ------------------------------------------------------------
    // const 上下文能力（本库核心卖点）
    // ------------------------------------------------------------

    #[test]
    fn test_const_string_conversion() {
        const DT: BeijingDateTime = BeijingDateTime::from_ymd(2026, 7, 11);
        const COMPACT: Option<[u8; 8]> = DT.to_compact_date();
        const ISO: Option<[u8; 10]> = DT.to_iso_date();
        const EXT: Option<[u8; 10]> = DT.to_iso_date_ext::<10>();
        const BACK: Option<BeijingDateTime> = BeijingDateTime::from_compact_date(*b"20260711");
        const BACK_EXT: Option<BeijingDateTime> = BeijingDateTime::from_iso_date_ext(*b"2026-07-11");
        // 以上全部在 const 上下文求值即为「可 const」的证明；字节比较留到运行时
        assert_eq!(COMPACT, Some(*b"20260711"));
        assert_eq!(ISO, Some(*b"2026-07-11"));
        assert_eq!(EXT, Some(*b"2026-07-11"));
        assert_eq!(BACK.map(|d| d.ymd()), Some((2026, 7, 11)));
        assert_eq!(BACK_EXT.map(|d| d.ymd()), Some((2026, 7, 11)));
    }
}