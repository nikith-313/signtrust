use sqlx::PgPool;
use uuid::Uuid;
use crate::{DbResult, DbError};

pub struct Company {
    pub id: Uuid,
    pub name: String,
    pub domain: String,
    pub plan: String,
    pub status: String,
}

pub async fn create(
    pool: &PgPool,
    id: Uuid,
    name: &str,
    domain: &str,
) -> DbResult<Company> {
    let company = sqlx::query_as!(
        Company,
        "INSERT INTO companies (id, name, domain)
         VALUES ($1, $2, $3)
         RETURNING id, name, domain, plan, status",
        id, name, domain,
    )
    .fetch_one(pool)
    .await
    .map_err(|e| match e {
        sqlx::Error::Database(ref db_err) if db_err.constraint().is_some() => DbError::Duplicate,
        _ => DbError::Sqlx(e),
    })?;

    Ok(company)
}

pub async fn find_by_id(pool: &PgPool, id: Uuid) -> DbResult<Company> {
    sqlx::query_as!(
        Company,
        "SELECT id, name, domain, plan, status FROM companies WHERE id = $1",
        id,
    )
    .fetch_optional(pool)
    .await?
    .ok_or(DbError::NotFound)
}