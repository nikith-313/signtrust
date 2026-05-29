use axum::{
    extract::State,
    extract::Extension,
    extract::Multipart,
    extract::Query,
    http::StatusCode,
    Json,
};
use chrono;
use sha2::{Sha256, Digest};
use std::path::Path as StdPath;
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

use crate::middleware::{AuthUser, require_role};
use crate::models::{
    DocumentResponse, DocumentDetailResponse, DocumentOrgAssignment, DocumentSignerInfo,
    AssignDocumentRequest,
    ErrorResponse, Pagination, PaginatedResponse,
};
use crate::AppState;

/// B7 — strip directory components and reduce to a safe ASCII subset.
fn sanitize_filename(raw: &str) -> String {
    let base = StdPath::new(raw)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("document.pdf");
    let cleaned: String = base
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '_' })
        .collect();
    let trimmed = cleaned.trim_matches('.').to_string();
    if trimmed.is_empty() { "document.pdf".to_string() } else { trimmed }
}

pub async fn upload_document(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<DocumentResponse>), (StatusCode, Json<ErrorResponse>)> {

    require_role(&auth_user, &["admin", "top_admin"])?;

    let company_id = Uuid::parse_str(&auth_user.company_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid company id".to_string() })
    ))?;
    let user_id = Uuid::parse_str(&auth_user.user_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid user id".to_string() })
    ))?;

    let mut title = String::new();
    let mut description: Option<String> = None;
    let mut file_bytes: Vec<u8> = Vec::new();
    let mut file_name = String::from("document.pdf");

    while let Some(field) = multipart.next_field().await.map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Failed to read upload".to_string() })
    ))? {
        let field_name = field.name().unwrap_or("").to_string();
        match field_name.as_str() {
            "title" => {
                title = field.text().await.map_err(|_| (
                    StatusCode::BAD_REQUEST,
                    Json(ErrorResponse { error: "Failed to read title".to_string() })
                ))?;
            }
            "description" => {
                description = Some(field.text().await.map_err(|_| (
                    StatusCode::BAD_REQUEST,
                    Json(ErrorResponse { error: "Failed to read description".to_string() })
                ))?);
            }
            "file" => {
                if let Some(name) = field.file_name() {
                    file_name = name.to_string();
                }
                file_bytes = field.bytes().await.map_err(|_| (
                    StatusCode::BAD_REQUEST,
                    Json(ErrorResponse { error: "Failed to read file".to_string() })
                ))?.to_vec();
            }
            _ => {}
        }
    }

    if title.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Title is required".to_string() })
        ));
    }
    if file_bytes.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "File is required".to_string() })
        ));
    }

    // B12 — PDF magic bytes check
    if file_bytes.len() < 5 || &file_bytes[..5] != b"%PDF-" {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Only PDF files are accepted".to_string() })
        ));
    }

    // compute SHA-256 hash
    let mut hasher = Sha256::new();
    hasher.update(&file_bytes);
    let file_hash = hex::encode(hasher.finalize());

    // B7 — sanitize the user-supplied filename before joining to a path
    let safe_name = sanitize_filename(&file_name);
    let doc_id = Uuid::new_v4();
    let file_path = format!("uploads/{}-{}", doc_id, safe_name);

    let mut file = tokio::fs::File::create(&file_path).await.map_err(|e| {
        tracing::error!("upload_document: create file failed: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse { error: "Failed to save file".to_string() })
        )
    })?;
    file.write_all(&file_bytes).await.map_err(|e| {
        tracing::error!("upload_document: write file failed: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse { error: "Failed to write file".to_string() })
        )
    })?;

    // save to database
    let doc = sqlx::query!(
        "INSERT INTO documents (id, company_id, created_by, title, description, file_path, file_hash)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         RETURNING id, title, description, file_hash, status, created_at",
        doc_id, company_id, user_id, title, description, file_path, file_hash,
    )
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("upload_document: insert failed: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse { error: "Failed to save document".to_string() })
        )
    })?;

    Ok((
        StatusCode::CREATED,
        Json(DocumentResponse {
            id: doc.id.to_string(),
            title: doc.title,
            description: doc.description,
            file_hash: doc.file_hash,
            status: doc.status,
            created_at: doc.created_at,
            deadline: None,
            signed_count: 0,
            required_count: 0,
        })
    ))
}

