// ============================================================
// duration_float.rs
// ============================================================

//! Duration 浮点扩展（独立文件）
//!
//! 为科学计算场景提供 f64 ↔ Duration 的双向转换。
//! 内部始终以 i64 毫秒存储，浮点仅在入口和出口使用。
//!
//! # 精度说明
//!
//! f64 拥有 53 位尾数（1 位隐含 + 52 位显式），可精确表示绝对值 ≤ 2^53
//!（约 9.01×10^15）的所有整数。i64 最大值为 63 位（约 9.22×10^18），
//! 超出 53 位的部分最多丢失低 10 位，即最大误差不超过 1023 毫秒（不到 1.024 秒）。
//!
//! 转换为毫秒相当于 ±285 万年的精确范围，远超 EPC 项目及一般工程场景需求。
//! 在 2^53 范围内 i64 ↔ f64 往返转换完全精确，零损失。
//!

use super::Duration;
use crate::duration_ns::{round_ties_even_f64, TryFromFloatSecsError};

// 复用 duration.rs 中定义的常量
const MS_PER_SEC: f64 = 1000.0;
const MS_PER_MIN: f64 = 60.0 * MS_PER_SEC;
const MS_PER_HOUR: f64 = 60.0 * MS_PER_MIN;
const MS_PER_DAY: f64 = 24.0 * MS_PER_HOUR;

impl Duration {
    // ============================================================
    // 浮点构造（科学计算入口）
    // ============================================================

    /// 从 f64 秒创建时间段
    ///
    /// f64 → i64 毫秒转换，小数部分截断到毫秒精度。
    /// 例如 `1.23456789` 秒 → `1234` 毫秒。
    /// 当秒数 × 1000 超过 2^53 时，低位毫秒可能发生舍入，最大误差 < 1.024 秒。
    pub fn from_secs_f64(secs: f64) -> Self {
        Self::from_millis((secs * MS_PER_SEC) as i64)
    }

    /// 从 f64 分钟创建时间段
    pub fn from_mins_f64(mins: f64) -> Self {
        Self::from_millis((mins * MS_PER_MIN) as i64)
    }

    /// 从 f64 小时创建时间段
    pub fn from_hours_f64(hours: f64) -> Self {
        Self::from_millis((hours * MS_PER_HOUR) as i64)
    }

    /// 从 f64 天创建时间段
    pub fn from_days_f64(days: f64) -> Self {
        Self::from_millis((days * MS_PER_DAY) as i64)
    }

    // ============================================================
    // 浮点访问器（科学计算出口，量化前使用）
    // ============================================================

    /// 获取总毫秒数（f64）
    ///
    /// 当毫秒数 ≤ 2^53 时，往返转换完全精确。
    /// 超过此范围最多丢失低 10 位（< 1024 毫秒）。
    pub fn as_millis_f64(&self) -> f64 {
        self.as_millis() as f64
    }

    /// 获取总秒数（f64）
    pub fn as_secs_f64(&self) -> f64 {
        self.as_millis() as f64 / MS_PER_SEC
    }

    /// 获取总分钟数（f64）
    pub fn as_mins_f64(&self) -> f64 {
        self.as_millis() as f64 / MS_PER_MIN
    }

    /// 获取总小时数（f64）
    pub fn as_hours_f64(&self) -> f64 {
        self.as_millis() as f64 / MS_PER_HOUR
    }

    /// 获取总天数（f64）
    pub fn as_days_f64(&self) -> f64 {
        self.as_millis() as f64 / MS_PER_DAY
    }

    // ============================================================
    // 对齐 std::time::Duration 的浮点 API（非破坏性扩展）
    // ============================================================

    /// 由 f32 秒创建（与 [`Self::from_secs_f64`] 一致，截断到毫秒）
    pub fn from_secs_f32(secs: f32) -> Self {
        Self::from_secs_f64(secs as f64)
    }

    /// 由 f64 秒创建，四舍五入（ties-to-even）到毫秒；
    /// 负数、非有限值或超出 `i64` 毫秒范围时返回 `Err`（与 std 语义一致）
    pub fn try_from_secs_f64(secs: f64) -> Result<Self, TryFromFloatSecsError> {
        if !secs.is_finite() || secs < 0.0 {
            return Err(TryFromFloatSecsError);
        }
        let ms = round_ties_even_f64(secs * MS_PER_SEC);
        if ms >= (i64::MAX as f64) {
            return Err(TryFromFloatSecsError);
        }
        let ms_i = ms as i64;
        if ms_i < 0 {
            return Err(TryFromFloatSecsError);
        }
        Ok(Self::from_millis(ms_i))
    }

    /// [`Self::try_from_secs_f64`] 的 f32 版本
    pub fn try_from_secs_f32(secs: f32) -> Result<Self, TryFromFloatSecsError> {
        Self::try_from_secs_f64(secs as f64)
    }

    /// 总秒数（f32）
    pub fn as_secs_f32(&self) -> f32 {
        self.as_secs_f64() as f32
    }

