//! Integer tick timeline time and rational frame rates.
//!
//! Time in the model is strictly integer ticks (`254_016_000_000` ticks per second),
//! which divides evenly by common frame rates (24, 25, 30, 50, 60, 24000/1001,
//! 30000/1001, 60000/1001) and common audio sample rates (44.1 kHz, 48 kHz).

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

/// Exact number of timeline ticks per second.
pub const TICKS_PER_SECOND: i64 = 254_016_000_000;

/// Integer timeline timestamp or duration measured in ticks.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Tick(i64);

impl Tick {
    /// Zero ticks (start of timeline).
    pub const ZERO: Self = Self(0);

    /// Creates a `Tick` from a raw tick count.
    #[must_use]
    pub const fn from_raw(value: i64) -> Self {
        Self(value)
    }

    /// Returns the raw integer tick count.
    #[must_use]
    pub const fn raw(self) -> i64 {
        self.0
    }

    /// Returns `true` if this tick value is negative.
    #[must_use]
    pub const fn is_negative(self) -> bool {
        self.0 < 0
    }

    /// Adds two tick values with overflow checking.
    ///
    /// # Errors
    /// Returns [`CoreError::TimeOverflow`] on `i64` overflow.
    pub fn checked_add(self, rhs: Self) -> Result<Self, CoreError> {
        self.0
            .checked_add(rhs.0)
            .map(Self)
            .ok_or(CoreError::TimeOverflow)
    }

    /// Subtracts two tick values with overflow checking.
    ///
    /// # Errors
    /// Returns [`CoreError::TimeOverflow`] on `i64` underflow/overflow.
    pub fn checked_sub(self, rhs: Self) -> Result<Self, CoreError> {
        self.0
            .checked_sub(rhs.0)
            .map(Self)
            .ok_or(CoreError::TimeOverflow)
    }

    /// Converts whole seconds into exact ticks using checked arithmetic.
    ///
    /// # Errors
    /// Returns [`CoreError::TimeOverflow`] on overflow.
    pub fn from_seconds_i64(seconds: i64) -> Result<Self, CoreError> {
        seconds
            .checked_mul(TICKS_PER_SECOND)
            .map(Self)
            .ok_or(CoreError::TimeOverflow)
    }

    /// Formats a non-negative tick position as `HH:MM:SS:FF` integer timecode at `rate`.
    ///
    /// # Errors
    /// Returns [`CoreError`] if the tick is negative, `rate` is invalid, or arithmetic overflows.
    pub fn to_timecode(self, rate: FrameRate) -> Result<String, CoreError> {
        if self.0 < 0 {
            return Err(CoreError::NegativeTick(self.0));
        }
        let rate = rate.validate()?;
        let total_frames = self.to_frame_floor(rate)?;
        let nominal_fps = i64::from(rate.num())
            .checked_add(i64::from(rate.den()) / 2)
            .and_then(|v| v.checked_div(i64::from(rate.den())))
            .filter(|v| *v > 0)
            .ok_or(CoreError::InvalidFrameRate {
                num: rate.num(),
                den: rate.den(),
            })?;
        let frames = total_frames % nominal_fps;
        let total_seconds = total_frames / nominal_fps;
        let seconds = total_seconds % 60;
        let total_minutes = total_seconds / 60;
        let minutes = total_minutes % 60;
        let hours = total_minutes / 60;
        Ok(format!("{hours:02}:{minutes:02}:{seconds:02}:{frames:02}"))
    }

    /// Converts a frame index at `rate` into ticks using checked 128-bit arithmetic.
    ///
    /// # Errors
    /// Returns [`CoreError::InvalidFrameRate`] if `rate` is invalid, or
    /// [`CoreError::TimeOverflow`] if the result does not fit in `i64`.
    pub fn from_frames(frame: i64, rate: FrameRate) -> Result<Self, CoreError> {
        let rate = rate.validate()?;
        let numerator = i128::from(frame)
            .checked_mul(i128::from(TICKS_PER_SECOND))
            .and_then(|v| v.checked_mul(i128::from(rate.den())))
            .ok_or(CoreError::TimeOverflow)?;
        let ticks =
            numerator
                .checked_div(i128::from(rate.num()))
                .ok_or(CoreError::InvalidFrameRate {
                    num: rate.num(),
                    den: rate.den(),
                })?;
        let narrowed = i64::try_from(ticks).map_err(|_| CoreError::TimeOverflow)?;
        Ok(Self(narrowed))
    }

    /// Converts this tick position into a floored frame index at `rate`.
    ///
    /// # Errors
    /// Returns [`CoreError::InvalidFrameRate`] if `rate` is invalid, or
    /// [`CoreError::TimeOverflow`] if the result does not fit in `i64`.
    pub fn to_frame_floor(self, rate: FrameRate) -> Result<i64, CoreError> {
        let rate = rate.validate()?;
        let numerator = i128::from(self.0)
            .checked_mul(i128::from(rate.num()))
            .ok_or(CoreError::TimeOverflow)?;
        let denom = i128::from(TICKS_PER_SECOND)
            .checked_mul(i128::from(rate.den()))
            .ok_or(CoreError::TimeOverflow)?;
        if denom == 0 {
            return Err(CoreError::InvalidFrameRate {
                num: rate.num(),
                den: rate.den(),
            });
        }
        let frame = numerator.div_euclid(denom);
        i64::try_from(frame).map_err(|_| CoreError::TimeOverflow)
    }
}

impl fmt::Display for Tick {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Rational frames-per-second rate with strictly positive numerator and denominator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "RawFrameRate")]
pub struct FrameRate {
    num: u32,
    den: u32,
}