pub async fn assign_document(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
    axum::extract::Path(document_id): axum::extract::Path<String>,
    Json(body): Json<AssignDocumentRequest>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<ErrorResponse>)> {

    require_role(&auth_user, &["admin", "top_admin"])?;

    let doc_id = Uuid::parse_str(&document_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid document id".to_string() })
    ))?;
    let company_id = Uuid::parse_str(&auth_user.company_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid company id".to_string() })
    ))?;

    // B8 — ensure the document belongs to the caller's company
    let doc_in_company = sqlx::query_scalar!(
        "SELECT EXISTS(SELECT 1 FROM documents WHERE id = $1 AND company_id = $2)",
        doc_id, company_id,
    )
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("assign_document: doc lookup failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
    })?
    .unwrap_or(false);
    if !doc_in_company {
        return Err((
            StatusCode::NOT_FOUND,
            Json(ErrorResponse { error: "Document not found".to_string() })
        ));
    }

    let deadline = body.deadline.as_ref().and_then(|d| {
        chrono::DateTime::parse_from_rfc3339(d).ok()
            .map(|dt| dt.with_timezone(&chrono::Utc))
    });

    for org_id_str in &body.org_ids {
        let org_id = Uuid::parse_str(org_id_str).map_err(|_| (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: format!("Invalid org id: {}", org_id_str) })
        ))?;

        // B5 — each org must belong to the caller's company
        let org_in_company = sqlx::query_scalar!(
            "SELECT EXISTS(SELECT 1 FROM organizations WHERE id = $1 AND company_id = $2)",
            org_id, company_id,
        )
        .fetch_one(&state.db)
        .await
        .map_err(|e| {
            tracing::error!("assign_document: org lookup failed: {}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
        })?
        .unwrap_or(false);
        if !org_in_company {
            return Err((
                StatusCode::NOT_FOUND,
                Json(ErrorResponse { error: format!("Organization not found: {}", org_id_str) })
            ));
        }

        sqlx::query!(
            "INSERT INTO document_organizations (document_id, org_id, deadline)
             VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
            doc_id, org_id, deadline,
        )
        .execute(&state.db)
        .await
        .map_err(|e| {
            tracing::error!("assign_document: insert failed: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse { error: "Failed to assign document".to_string() })
            )
        })?;
    }

    Ok((
        StatusCode::OK,
        Json(serde_json::json!({
            "message": "Document assigned successfully",
            "document_id": document_id,
            "assigned_to": body.org_ids,
        }))
    ))
}

