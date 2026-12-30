//! Shared render graph and frame buffer types for Kiri.
//!
//! Both preview and export share this crate so rendered output stays consistent.

pub mod color;

pub use color::{YuvCoefficients, ycbcr_to_rgb8, yuv_coefficients, yuv420p_to_rgba8};

use kiri_core::{Project, Tick};
use thiserror::Error;

/// Hard memory cap per rendered RGBA8 frame (256 MiB) against hostile dimensions.
pub const MAX_FRAME_BYTES: usize = 256 * 1024 * 1024;

/// Bytes per pixel for RGBA8 frames.
pub const RGBA_BYTES_PER_PIXEL: usize = 4;

/// Errors produced during rendering.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RenderError {
    /// Negative ticks cannot be rendered on the timeline.
    #[error("cannot render negative tick {0}")]
    NegativeTick(i64),

    /// Dimensions overflowed or exceeded the safe memory cap.
    #[error("frame size {width}x{height} exceeds max allocation cap of {max_bytes} bytes")]
    FrameTooLarge {
        width: u32,
        height: u32,
        max_bytes: usize,
    },

    /// The project model failed invariant validation before rendering.
    #[error("invalid project for render: {0}")]
    InvalidProject(String),
}

/// CPU RGBA8 rendered frame produced by the shared render path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameBuffer {
    pub width: u32,
    pub height: u32,
    pub tick: Tick,
    pub layer_count: usize,
    pub pixels: Vec<u8>,
}

impl FrameBuffer {
    /// Returns the total byte size of the RGBA8 pixel buffer.
    #[must_use]
    pub fn byte_len(&self) -> usize {
        self.pixels.len()
    }

    /// Computes a deterministic 64-bit FNV-1a checksum over pixel bytes.
    #[must_use]
    pub fn checksum_fnv1a(&self) -> u64 {
        const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
        const PRIME: u64 = 0x0100_0000_01b3;
        self.pixels.iter().fold(OFFSET, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(PRIME)
        })
    }
}

/// Renders an empty timeline frame (opaque black RGBA8) for the given project and tick.
///
/// # Errors
/// Returns [`RenderError`] if the tick is negative, the project fails validation,
/// or the requested buffer exceeds [`MAX_FRAME_BYTES`].
pub fn render_empty_frame(project: &Project, tick: Tick) -> Result<FrameBuffer, RenderError> {
    if tick.is_negative() {
        return Err(RenderError::NegativeTick(tick.raw()));
    }
    project
        .validate()
        .map_err(|err| RenderError::InvalidProject(err.to_string()))?;

    let byte_count = checked_rgba_byte_count(project.width, project.height)?;
    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(byte_count)
        .map_err(|_| RenderError::FrameTooLarge {
            width: project.width,
            height: project.height,
            max_bytes: MAX_FRAME_BYTES,
        })?;

    for _ in 0..(byte_count / RGBA_BYTES_PER_PIXEL) {
        pixels.extend_from_slice(&[0, 0, 0, 255]);
    }

    Ok(FrameBuffer {
        width: project.width,
        height: project.height,
        tick,
        layer_count: 0,
        pixels,
    })
}

fn checked_rgba_byte_count(width: u32, height: u32) -> Result<usize, RenderError> {
    let pixels = usize::try_from(width)
        .ok()
        .and_then(|w| usize::try_from(height).ok().and_then(|h| w.checked_mul(h)))
        .and_then(|count| count.checked_mul(RGBA_BYTES_PER_PIXEL))
        .ok_or(RenderError::FrameTooLarge {
            width,
            height,
            max_bytes: MAX_FRAME_BYTES,
        })?;
    if pixels > MAX_FRAME_BYTES {
        return Err(RenderError::FrameTooLarge {
            width,
            height,
            max_bytes: MAX_FRAME_BYTES,
        });
    }
    Ok(pixels)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use kiri_core::{FrameRate, ProjectId};

    fn make_project(width: u32, height: u32) -> Project {
        Project::new(
            ProjectId::parse("proj-render").unwrap(),
            "Render Test",
            width,
            height,
            FrameRate::FPS_30,
        )
        .unwrap()
    }

    #[test]
    fn renders_opaque_black_frame_and_deterministic_checksum() {
        let project = make_project(4, 2);
        let frame = render_empty_frame(&project, Tick::from_raw(0)).unwrap();

        assert_eq!(frame.width, 4);
        assert_eq!(frame.height, 2);
        assert_eq!(frame.layer_count, 0);
        assert_eq!(frame.byte_len(), 32);
        assert_eq!(&frame.pixels[0..4], &[0, 0, 0, 255]);

        let frame_again = render_empty_frame(&project, Tick::from_raw(0)).unwrap();
        assert_eq!(frame.checksum_fnv1a(), frame_again.checksum_fnv1a());
    }

    #[test]
    fn rejects_negative_tick_and_oversized_frame() {
        let small = make_project(16, 16);
        assert!(matches!(
            render_empty_frame(&small, Tick::from_raw(-1)),
            Err(RenderError::NegativeTick(-1))
        ));

        let huge = make_project(16_384, 16_384);
        assert!(matches!(
            render_empty_frame(&huge, Tick::ZERO),
            Err(RenderError::FrameTooLarge { .. })
        ));
    }
}
