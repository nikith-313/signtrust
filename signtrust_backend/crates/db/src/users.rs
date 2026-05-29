use sqlx::PgPool;
use uuid::Uuid;
use crate::{DbResult, DbError};

pub struct User {
    pub id: Uuid,
    pub company_id: Uuid,
    pub email: String,
    pub full_name: String,
    pub password_hash: String,
    pub role: String,
    pub public_key: Option<String>,
}

pub async fn create(
    pool: &PgPool,
    id: Uuid,
    company_id: Uuid,
    email: &str,
    full_name: &str,
    password_hash: &str,
    role: &str,
) -> DbResult<User> {
    let user = sqlx::query_as!(
        User,
        "INSERT INTO users (id, company_id, email, full_name, password_hash, role)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id, company_id, email, full_name, password_hash, role, public_key",
        id, company_id, email, full_name, password_hash, role,
    )
    .fetch_one(pool)
    .await
    .map_err(|e| match e {
        sqlx::Error::Database(ref db_err) if db_err.constraint().is_some() => DbError::Duplicate,
        _ => DbError::Sqlx(e),
    })?;

    Ok(user)
}

pub async fn find_by_email(pool: &PgPool, email: &str) -> DbResult<User> {
    sqlx::query_as!(
        User,
        "SELECT id, company_id, email, full_name, password_hash, role, public_key
         FROM users WHERE email = $1",
        email,
    )
    .fetch_optional(pool)
    .await?
    .ok_or(DbError::NotFound)
}

pub async fn find_by_id(pool: &PgPool, id: Uuid) -> DbResult<User> {
    sqlx::query_as!(
        User,
        "SELECT id, company_id, email, full_name, password_hash, role, public_key
         FROM users WHERE id = $1",
        id,
    )
    .fetch_optional(pool)
    .await?
    .ok_or(DbError::NotFound)
}

pub async fn update_public_key(
    pool: &PgPool,
    user_id: Uuid,
    public_key: &str,
) -> DbResult<()> {
    sqlx::query!(
        "UPDATE users SET public_key = $1 WHERE id = $2",
        public_key, user_id,
    )
    .execute(pool)
    .await?;

    Ok(())
}
pub async fn deactivate(
    pool: &PgPool,
    user_id: Uuid,
    company_id: Uuid,
) -> DbResult<()> {
    sqlx::query!(
        "UPDATE users SET status = 'deactivated'
         WHERE id = $1 AND company_id = $2",
        user_id, company_id,
    )
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn find_active_by_email(pool: &PgPool, email: &str) -> DbResult<User> {
    sqlx::query_as!(
        User,
        "SELECT id, company_id, email, full_name, password_hash, role, public_key
         FROM users WHERE email = $1 AND status = 'active'",
        email,
    )
    .fetch_optional(pool)
    .await?
    .ok_or(DbError::NotFound)
}