pub async fn list_my_documents(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
    Query(page): Query<Pagination>,
) -> Result<(StatusCode, Json<PaginatedResponse<DocumentResponse>>), (StatusCode, Json<ErrorResponse>)> {

    let user_id = Uuid::parse_str(&auth_user.user_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid user id".to_string() })
    ))?;

    let (limit, offset) = page.resolved();

    let total = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM (
            SELECT DISTINCT d.id
            FROM documents d
            JOIN document_organizations do2 ON d.id = do2.document_id
            JOIN user_organizations uo ON do2.org_id = uo.org_id
            WHERE uo.user_id = $1
         ) t",
        user_id,
    )
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("list_my_documents: count failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Failed to fetch documents".to_string() }))
    })?
    .unwrap_or(0);

    // Pull document rows along with the earliest deadline across that user's
    // org assignments and aggregate signed/required counts.
    let docs = sqlx::query!(
        r#"
        SELECT
            d.id, d.title, d.description, d.file_hash, d.status, d.created_at,
            (
                SELECT MIN(do2.deadline)
                FROM document_organizations do2
                JOIN user_organizations uo ON do2.org_id = uo.org_id
                WHERE do2.document_id = d.id AND uo.user_id = $1
            ) AS deadline,
            (
                SELECT COUNT(*) FROM signatures s WHERE s.document_id = d.id
            ) AS "signed_count!",
            (
                SELECT COUNT(DISTINCT uo2.user_id)
                FROM document_organizations do3
                JOIN user_organizations uo2 ON do3.org_id = uo2.org_id
                WHERE do3.document_id = d.id
            ) AS "required_count!"
        FROM documents d
        JOIN document_organizations do_link ON d.id = do_link.document_id
        JOIN user_organizations uo ON do_link.org_id = uo.org_id
        WHERE uo.user_id = $1
        GROUP BY d.id
        ORDER BY d.created_at DESC
        LIMIT $2 OFFSET $3
        "#,
        user_id, limit, offset,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("list_my_documents: query failed: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse { error: "Failed to fetch documents".to_string() })
        )
    })?;

    let items = docs.into_iter().map(|d| DocumentResponse {
        id: d.id.to_string(),
        title: d.title,
        description: d.description,
        file_hash: d.file_hash,
        status: d.status,
        created_at: d.created_at,
        deadline: d.deadline,
        signed_count: d.signed_count,
        required_count: d.required_count,
    }).collect();

    Ok((StatusCode::OK, Json(PaginatedResponse { items, total, limit, offset })))
}
/// GET /documents/:id — full document detail (tenant-checked).
pub async fn get_document(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
    axum::extract::Path(document_id): axum::extract::Path<String>,
) -> Result<(StatusCode, Json<DocumentDetailResponse>), (StatusCode, Json<ErrorResponse>)> {
    let doc_id = Uuid::parse_str(&document_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid document id".to_string() })
    ))?;
    let user_id = Uuid::parse_str(&auth_user.user_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid user id".to_string() })
    ))?;
    let company_id = Uuid::parse_str(&auth_user.company_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid company id".to_string() })
    ))?;

    let doc = sqlx::query!(
        r#"SELECT d.id, d.title, d.description, d.file_hash, d.status, d.created_at,
                  d.created_by, u.full_name AS created_by_name
           FROM documents d
           JOIN users u ON u.id = d.created_by
           WHERE d.id = $1 AND d.company_id = $2"#,
        doc_id, company_id,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("get_document: lookup failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
    })?;

    let doc = match doc {
        Some(d) => d,
        None => return Err((StatusCode::NOT_FOUND, Json(ErrorResponse { error: "Document not found".to_string() }))),
    };

    // Caller must be admin/top_admin for the company OR a member of an org the
    // document is assigned to OR have a signing request for it.
    let is_admin = matches!(auth_user.role.as_str(), "admin" | "top_admin");
    if !is_admin {
        let has_access = sqlx::query_scalar!(
            r#"SELECT EXISTS(
                SELECT 1 FROM document_organizations do2
                JOIN user_organizations uo ON do2.org_id = uo.org_id
                WHERE do2.document_id = $1 AND uo.user_id = $2
                UNION
                SELECT 1 FROM signing_requests sr
                WHERE sr.document_id = $1 AND sr.requested_for = $2
            )"#,
            doc_id, user_id,
        )
        .fetch_one(&state.db)
        .await
        .map_err(|e| {
            tracing::error!("get_document: access check failed: {}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
        })?
        .unwrap_or(false);
        if !has_access {
            return Err((StatusCode::FORBIDDEN, Json(ErrorResponse { error: "Not authorized for this document".to_string() })));
        }
    }

    let assignments = sqlx::query!(
        r#"SELECT do2.org_id, o.name AS org_name, do2.deadline, do2.sent_at
           FROM document_organizations do2
           JOIN organizations o ON o.id = do2.org_id
           WHERE do2.document_id = $1
           ORDER BY do2.sent_at"#,
        doc_id,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("get_document: assignments failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
    })?
    .into_iter()
    .map(|r| DocumentOrgAssignment {
        org_id: r.org_id.to_string(),
        org_name: r.org_name,
        deadline: r.deadline,
        sent_at: r.sent_at,
    })
    .collect::<Vec<_>>();

    let signers = sqlx::query!(
        r#"SELECT
              u.id AS user_id, u.full_name, u.email,
              MAX(s.signed_at) AS "signed_at?",
              MIN(do2.deadline) AS deadline
           FROM document_organizations do2
           JOIN user_organizations uo ON do2.org_id = uo.org_id
           JOIN users u ON u.id = uo.user_id
           LEFT JOIN signatures s ON s.document_id = do2.document_id AND s.signer_id = u.id
           WHERE do2.document_id = $1 AND u.status = 'active'
           GROUP BY u.id, u.full_name, u.email
           ORDER BY u.full_name"#,
        doc_id,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("get_document: signers failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
    })?
    .into_iter()
    .map(|r| DocumentSignerInfo {
        user_id: r.user_id.to_string(),
        full_name: r.full_name,
        email: r.email,
        status: if r.signed_at.is_some() { "signed".to_string() } else { "pending".to_string() },
        signed_at: r.signed_at,
        deadline: r.deadline,
    })
    .collect::<Vec<DocumentSignerInfo>>();

    let signed_count = signers.iter().filter(|s| s.status == "signed").count() as i64;
    let required_count = signers.len() as i64;

    Ok((StatusCode::OK, Json(DocumentDetailResponse {
        id: doc.id.to_string(),
        title: doc.title,
        description: doc.description,
        file_hash: doc.file_hash,
        status: doc.status,
        created_at: doc.created_at,
        created_by: doc.created_by.to_string(),
        created_by_name: doc.created_by_name,
        assigned_orgs: assignments,
        signers,
        signed_count,
        required_count,
    })))
}