#[derive(Deserialize)]
struct RawFrameRate {
    num: u32,
    den: u32,
}

impl TryFrom<RawFrameRate> for FrameRate {
    type Error = CoreError;

    fn try_from(raw: RawFrameRate) -> Result<Self, Self::Error> {
        Self::new(raw.num, raw.den)
    }
}

impl FrameRate {
    /// 23.976 fps (24000/1001).
    pub const FPS_23_976: Self = Self {
        num: 24_000,
        den: 1_001,
    };
    /// 24 fps.
    pub const FPS_24: Self = Self { num: 24, den: 1 };
    /// 25 fps.
    pub const FPS_25: Self = Self { num: 25, den: 1 };
    /// 29.97 fps (30000/1001).
    pub const FPS_29_97: Self = Self {
        num: 30_000,
        den: 1_001,
    };
    /// 30 fps.
    pub const FPS_30: Self = Self { num: 30, den: 1 };
    /// 50 fps.
    pub const FPS_50: Self = Self { num: 50, den: 1 };
    /// 59.94 fps (60000/1001).
    pub const FPS_59_94: Self = Self {
        num: 60_000,
        den: 1_001,
    };
    /// 60 fps.
    pub const FPS_60: Self = Self { num: 60, den: 1 };

    /// Common rational frame rate presets in display order.
    pub const ALL_PRESETS: [Self; 6] = [
        Self::FPS_24,
        Self::FPS_25,
        Self::FPS_30,
        Self::FPS_60,
        Self::FPS_29_97,
        Self::FPS_59_94,
    ];

    /// Validates and constructs a rational frame rate.
    ///
    /// # Errors
    /// Returns [`CoreError::InvalidFrameRate`] if `num == 0` or `den == 0`.
    pub const fn new(num: u32, den: u32) -> Result<Self, CoreError> {
        if num == 0 || den == 0 {
            return Err(CoreError::InvalidFrameRate { num, den });
        }
        Ok(Self { num, den })
    }

    /// Validates an already-deserialized frame rate.
    ///
    /// # Errors
    /// Returns [`CoreError::InvalidFrameRate`] if `num == 0` or `den == 0`.
    pub const fn validate(self) -> Result<Self, CoreError> {
        Self::new(self.num, self.den)
    }

    /// Returns the numerator.
    #[must_use]
    pub const fn num(self) -> u32 {
        self.num
    }

    /// Returns the denominator.
    #[must_use]
    pub const fn den(self) -> u32 {
        self.den
    }
}

impl Default for FrameRate {
    fn default() -> Self {
        Self::FPS_30
    }
}

impl fmt::Display for FrameRate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.den == 1 {
            write!(f, "{} fps", self.num)
        } else {
            write!(f, "{}/{} fps", self.num, self.den)
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn frame_tick_roundtrip_common_rates() {
        let rates = [
            FrameRate::FPS_24,
            FrameRate::FPS_25,
            FrameRate::FPS_30,
            FrameRate::FPS_60,
            FrameRate::FPS_29_97,
            FrameRate::FPS_59_94,
        ];
        for rate in rates {
            for frame in [0_i64, 1, 24, 30, 1000, 108_000] {
                let tick = Tick::from_frames(frame, rate).unwrap();
                let back = tick.to_frame_floor(rate).unwrap();
                assert_eq!(back, frame, "rate {rate} frame {frame}");
            }
        }
    }

    #[test]
    fn ticks_per_second_divides_evenly_by_ntsc_and_integer_rates() {
        for rate in [
            FrameRate::FPS_24,
            FrameRate::FPS_25,
            FrameRate::FPS_30,
            FrameRate::FPS_60,
            FrameRate::FPS_29_97,
            FrameRate::FPS_59_94,
        ] {
            let num = i128::from(TICKS_PER_SECOND) * i128::from(rate.den());
            assert_eq!(num % i128::from(rate.num()), 0, "rate {rate}");
        }
    }

    #[test]
    fn rejects_zero_frame_rate_components() {
        assert!(matches!(
            FrameRate::new(0, 1),
            Err(CoreError::InvalidFrameRate { num: 0, den: 1 })
        ));
        assert!(matches!(
            FrameRate::new(30, 0),
            Err(CoreError::InvalidFrameRate { num: 30, den: 0 })
        ));
        assert!(serde_json::from_str::<FrameRate>(r#"{"num":0,"den":1}"#).is_err());
        assert!(serde_json::from_str::<FrameRate>(r#"{"num":30,"den":0}"#).is_err());
    }

    #[test]
    fn checked_arithmetic_reports_overflow() {
        let max = Tick::from_raw(i64::MAX);
        assert!(matches!(
            max.checked_add(Tick::from_raw(1)),
            Err(CoreError::TimeOverflow)
        ));
        let min = Tick::from_raw(i64::MIN);
        assert!(matches!(
            min.checked_sub(Tick::from_raw(1)),
            Err(CoreError::TimeOverflow)
        ));
    }

    #[test]
    fn formats_integer_timecode_and_checks_negative() {
        let t = Tick::from_frames(30 * 65 + 12, FrameRate::FPS_30).unwrap();
        assert_eq!(t.to_timecode(FrameRate::FPS_30).unwrap(), "00:01:05:12");
        assert_eq!(
            Tick::from_seconds_i64(2)
                .unwrap()
                .to_timecode(FrameRate::FPS_24)
                .unwrap(),
            "00:00:02:00"
        );
        assert!(matches!(
            Tick::from_raw(-1).to_timecode(FrameRate::FPS_30),
            Err(CoreError::NegativeTick(-1))
        ));
    }
}
