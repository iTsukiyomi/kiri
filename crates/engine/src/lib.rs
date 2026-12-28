//! Headless API for Kiri.
//!
//! Both the native UI (`kiri-ui`) and command-line tool (`kiri-cli`) interact
//! with projects exclusively through [`Engine`].

pub mod commands;
pub mod engine;
pub mod error;
pub mod storage;

pub use engine::{APP_LICENSE, APP_NAME, APP_VERSION, AppInfo, Engine, FrameRenderSummary};
pub use error::EngineError;
pub use kiri_core::{
    BatchResponse, BatchStep, BatchStepResult, CommandDescriptor, CommandError, CommandResponse,
    ErrorCode, FrameRate, ProjectSummary, Tick,
};
pub use storage::{MAX_PROJECT_FILE_BYTES, read_capped_bytes};
