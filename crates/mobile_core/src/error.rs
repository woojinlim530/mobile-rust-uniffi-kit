use thiserror::Error;

#[derive(Debug, Error, uniffi::Error)]
pub enum MobileCoreError {
    #[error("Invalid input: {reason}")]
    InvalidInput { reason: String },

    #[error("Cryptographic operation failed: {reason}")]
    CryptoFailure { reason: String },

    #[error("Serialization error: {reason}")]
    SerializationError { reason: String },

    #[error("Sync conflict could not be resolved: {reason}")]
    ConflictError { reason: String },

    #[error("Internal engine state error: {reason}")]
    InternalState { reason: String },
}
