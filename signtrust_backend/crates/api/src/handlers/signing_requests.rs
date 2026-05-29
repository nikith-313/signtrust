use axum::{
    extract::State,
    extract::Extension,
    extract::Query,
    http::StatusCode,
    Json,
};
use chrono;
use uuid::Uuid;

use crate::middleware::{AuthUser, require_role};
use crate::models::{
    CreateSigningRequestRequest, SigningRequestResponse,
    MySigningRequestItem,
    ErrorResponse, Pagination, PaginatedResponse,
};
use crate::AppState;

pub async fn create_signing_request(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
    Json(body): Json<CreateSigningRequestRequest>,
) -> Result<(StatusCode, Json<Vec<SigningRequestResponse>>), (StatusCode, Json<ErrorResponse>)> {

    require_role(&auth_user, &["admin", "top_admin"])?;

    let requester_id = Uuid::parse_str(&auth_user.user_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid user id".to_string() })
    ))?;
    let company_id = Uuid::parse_str(&auth_user.company_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid company id".to_string() })
    ))?;
    let doc_id = Uuid::parse_str(&body.document_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid document id".to_string() })
    ))?;

    // B8 — document must belong to caller's tenant
    let doc_in_company = sqlx::query_scalar!(
        "SELECT EXISTS(SELECT 1 FROM documents WHERE id = $1 AND company_id = $2)",
        doc_id, company_id,
    )
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("create_signing_request: doc lookup failed: {}", e);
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
    let org_id = body.org_id.as_ref().and_then(|o| Uuid::parse_str(o).ok());

    // B5 — if org_id given, verify it belongs to this company
    if let Some(oid) = org_id {
        let org_in_company = sqlx::query_scalar!(
            "SELECT EXISTS(SELECT 1 FROM organizations WHERE id = $1 AND company_id = $2)",
            oid, company_id,
        )
        .fetch_one(&state.db)
        .await
        .map_err(|e| {
            tracing::error!("create_signing_request: org lookup failed: {}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
        })?
        .unwrap_or(false);
        if !org_in_company {
            return Err((
                StatusCode::NOT_FOUND,
                Json(ErrorResponse { error: "Organization not found".to_string() })
            ));
        }
    }

    // if no specific users given — get all members of the org
    let candidate_user_ids: Vec<Uuid> = if body.user_ids.is_empty() {
        if let Some(oid) = org_id {
            sqlx::query!(
                "SELECT user_id FROM user_organizations WHERE org_id = $1",
                oid,
            )
            .fetch_all(&state.db)
            .await
            .map_err(|e| {
                tracing::error!("create_signing_request: fetch org members failed: {}", e);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(ErrorResponse { error: "Failed to fetch org members".to_string() })
                )
            })?
            .into_iter()
            .map(|r| r.user_id)
            .collect()
        } else {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(ErrorResponse { error: "Provide user_ids or org_id".to_string() })
            ));
        }
    } else {
        body.user_ids.iter()
            .filter_map(|id| Uuid::parse_str(id).ok())
            .collect()
    };

    // B5 — restrict targets to active users in this company
    let target_user_ids: Vec<Uuid> = if candidate_user_ids.is_empty() {
        Vec::new()
    } else {
        sqlx::query!(
            "SELECT id FROM users
             WHERE company_id = $1 AND status = 'active' AND id = ANY($2)",
            company_id, &candidate_user_ids,
        )
        .fetch_all(&state.db)
        .await
        .map_err(|e| {
            tracing::error!("create_signing_request: user filter failed: {}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
        })?
        .into_iter()
        .map(|r| r.id)
        .collect()
    };

    if target_user_ids.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "No valid recipients in this company".to_string() })
        ));
    }

    let mut created = Vec::new();

    for user_id in target_user_ids {
        let req_id = Uuid::new_v4();
        let req = sqlx::query!(
            "INSERT INTO signing_requests
                (id, document_id, requested_for, requested_by, org_id, deadline)
             VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT (document_id, requested_for) DO NOTHING
             RETURNING id, status, created_at",
            req_id, doc_id, user_id, requester_id, org_id, deadline,
        )
        .fetch_optional(&state.db)
        .await
        .map_err(|e| {
            tracing::error!("create_signing_request: insert failed: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse { error: "Failed to create request".to_string() })
            )
        })?;

        if let Some(r) = req {
            created.push(SigningRequestResponse {
                id: r.id.to_string(),
                document_id: body.document_id.clone(),
                requested_for: user_id.to_string(),
                status: r.status,
                deadline,
                created_at: r.created_at,
            });
        }
    }

    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn my_signing_requests(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
    Query(page): Query<Pagination>,
) -> Result<(StatusCode, Json<PaginatedResponse<MySigningRequestItem>>), (StatusCode, Json<ErrorResponse>)> {

    let user_id = Uuid::parse_str(&auth_user.user_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid user id".to_string() })
    ))?;

    let (limit, offset) = page.resolved();

    let total = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM signing_requests WHERE requested_for = $1",
        user_id,
    )
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("my_signing_requests: count failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Failed to fetch requests".to_string() }))
    })?
    .unwrap_or(0);

    let requests = sqlx::query!(
        r#"SELECT sr.id, sr.status, sr.deadline, sr.created_at,
                  d.id as document_id, d.title, d.description, d.file_hash,
                  sr.requested_by, ub.full_name AS requested_by_name
           FROM signing_requests sr
           JOIN documents d ON sr.document_id = d.id
           JOIN users ub ON ub.id = sr.requested_by
           WHERE sr.requested_for = $1
           ORDER BY sr.created_at DESC
           LIMIT $2 OFFSET $3"#,
        user_id, limit, offset,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("my_signing_requests: query failed: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse { error: "Failed to fetch requests".to_string() })
        )
    })?;

    let items = requests.into_iter().map(|r| MySigningRequestItem {
        request_id: r.id.to_string(),
        document_id: r.document_id.to_string(),
        title: r.title,
        description: r.description,
        file_hash: r.file_hash,
        status: r.status,
        deadline: r.deadline,
        created_at: r.created_at,
        requested_by_id: r.requested_by.to_string(),
        requested_by_name: r.requested_by_name,
    }).collect();

    Ok((StatusCode::OK, Json(PaginatedResponse { items, total, limit, offset })))
}