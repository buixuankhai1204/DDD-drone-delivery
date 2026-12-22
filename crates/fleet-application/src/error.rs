use fleet_domain::{DomainError, DroneId, RepositoryError};

#[derive(Debug, thiserror::Error)]
pub enum ApplicationError {
    #[error(transparent)]
    Domain(#[from] DomainError),

    #[error("drone {0} not found")]
    DroneNotFound(DroneId),

    #[error("the drone was modified concurrently, retry")]
    ConcurrentModification,

    #[error("internal error: {0}")]
    Internal(String),
}

impl From<RepositoryError> for ApplicationError {
    fn from(error: RepositoryError) -> Self {
        match error {
            RepositoryError::Conflict => Self::ConcurrentModification,
            RepositoryError::Storage(reason) => Self::Internal(reason),
        }
    }
}
