pub mod companies;
pub mod users;
pub mod organizations;
pub mod documents;
pub mod signatures;
pub mod signing_requests;

pub use sqlx::PgPool;

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("Database error: {0}")]
    Sqlx(#[from] sqlx::Error),

    #[error("Record not found")]
    NotFound,

    #[error("Duplicate record")]
    Duplicate,
}

pub type DbResult<T> = Result<T, DbError>;