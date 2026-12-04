use crate::protocol::Region;
use crate::transport::TransportError;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Transport(#[from] TransportError),
    #[error("the keyboard did not answer")]
    Timeout,
    #[error("the keyboard does not know this command")]
    UnknownCommand,
    #[error("the keyboard refused a value")]
    BadArgument,
    #[error("unexpected status {0}")]
    UnexpectedStatus(u8),
    #[error("keyboard not supported: {0}")]
    Unsupported(&'static str),
    #[error("the {0:?} region does not match what was sent")]
    VerifyMismatch(Region),
    #[error(transparent)]
    Rule(#[from] RuleError),
}

/// A change refused before anything is sent to the keyboard.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RuleError {
    #[error("at least one key must be Fn")]
    NoFnKey,
    #[error("key code {0:#06x} is not allowed here")]
    KeycodeNotAllowed(u16),
    #[error("unknown key \"{0}\"")]
    UnknownKey(String),
    #[error("layer {0} does not exist")]
    UnknownLayer(usize),
    #[error("this position is the Fn key and cannot change on this layer")]
    FnPositionLocked,
    #[error("this position has no real key")]
    NotARealKey,
    #[error("reserved byte changed")]
    ReservedByte,
    #[error("{0} is out of range")]
    OutOfRange(&'static str),
    #[error("macro {0} does not exist")]
    UnknownMacro(usize),
    #[error("macro {macro_index}: key {key:#04x} cannot be used in a macro")]
    MacroKey { macro_index: usize, key: u8 },
    #[error("macro {0} holds more than 8 keys at once")]
    MacroTooManyHeld(usize),
    #[error("macro {0} needs firmware 2")]
    MacroNeedsV2(usize),
    #[error("macro {0} has a repeat mode that is wrong or not the first step")]
    MacroRepeat(usize),
    #[error("macros use {used} of {max} bytes")]
    MacrosTooLarge { used: usize, max: usize },
    #[error("the macros in the keyboard cannot be understood")]
    MacrosUnreadable,
    #[error("file too large")]
    FileTooLarge,
    #[error("invalid file: {0}")]
    InvalidFile(String),
    #[error("file format {0} is not supported")]
    UnknownFormat(u64),
    #[error("this file is for another keyboard")]
    OtherKeyboard,
}

impl Error {
    /// Stable code that the screens translate.
    pub fn code(&self) -> &'static str {
        match self {
            Error::Transport(TransportError::Disconnected) => "disconnected",
            Error::Transport(TransportError::Io(_)) => "usb_error",
            Error::Timeout => "timeout",
            Error::UnknownCommand => "unknown_command",
            Error::BadArgument => "bad_argument",
            Error::UnexpectedStatus(_) => "unexpected_status",
            Error::Unsupported(_) => "unsupported",
            Error::VerifyMismatch(_) => "verify_mismatch",
            Error::Rule(r) => r.code(),
        }
    }
}

impl RuleError {
    pub fn code(&self) -> &'static str {
        match self {
            RuleError::NoFnKey => "no_fn_key",
            RuleError::KeycodeNotAllowed(_) => "keycode_not_allowed",
            RuleError::UnknownKey(_) => "unknown_key",
            RuleError::UnknownLayer(_) => "unknown_layer",
            RuleError::FnPositionLocked => "fn_position_locked",
            RuleError::NotARealKey => "not_a_real_key",
            RuleError::ReservedByte => "reserved_byte",
            RuleError::OutOfRange(_) => "out_of_range",
            RuleError::UnknownMacro(_) => "unknown_macro",
            RuleError::MacroKey { .. } => "macro_key",
            RuleError::MacroTooManyHeld(_) => "macro_too_many_held",
            RuleError::MacroNeedsV2(_) => "macro_needs_v2",
            RuleError::MacroRepeat(_) => "macro_repeat",
            RuleError::MacrosTooLarge { .. } => "macros_too_large",
            RuleError::MacrosUnreadable => "macros_unreadable",
            RuleError::FileTooLarge => "file_too_large",
            RuleError::InvalidFile(_) => "invalid_file",
            RuleError::UnknownFormat(_) => "unknown_format",
            RuleError::OtherKeyboard => "other_keyboard",
        }
    }
}
