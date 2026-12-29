//! Stable exit codes for `kiri-cli`.

use kiri_engine::ErrorCode;

/// All commands succeeded.
pub const EXIT_OK: i32 = 0;
/// Invalid CLI syntax, invalid JSON, or parameter/domain validation error.
pub const EXIT_INVALID_INPUT: i32 = 2;
/// Command ID is not registered.
pub const EXIT_UNKNOWN_COMMAND: i32 = 3;
/// Missing project or filesystem I/O failure.
pub const EXIT_IO_OR_NOT_FOUND: i32 = 4;
/// Render or unexpected internal error.
pub const EXIT_RUNTIME_ERROR: i32 = 5;

/// Maps an engine [`ErrorCode`] to a meaningful process exit code.
#[must_use]
pub const fn exit_code_for(code: ErrorCode) -> i32 {
    match code {
        ErrorCode::InvalidParams | ErrorCode::ValidationError => EXIT_INVALID_INPUT,
        ErrorCode::UnknownCommand => EXIT_UNKNOWN_COMMAND,
        ErrorCode::ProjectNotFound | ErrorCode::IoError => EXIT_IO_OR_NOT_FOUND,
        ErrorCode::RenderError | ErrorCode::MediaError | ErrorCode::InternalError => {
            EXIT_RUNTIME_ERROR
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_every_error_code_to_non_zero_exit_code() {
        assert_eq!(exit_code_for(ErrorCode::InvalidParams), EXIT_INVALID_INPUT);
        assert_eq!(
            exit_code_for(ErrorCode::ValidationError),
            EXIT_INVALID_INPUT
        );
        assert_eq!(
            exit_code_for(ErrorCode::UnknownCommand),
            EXIT_UNKNOWN_COMMAND
        );
        assert_eq!(
            exit_code_for(ErrorCode::ProjectNotFound),
            EXIT_IO_OR_NOT_FOUND
        );
        assert_eq!(exit_code_for(ErrorCode::IoError), EXIT_IO_OR_NOT_FOUND);
        assert_eq!(exit_code_for(ErrorCode::RenderError), EXIT_RUNTIME_ERROR);
        assert_eq!(exit_code_for(ErrorCode::MediaError), EXIT_RUNTIME_ERROR);
        assert_eq!(exit_code_for(ErrorCode::InternalError), EXIT_RUNTIME_ERROR);
    }
}
