use axum::{extract::Extension, extract::State, http::StatusCode, Json};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use uuid::Uuid;

use crate::middleware::{require_role, AuthUser};
use crate::models::{ErrorResponse, SignatureResponse, SubmitSignatureRequest, VerifyResponse};
use crate::AppState;

pub async fn submit_signature(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
    axum::extract::Path(document_id): axum::extract::Path<String>,
    Json(body): Json<SubmitSignatureRequest>,
) -> Result<(StatusCode, Json<SignatureResponse>), (StatusCode, Json<ErrorResponse>)> {
    let user_id = Uuid::parse_str(&auth_user.user_id).map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Invalid user id".to_string(),
            }),
        )
    })?;
    let doc_id = Uuid::parse_str(&document_id).map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Invalid document id".to_string(),
            }),
        )
    })?;
    let company_id = Uuid::parse_str(&auth_user.company_id).map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Invalid company id".to_string(),
            }),
        )
    })?;

    // B9 — caller must actually be entitled to sign this document.
    // Either there's a signing_request for them, or they belong to an
    // organization the document was assigned to. Document must also be
    // in the caller's tenant.
    let entitlement = sqlx::query!(
        r#"
        SELECT
            EXISTS(
                SELECT 1 FROM documents
                WHERE id = $1 AND company_id = $3
            ) AS "doc_in_company!",
            (
                SELECT deadline FROM signing_requests
                WHERE document_id = $1 AND requested_for = $2
                LIMIT 1
            ) AS request_deadline,
            EXISTS(
                SELECT 1 FROM signing_requests
                WHERE document_id = $1 AND requested_for = $2
            ) AS "has_request!",
            EXISTS(
                SELECT 1
                FROM document_organizations dorg
                JOIN user_organizations uorg ON uorg.org_id = dorg.org_id
                WHERE dorg.document_id = $1 AND uorg.user_id = $2
            ) AS "has_org_access!"
        "#,
        doc_id,
        user_id,
        company_id,
    )
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("submit_signature: entitlement check failed: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "Database error".to_string(),
            }),
        )
    })?;

    if !entitlement.doc_in_company {
        return Err((
            StatusCode::NOT_FOUND,
            Json(ErrorResponse {
                error: "Document not found".to_string(),
            }),
        ));
    }
    if !entitlement.has_request && !entitlement.has_org_access {
        return Err((
            StatusCode::FORBIDDEN,
            Json(ErrorResponse {
                error: "You are not assigned to sign this document".to_string(),
            }),
        ));
    }

    // B21 — refuse signing past the request deadline
    if let Some(deadline) = entitlement.request_deadline {
        if deadline < chrono::Utc::now() {
            return Err((
                StatusCode::GONE,
                Json(ErrorResponse {
                    error: "Signing deadline has passed".to_string(),
                }),
            ));
        }
    }

    // already signed? return existing record cleanly
    let existing = sqlx::query!(
        "SELECT id, signed_at FROM signatures
         WHERE document_id = $1 AND signer_id = $2",
        doc_id,
        user_id,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("submit_signature: lookup failed: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "Database error".to_string(),
            }),
        )
    })?;

    if let Some(sig) = existing {
        // ensure signing request is marked even if signature already existed
        sqlx::query!(
            "UPDATE signing_requests SET status = 'signed'
         WHERE document_id = $1 AND requested_for = $2",
            doc_id,
            user_id,
        )
        .execute(&state.db)
        .await
        .ok();

        return Ok((
            StatusCode::OK,
            Json(SignatureResponse {
                id: sig.id.to_string(),
                document_id: document_id.clone(),
                signer_id: auth_user.user_id.clone(),
                signed_at: sig.signed_at,
                already_signed: true,
            }),
        ));
    }

    // B2 — store public key per-signature inside the same transaction so it
    // can never be overwritten by a later re-sign with a new key pair.
    // Also keep users.public_key in sync as the "current" key for convenience.
    let mut tx = state.db.begin().await.map_err(|e| {
        tracing::error!("submit_signature: begin tx failed: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "Failed to start transaction".to_string(),
            }),
        )
    })?;

    let sig_id = Uuid::new_v4();
    let sig = sqlx::query!(
        "INSERT INTO signatures (id, document_id, signer_id, signature_bytes, public_key)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id, signed_at",
        sig_id,
        doc_id,
        user_id,
        body.signature_bytes,
        body.public_key,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!("submit_signature: insert signature failed: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "Failed to save signature".to_string(),
            }),
        )
    })?;

    sqlx::query!(
        "UPDATE users SET public_key = $1 WHERE id = $2",
        body.public_key,
        user_id,
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!("submit_signature: update users.public_key failed: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "Failed to store public key".to_string(),
            }),
        )
    })?;

    sqlx::query!(
        "UPDATE signing_requests SET status = 'signed'
         WHERE document_id = $1 AND requested_for = $2",
        doc_id,
        user_id,
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!("submit_signature: update signing_request failed: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "Failed to update signing request".to_string(),
            }),
        )
    })?;

    sqlx::query!(
        "INSERT INTO audit_logs (company_id, user_id, document_id, action, meta)
         VALUES ($1, $2, $3, 'document_signed', 'signed via Ed25519')",
        company_id,
        user_id,
        doc_id,
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!("submit_signature: audit insert failed: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "Failed to write audit log".to_string(),
            }),
        )
    })?;

    tx.commit().await.map_err(|e| {
        tracing::error!("submit_signature: commit failed: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "Failed to commit transaction".to_string(),
            }),
        )
    })?;

    // B1 — duplicate post-commit audit_logs insert removed.

    Ok((
        StatusCode::CREATED,
        Json(SignatureResponse {
            id: sig.id.to_string(),
            document_id,
            signer_id: auth_user.user_id,
            signed_at: sig.signed_at,
            already_signed: false,
        }),
    ))
}

