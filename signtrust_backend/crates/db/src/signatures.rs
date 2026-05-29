use sqlx::PgPool;
use uuid::Uuid;
use chrono::{DateTime, Utc};
use crate::DbResult;

pub struct SignatureRecord {
    pub id: Uuid,
    pub document_id: Uuid,
    pub signer_id: Uuid,
    pub signature_bytes: String,
    pub signed_at: DateTime<Utc>,
}

pub struct SignatureWithKey {
    pub id: Uuid,
    pub signer_id: Uuid,
    pub signature_bytes: String,
    pub signed_at: DateTime<Utc>,
    pub public_key: Option<String>,
}

pub async fn find_existing(
    pool: &PgPool,
    document_id: Uuid,
    signer_id: Uuid,
) -> DbResult<Option<SignatureRecord>> {
    let sig = sqlx::query_as!(
        SignatureRecord,
        "SELECT id, document_id, signer_id, signature_bytes, signed_at
         FROM signatures
         WHERE document_id = $1 AND signer_id = $2",
        document_id, signer_id,
    )
    .fetch_optional(pool)
    .await?;

    Ok(sig)
}

pub async fn create(
    pool: &PgPool,
    id: Uuid,
    document_id: Uuid,
    signer_id: Uuid,
    signature_bytes: &str,
) -> DbResult<SignatureRecord> {
    let sig = sqlx::query_as!(
        SignatureRecord,
        "INSERT INTO signatures (id, document_id, signer_id, signature_bytes)
         VALUES ($1, $2, $3, $4)
         RETURNING id, document_id, signer_id, signature_bytes, signed_at",
        id, document_id, signer_id, signature_bytes,
    )
    .fetch_one(pool)
    .await?;

    Ok(sig)
}

pub async fn get_with_keys(
    pool: &PgPool,
    document_id: Uuid,
) -> DbResult<Vec<SignatureWithKey>> {
    let sigs = sqlx::query_as!(
        SignatureWithKey,
        "SELECT s.id, s.signer_id, s.signature_bytes, s.signed_at, u.public_key
         FROM signatures s
         JOIN users u ON s.signer_id = u.id
         WHERE s.document_id = $1",
        document_id,
    )
    .fetch_all(pool)
    .await?;

    Ok(sigs)
}

pub async fn log_action(
    pool: &PgPool,
    company_id: Uuid,
    user_id: Uuid,
    document_id: Uuid,
    action: &str,
    meta: &str,
) -> DbResult<()> {
    sqlx::query!(
        "INSERT INTO audit_logs (company_id, user_id, document_id, action, meta)
         VALUES ($1, $2, $3, $4, $5)",
        company_id, user_id, document_id, action, meta,
    )
    .execute(pool)
    .await?;

    Ok(())
}