//! The error shape sent to the frontend.

use std::fmt::Display;

use serde::Serialize;

/// What the frontend may do about an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorKind {
    /// Input the user can correct; the message is shown as-is.
    Validation,
    /// A name that already exists.
    Conflict,
    /// Delete refused because the item is referenced.
    InUse,
    /// The item is gone, typically because another window or the CLI removed it.
    NotFound,
    /// Anything unexpected.
    Internal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub kind: ErrorKind,
    pub message: String,
}

impl CommandError {
    /// An unexpected failure. The detail is logged and sent with a generic prefix.
    pub fn internal(detail: impl Display) -> CommandError {
        eprintln!("stund: {detail}");
        CommandError {
            kind: ErrorKind::Internal,
            message: format!("Something went wrong: {detail}"),
        }
    }

    pub fn validation(message: impl Into<String>) -> CommandError {
        CommandError {
            kind: ErrorKind::Validation,
            message: message.into(),
        }
    }

    pub fn not_found(message: impl Into<String>) -> CommandError {
        CommandError {
            kind: ErrorKind::NotFound,
            message: message.into(),
        }
    }
}

impl From<stund_core::Error> for CommandError {
    fn from(error: stund_core::Error) -> CommandError {
        use stund_core::Error;
        match error {
            Error::Validation(message) => CommandError::validation(message),
            Error::Conflict(message) => CommandError {
                kind: ErrorKind::Conflict,
                message,
            },
            Error::InUse(message) => CommandError {
                kind: ErrorKind::InUse,
                message,
            },
            Error::NotFound { entity, .. } => {
                CommandError::not_found(format!("That {entity} no longer exists."))
            }
            unexpected @ (Error::Db(_) | Error::Io(_)) => CommandError::internal(unexpected),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_core_error_maps_to_its_kind() {
        use stund_core::Error;
        let cases = [
            (Error::Validation("v".into()), ErrorKind::Validation, "v"),
            (Error::Conflict("c".into()), ErrorKind::Conflict, "c"),
            (Error::InUse("u".into()), ErrorKind::InUse, "u"),
            (
                Error::NotFound {
                    entity: "entry",
                    id: 7,
                },
                ErrorKind::NotFound,
                "That entry no longer exists.",
            ),
        ];
        for (error, kind, message) in cases {
            let converted = CommandError::from(error);
            assert_eq!(converted.kind, kind);
            assert_eq!(converted.message, message);
        }
    }

    #[test]
    fn unexpected_errors_are_internal_and_prefixed() {
        let io = std::io::Error::other("disk on fire");
        let converted = CommandError::from(stund_core::Error::Io(io));
        assert_eq!(converted.kind, ErrorKind::Internal);
        assert_eq!(
            converted.message,
            "Something went wrong: i/o error: disk on fire"
        );

        // A real database error: a directory cannot be opened as a database.
        let dir = tempfile::tempdir().unwrap();
        let error = stund_core::Db::open(dir.path()).unwrap_err();
        assert!(matches!(error, stund_core::Error::Db(_)), "{error:?}");
        let converted = CommandError::from(error);
        assert_eq!(converted.kind, ErrorKind::Internal);
        assert!(
            converted
                .message
                .starts_with("Something went wrong: database error: ")
        );
    }

    #[test]
    fn errors_serialise_with_camel_case_kinds() {
        let json = serde_json::to_value(CommandError {
            kind: ErrorKind::InUse,
            message: "m".into(),
        })
        .unwrap();
        assert_eq!(json, serde_json::json!({ "kind": "inUse", "message": "m" }));
        for (kind, text) in [
            (ErrorKind::Validation, "validation"),
            (ErrorKind::Conflict, "conflict"),
            (ErrorKind::NotFound, "notFound"),
            (ErrorKind::Internal, "internal"),
        ] {
            assert_eq!(serde_json::to_value(kind).unwrap(), text);
        }
    }
}
