use sqlx::PgPool;
use uuid::Uuid;
use chrono::{DateTime, Utc};
use crate::{DbResult, DbError};

pub struct Organization {
    pub id: Uuid,
    pub company_id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub async fn create(
    pool: &PgPool,
    id: Uuid,
    company_id: Uuid,
    name: &str,
    description: Option<&str>,
    created_by: Uuid,
) -> DbResult<Organization> {
    let org = sqlx::query_as!(
        Organization,
        "INSERT INTO organizations (id, company_id, name, description, created_by)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id, company_id, name, description, created_at",
        id, company_id, name, description, created_by,
    )
    .fetch_one(pool)
    .await
    .map_err(|e| match e {
        sqlx::Error::Database(ref db_err) if db_err.constraint().is_some() => DbError::Duplicate,
        _ => DbError::Sqlx(e),
    })?;

    Ok(org)
}

pub async fn list_by_company(
    pool: &PgPool,
    company_id: Uuid,
) -> DbResult<Vec<Organization>> {
    let orgs = sqlx::query_as!(
        Organization,
        "SELECT id, company_id, name, description, created_at
         FROM organizations WHERE company_id = $1
         ORDER BY created_at DESC",
        company_id,
    )
    .fetch_all(pool)
    .await?;

    Ok(orgs)
}

pub async fn get_members(
    pool: &PgPool,
    org_id: Uuid,
) -> DbResult<Vec<Uuid>> {
    let members = sqlx::query!(
        "SELECT user_id FROM user_organizations WHERE org_id = $1",
        org_id,
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|r| r.user_id)
    .collect();

    Ok(members)
}

pub async fn add_member(
    pool: &PgPool,
    user_id: Uuid,
    org_id: Uuid,
) -> DbResult<()> {
    sqlx::query!(
        "INSERT INTO user_organizations (user_id, org_id) VALUES ($1, $2)",
        user_id, org_id,
    )
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn add_admin(
    pool: &PgPool,
    user_id: Uuid,
    org_id: Uuid,
) -> DbResult<()> {
    sqlx::query!(
        "INSERT INTO admin_organizations (user_id, org_id) VALUES ($1, $2)",
        user_id, org_id,
    )
    .execute(pool)
    .await?;

    Ok(())
}