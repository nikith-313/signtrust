use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// B23 — shared `?limit=&offset=` pagination for list endpoints.
#[derive(Debug, Deserialize)]
pub struct Pagination {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

impl Pagination {
    /// Returns (limit, offset) clamped to safe bounds.
    pub fn resolved(&self) -> (i64, i64) {
        let limit = self.limit.unwrap_or(50).clamp(1, 200);
        let offset = self.offset.unwrap_or(0).max(0);
        (limit, offset)
    }
}

/// Generic envelope for paginated list responses so clients can show
/// "page x of y" without an extra round-trip.
#[derive(Debug, Serialize)]
pub struct PaginatedResponse<T> {
    pub items: Vec<T>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
}

#[derive(Debug, Deserialize)]
pub struct RegisterCompanyRequest {
    pub company_name: String,
    pub domain: String,
    pub full_name: String,
    pub email: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct RegisterCompanyResponse {
    pub message: String,
    pub company_id: String,
    pub user_id: String,
}

#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub error: String,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct LoginResponse {
    pub message: String,
    pub token: String,
    pub role: String,
    pub user_id: String,
    pub company_id: String,
}

#[derive(Debug, Deserialize)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Debug, Serialize)]
pub struct MeResponse {
    pub user_id: String,
    pub email: String,
    pub full_name: String,
    pub role: String,
    pub status: String,
    pub company_id: String,
    pub company_name: String,
    pub company_domain: String,
    pub organizations: Vec<MeOrgMembership>,
}

#[derive(Debug, Serialize)]
pub struct MeOrgMembership {
    pub id: String,
    pub name: String,
    pub is_admin: bool,
}

#[derive(Debug, Serialize)]
pub struct MemberResponse {
    pub user_id: String,
    pub email: String,
    pub full_name: String,
    pub role: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub organizations: Vec<MemberOrgRef>,
}

#[derive(Debug, Serialize)]
pub struct MemberOrgRef {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateOrgRequest {
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct OrgResponse {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct InviteMemberRequest {
    pub email: String,
    pub full_name: String,
    pub role: String,
    pub org_id: String,
}

#[derive(Debug, Serialize)]
pub struct InviteResponse {
    pub message: String,
    pub user_id: String,
    /// Temporary password generated for the invited user.
    /// MVP: returned to the inviter so they can share it out-of-band.
    /// TODO: replace with email-based invite token flow.
    pub temp_password: String,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct AssignRoleRequest {
    pub user_id: String,
    pub role: String,
}

#[derive(Debug, Serialize)]
pub struct DocumentResponse {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub file_hash: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
    /// Earliest deadline across all org assignments for this document.
    pub deadline: Option<DateTime<Utc>>,
    pub signed_count: i64,
    pub required_count: i64,
}

#[derive(Debug, Serialize)]
pub struct DocumentDetailResponse {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub file_hash: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub created_by: String,
    pub created_by_name: String,
    pub assigned_orgs: Vec<DocumentOrgAssignment>,
    pub signers: Vec<DocumentSignerInfo>,
    pub signed_count: i64,
    pub required_count: i64,
}

#[derive(Debug, Serialize)]
pub struct DocumentOrgAssignment {
    pub org_id: String,
    pub org_name: String,
    pub deadline: Option<DateTime<Utc>>,
    pub sent_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct DocumentSignerInfo {
    pub user_id: String,
    pub full_name: String,
    pub email: String,
    pub status: String, // "signed" | "pending"
    pub signed_at: Option<DateTime<Utc>>,
    pub deadline: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize)]
pub struct AssignDocumentRequest {
    pub org_ids: Vec<String>,
    pub deadline: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SubmitSignatureRequest {
    pub signature_bytes: String, // base64 encoded signature from browser
    pub public_key: String,      // base64 encoded public key
}

#[derive(Debug, Serialize)]
pub struct SignatureResponse {
    pub id: String,
    pub document_id: String,
    pub signer_id: String,
    pub signed_at: DateTime<Utc>,
    pub already_signed: bool,
}

#[derive(Debug, Serialize)]
pub struct VerifyResponse {
    pub document_id: String,
    pub signer_id: String,
    pub is_valid: bool,
    pub signed_at: DateTime<Utc>,
    pub message: String,
    /// Machine-readable reason: "valid", "malformed_public_key",
    /// "malformed_signature", "malformed_document_hash", "verification_failed".
    pub reason: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateSigningRequestRequest {
    pub document_id: String,
    pub user_ids: Vec<String>,       // specific members
    pub org_id: Option<String>,      // or entire org
    pub deadline: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SigningRequestResponse {
    pub id: String,
    pub document_id: String,
    pub requested_for: String,
    pub status: String,
    pub deadline: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct MySigningRequestItem {
    pub request_id: String,
    pub document_id: String,
    pub title: String,
    pub description: Option<String>,
    pub file_hash: String,
    pub status: String,
    pub deadline: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub requested_by_id: String,
    pub requested_by_name: String,
}
#[derive(Debug, Serialize)]
pub struct InviteTokenResponse {
    pub message: String,
    pub user_id: String,
    pub invite_link: String,
    pub expires_in_hours: i64,
}

#[derive(Debug, Deserialize)]
pub struct AcceptInviteRequest {
    pub token: String,
    pub new_password: String,
}

#[derive(Debug, Serialize)]
pub struct AcceptInviteResponse {
    pub message: String,
    pub email: String,
    pub role: String,
}