    /// `Duration * f64`，四舍五入到毫秒；rhs 为负/非有限或结果溢出时 panic
    pub fn mul_f64(self, rhs: f64) -> Self {
        assert!(rhs.is_finite() && rhs >= 0.0, "cannot multiply Duration by negative or non-finite f64");
        let ms = round_ties_even_f64(self.ms as f64 * rhs);
        assert!(
            ms >= i64::MIN as f64 && ms <= i64::MAX as f64,
            "overflow when multiplying Duration by f64"
        );
        Self::from_millis(ms as i64)
    }

    pub fn mul_f32(self, rhs: f32) -> Self {
        self.mul_f64(rhs as f64)
    }

    /// `Duration / f64`，四舍五入到毫秒；rhs <= 0 / 非有限或结果溢出时 panic
    pub fn div_f64(self, rhs: f64) -> Self {
        assert!(rhs.is_finite() && rhs > 0.0, "cannot divide Duration by non-positive or non-finite f64");
        let ms = round_ties_even_f64(self.ms as f64 / rhs);
        assert!(
            ms >= i64::MIN as f64 && ms <= i64::MAX as f64,
            "overflow when dividing Duration by f64"
        );
        Self::from_millis(ms as i64)
    }

    pub fn div_f32(self, rhs: f32) -> Self {
        self.div_f64(rhs as f64)
    }

    /// `self / rhs`（f64 比例）
    pub fn div_duration_f64(self, rhs: Self) -> f64 {
        self.as_millis() as f64 / rhs.as_millis() as f64
    }

    pub fn div_duration_f32(self, rhs: Self) -> f32 {
        self.div_duration_f64(rhs) as f32
    }

    /// 向零取整的 Duration 间整数除法（吸收 std nightly API）
    pub const fn div_duration_floor(self, rhs: Self) -> u128 {
        assert!(self.ms >= 0 && rhs.ms > 0, "invalid operands for div_duration_floor");
        (self.ms / rhs.ms) as u128
    }

    /// 向上取整的 Duration 间整数除法（吸收 std nightly API）
    pub const fn div_duration_ceil(self, rhs: Self) -> u128 {
        assert!(self.ms >= 0 && rhs.ms > 0, "invalid operands for div_duration_ceil");
        ((self.ms + rhs.ms - 1) / rhs.ms) as u128
    }
}

// ============================================================
// 测试
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_from_float() {
        assert_eq!(Duration::from_secs_f64(1.5).as_millis(), 1500);
        assert_eq!(Duration::from_mins_f64(0.5).as_millis(), 30_000);
        assert_eq!(Duration::from_hours_f64(0.25).as_millis(), 900_000);
    }

    #[test]
    fn test_as_float() {
        let dur = Duration::from_millis(1500);
        assert!((dur.as_secs_f64() - 1.5).abs() < f64::EPSILON);
        assert!((dur.as_mins_f64() - 0.025).abs() < f64::EPSILON);
    }

    #[test]
    fn test_roundtrip() {
        let original = 2.75;
        let dur = Duration::from_secs_f64(original);
        let recovered = dur.as_secs_f64();
        assert!((original - recovered).abs() < 0.001);
    }

    #[test]
    fn test_f64_integer_precision() {
        // 验证 2^53 范围内 i64 → f64 → i64 往返精确
        let ms: i64 = 9_007_199_254_740_991; // 2^53 - 1
        let dur = Duration::from_millis(ms);
        let recovered = dur.as_millis_f64() as i64;
        assert_eq!(ms, recovered);
    }

    #[test]
    fn test_large_value() {
        // f64 可表示极大值，转换受 i64 范围限制
        let dur = Duration::from_secs_f64(1e12); // 约 31,688 年
        assert!(dur.as_millis() > 0);
    }

    #[test]
    fn test_std_aligned_float_api() {
        assert_eq!(Duration::from_secs_f32(1.5).as_millis(), 1500);
        assert_eq!(Duration::try_from_secs_f64(1.2345), Ok(Duration::from_millis(1234)));
        assert_eq!(Duration::try_from_secs_f64(1.2346), Ok(Duration::from_millis(1235)));
        assert!(Duration::try_from_secs_f64(-1.0).is_err());
        assert!(Duration::try_from_secs_f64(f64::NAN).is_err());
        assert!(Duration::try_from_secs_f32(1e30).is_err());
        assert_eq!(Duration::from_millis(1500).as_secs_f32(), 1.5);
        assert_eq!(Duration::from_millis(1500).mul_f64(2.0), Duration::from_secs(3));
        assert_eq!(Duration::from_millis(1500).mul_f32(2.0), Duration::from_secs(3));
        assert_eq!(Duration::from_millis(1500).div_f64(2.0), Duration::from_millis(750));
        assert_eq!(Duration::from_millis(1500).div_f32(2.0), Duration::from_millis(750));
        assert_eq!(Duration::from_secs(1).div_duration_f64(Duration::from_millis(250)), 4.0);
        assert_eq!(Duration::from_secs(1).div_duration_f32(Duration::from_millis(250)), 4.0);
        assert_eq!(Duration::from_secs(1).div_duration_floor(Duration::from_millis(300)), 3);
        assert_eq!(Duration::from_secs(1).div_duration_ceil(Duration::from_millis(300)), 4);
    }
}