use sqlx::PgPool;
use uuid::Uuid;
use chrono::{DateTime, Utc};
use crate::DbResult;

pub struct SigningRequest {
    pub id: Uuid,
    pub document_id: Uuid,
    pub requested_for: Uuid,
    pub requested_by: Uuid,
    pub org_id: Option<Uuid>,
    pub status: String,
    pub deadline: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

pub struct SigningRequestWithDoc {
    pub id: Uuid,
    pub document_id: Uuid,
    pub title: String,
    pub file_hash: String,
    pub status: String,
    pub deadline: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

pub async fn create(
    pool: &PgPool,
    id: Uuid,
    document_id: Uuid,
    requested_for: Uuid,
    requested_by: Uuid,
    org_id: Option<Uuid>,
    deadline: Option<DateTime<Utc>>,
) -> DbResult<Option<SigningRequest>> {
    let req = sqlx::query_as!(
        SigningRequest,
        "INSERT INTO signing_requests
            (id, document_id, requested_for, requested_by, org_id, deadline)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (document_id, requested_for) DO NOTHING
         RETURNING id, document_id, requested_for, requested_by,
                   org_id, status, deadline, created_at",
        id, document_id, requested_for, requested_by, org_id, deadline,
    )
    .fetch_optional(pool)
    .await?;

    Ok(req)
}

pub async fn list_for_user(
    pool: &PgPool,
    user_id: Uuid,
) -> DbResult<Vec<SigningRequestWithDoc>> {
    let requests = sqlx::query_as!(
        SigningRequestWithDoc,
        "SELECT sr.id, sr.status, sr.deadline, sr.created_at,
                d.id as document_id, d.title, d.file_hash
         FROM signing_requests sr
         JOIN documents d ON sr.document_id = d.id
         WHERE sr.requested_for = $1
         ORDER BY sr.created_at DESC",
        user_id,
    )
    .fetch_all(pool)
    .await?;

    Ok(requests)
}

pub async fn mark_signed(
    pool: &PgPool,
    document_id: Uuid,
    user_id: Uuid,
) -> DbResult<()> {
    sqlx::query!(
        "UPDATE signing_requests SET status = 'signed'
         WHERE document_id = $1 AND requested_for = $2",
        document_id, user_id,
    )
    .execute(pool)
    .await?;

    Ok(())
}