pub async fn verify_signature(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
    axum::extract::Path(document_id): axum::extract::Path<String>,
) -> Result<(StatusCode, Json<Vec<VerifyResponse>>), (StatusCode, Json<ErrorResponse>)> {
    require_role(&auth_user, &["admin", "top_admin"])?;

    let doc_id = Uuid::parse_str(&document_id).map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Invalid document id".to_string(),
            }),
        )
    })?;
    let company_id = Uuid::parse_str(&auth_user.company_id).map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Invalid company id".to_string(),
            }),
        )
    })?;

    // B8 — ensure document is in caller's tenant
    let doc = sqlx::query!(
        "SELECT file_hash FROM documents WHERE id = $1 AND company_id = $2",
        doc_id,
        company_id,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("verify_signature: doc lookup failed: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "Database error".to_string(),
            }),
        )
    })?
    .ok_or((
        StatusCode::NOT_FOUND,
        Json(ErrorResponse {
            error: "Document not found".to_string(),
        }),
    ))?;

    // B2 — read the per-signature public key, not the user's current one.
    let signatures = sqlx::query!(
        "SELECT id, signer_id, signature_bytes, signed_at, public_key
         FROM signatures
         WHERE document_id = $1",
        doc_id,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("verify_signature: fetch failed: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "Failed to fetch signatures".to_string(),
            }),
        )
    })?;

    let mut results = Vec::new();

    for sig in signatures {
        // B6 — surface a precise reason instead of a silent false.
        let (is_valid, reason) = verify_one(&sig.public_key, &sig.signature_bytes, &doc.file_hash);

        results.push(VerifyResponse {
            document_id: document_id.clone(),
            signer_id: sig.signer_id.to_string(),
            is_valid,
            signed_at: sig.signed_at,
            message: if is_valid {
                "Signature is valid".to_string()
            } else {
                format!("Signature could not be verified: {}", reason)
            },
            reason: reason.to_string(),
        });
    }

    Ok((StatusCode::OK, Json(results)))
}

/// Returns (is_valid, machine_reason).
fn verify_one(
    public_key_b64: &str,
    signature_b64: &str,
    doc_hash_hex: &str,
) -> (bool, &'static str) {
    let pk_bytes = match BASE64.decode(public_key_b64) {
        Ok(b) if b.len() == 32 => b,
        _ => return (false, "malformed_public_key"),
    };
    let sig_bytes = match BASE64.decode(signature_b64) {
        Ok(b) if b.len() == 64 => b,
        _ => return (false, "malformed_signature"),
    };
    let doc_hash_bytes = match hex::decode(doc_hash_hex) {
        Ok(b) => b,
        Err(_) => return (false, "malformed_document_hash"),
    };

    let pk_array: [u8; 32] = match pk_bytes.try_into() {
        Ok(a) => a,
        Err(_) => return (false, "malformed_public_key"),
    };
    let sig_array: [u8; 64] = match sig_bytes.try_into() {
        Ok(a) => a,
        Err(_) => return (false, "malformed_signature"),
    };

    let verifying_key = match VerifyingKey::from_bytes(&pk_array) {
        Ok(k) => k,
        Err(_) => return (false, "malformed_public_key"),
    };
    let signature = Signature::from_bytes(&sig_array);
    if verifying_key.verify(&doc_hash_bytes, &signature).is_ok() {
        (true, "valid")
    } else {
        (false, "verification_failed")
    }
}