/// GET /documents/:id/file — stream the original PDF bytes.
pub async fn download_document(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
    axum::extract::Path(document_id): axum::extract::Path<String>,
) -> Result<axum::response::Response, (StatusCode, Json<ErrorResponse>)> {
    use axum::http::header;
    use axum::response::IntoResponse;

    let doc_id = Uuid::parse_str(&document_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid document id".to_string() })
    ))?;
    let user_id = Uuid::parse_str(&auth_user.user_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid user id".to_string() })
    ))?;
    let company_id = Uuid::parse_str(&auth_user.company_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid company id".to_string() })
    ))?;

    let doc = sqlx::query!(
        "SELECT title, file_path FROM documents WHERE id = $1 AND company_id = $2",
        doc_id, company_id,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("download_document: lookup failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
    })?;

    let doc = match doc {
        Some(d) => d,
        None => return Err((StatusCode::NOT_FOUND, Json(ErrorResponse { error: "Document not found".to_string() }))),
    };

    let is_admin = matches!(auth_user.role.as_str(), "admin" | "top_admin");
    if !is_admin {
        let has_access = sqlx::query_scalar!(
            r#"SELECT EXISTS(
                SELECT 1 FROM document_organizations do2
                JOIN user_organizations uo ON do2.org_id = uo.org_id
                WHERE do2.document_id = $1 AND uo.user_id = $2
                UNION
                SELECT 1 FROM signing_requests sr
                WHERE sr.document_id = $1 AND sr.requested_for = $2
            )"#,
            doc_id, user_id,
        )
        .fetch_one(&state.db)
        .await
        .map_err(|e| {
            tracing::error!("download_document: access check failed: {}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
        })?
        .unwrap_or(false);
        if !has_access {
            return Err((StatusCode::FORBIDDEN, Json(ErrorResponse { error: "Not authorized for this document".to_string() })));
        }
    }

    let bytes = tokio::fs::read(&doc.file_path).await.map_err(|e| {
        tracing::error!("download_document: read file failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Failed to read file".to_string() }))
    })?;

    let filename = sanitize_filename(&format!("{}.pdf", doc.title));
    let disposition = format!("inline; filename=\"{}\"", filename);

    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/pdf".to_string()),
            (header::CONTENT_DISPOSITION, disposition),
        ],
        bytes,
    ).into_response())
}
pub async fn list_company_documents(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
    Query(page): Query<crate::models::Pagination>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<ErrorResponse>)> {

    require_role(&auth_user, &["admin", "top_admin"])?;

    let company_id = Uuid::parse_str(&auth_user.company_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid company id".to_string() })
    ))?;

    let (limit, offset) = page.resolved();

    let total: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM documents WHERE company_id = $1",
        company_id,
    )
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("list_company_documents: count failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
    })?
    .unwrap_or(0);

    let docs = sqlx::query!(
        "SELECT d.id, d.title, d.description, d.file_hash, d.status, d.created_at,
                MIN(do2.deadline) as deadline,
                COUNT(DISTINCT s.id) as signed_count,
                COUNT(DISTINCT sr.id) as required_count
         FROM documents d
         LEFT JOIN document_organizations do2 ON d.id = do2.document_id
         LEFT JOIN signing_requests sr ON d.id = sr.document_id
         LEFT JOIN signatures s ON d.id = s.document_id
         WHERE d.company_id = $1
         GROUP BY d.id
         ORDER BY d.created_at DESC
         LIMIT $2 OFFSET $3",
        company_id, limit, offset,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("list_company_documents: query failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Failed to fetch documents".to_string() }))
    })?;

    let items: Vec<serde_json::Value> = docs.into_iter().map(|d| {
        serde_json::json!({
            "id": d.id.to_string(),
            "title": d.title,
            "description": d.description,
            "file_hash": d.file_hash,
            "status": d.status,
            "created_at": d.created_at,
            "deadline": d.deadline,
            "signed_count": d.signed_count.unwrap_or(0),
            "required_count": d.required_count.unwrap_or(0),
        })
    }).collect();

    Ok((StatusCode::OK, Json(serde_json::json!({
        "items": items,
        "total": total,
        "limit": limit,
        "offset": offset,
    }))))
}
