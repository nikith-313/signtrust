use sqlx::PgPool;
use uuid::Uuid;
use chrono::{DateTime, Utc};
use crate::DbResult;

pub struct Document {
    pub id: Uuid,
    pub company_id: Uuid,
    pub title: String,
    pub description: Option<String>,
    pub file_hash: String,
    pub file_path: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

pub async fn create(
    pool: &PgPool,
    id: Uuid,
    company_id: Uuid,
    created_by: Uuid,
    title: &str,
    description: Option<&str>,
    file_path: &str,
    file_hash: &str,
) -> DbResult<Document> {
    let doc = sqlx::query_as!(
        Document,
        "INSERT INTO documents
            (id, company_id, created_by, title, description, file_path, file_hash)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         RETURNING id, company_id, title, description,
                   file_hash, file_path, status, created_at",
        id, company_id, created_by, title, description, file_path, file_hash,
    )
    .fetch_one(pool)
    .await?;

    Ok(doc)
}

pub async fn find_by_id(
    pool: &PgPool,
    id: Uuid,
) -> DbResult<Option<Document>> {
    let doc = sqlx::query_as!(
        Document,
        "SELECT id, company_id, title, description,
                file_hash, file_path, status, created_at
         FROM documents WHERE id = $1",
        id,
    )
    .fetch_optional(pool)
    .await?;

    Ok(doc)
}

pub async fn list_for_member(
    pool: &PgPool,
    user_id: Uuid,
) -> DbResult<Vec<Document>> {
    let docs = sqlx::query_as!(
        Document,
        "SELECT DISTINCT d.id, d.company_id, d.title, d.description,
                d.file_hash, d.file_path, d.status, d.created_at
         FROM documents d
         JOIN document_organizations do2 ON d.id = do2.document_id
         JOIN user_organizations uo ON do2.org_id = uo.org_id
         WHERE uo.user_id = $1
         ORDER BY d.created_at DESC",
        user_id,
    )
    .fetch_all(pool)
    .await?;

    Ok(docs)
}

pub async fn assign_to_org(
    pool: &PgPool,
    document_id: Uuid,
    org_id: Uuid,
    deadline: Option<DateTime<Utc>>,
) -> DbResult<()> {
    sqlx::query!(
        "INSERT INTO document_organizations (document_id, org_id, deadline)
         VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
        document_id, org_id, deadline,
    )
    .execute(pool)
    .await?;

    Ok(())
}