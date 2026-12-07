use std::fmt;

/// Everything that can go wrong in the service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceError {
    Parse(String),
    Invalid(String),
    UnknownSku(String),
    UnknownOrder(u64),
    InsufficientStock { sku: String, wanted: u32, available: u32 },
    OrderClosed(u64),
}

impl fmt::Display for ServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ServiceError::Parse(msg) => write!(f, "parse error: {msg}"),
            ServiceError::Invalid(msg) => write!(f, "invalid: {msg}"),
            ServiceError::UnknownSku(sku) => write!(f, "unknown sku {sku}"),
            ServiceError::UnknownOrder(id) => write!(f, "unknown order {id}"),
            ServiceError::InsufficientStock { sku, wanted, available } => {
                write!(f, "insufficient stock for {sku}: wanted {wanted}, have {available}")
            }
            ServiceError::OrderClosed(id) => write!(f, "order {id} is closed"),
        }
    }
}

impl std::error::Error for ServiceError {}

/// Result alias used across the crate.
pub type ServiceResult<T> = Result<T, ServiceError>;

/// Builds a parse error with a field name for context.
pub fn parse_error(field: &str, raw: &str) -> ServiceError {
    ServiceError::Parse(format!("bad {field}: {raw:?}"))
}

/// Builds a validation error.
pub fn invalid(reason: &str) -> ServiceError {
    ServiceError::Invalid(reason.to_string())
}
