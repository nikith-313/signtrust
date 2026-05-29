# SignTrust API — Frontend Handover

Base URL: `http://localhost:3000` (dev). All bodies are JSON unless stated.
All timestamps are ISO 8601 / RFC 3339 (e.g. `2026-05-15T10:23:11.123456Z`),
parseable by `new Date(s)`.

## Conventions

- **Auth header** (everywhere except `/auth/register` and `/auth/login`):
  `Authorization: Bearer <jwt>`
- **Error envelope** (always):
  ```json
  { "error": "human readable message" }
  ```
- **Pagination** (list endpoints): query `?limit=50&offset=0`. `limit` is
  clamped to `1..=200`. Response shape:
  ```json
  { "items": [...], "total": 123, "limit": 50, "offset": 0 }
  ```
- **Roles**: `top_admin` (company owner), `admin`, `member`.
- **Tenant scoping**: every protected route verifies the resource belongs to
  the caller's company.

## Auth

### `POST /auth/register`
Create a new company + initial top_admin user.
Request:
```json
{ "company_name": "Acme", "domain": "acme.com",
  "full_name": "Jane Doe", "email": "jane@acme.com",
  "password": "min8chars" }
```
Response `201`:
```json
{ "message": "...", "company_id": "uuid", "user_id": "uuid" }
```
Errors: `400` invalid password length / duplicate company.

### `POST /auth/login`
Per-IP rate-limited (~1/s, burst 5).
Request: `{ "email": "...", "password": "..." }`
Response `200`:
```json
{ "message": "...", "token": "<jwt>", "role": "top_admin",
  "user_id": "uuid", "company_id": "uuid" }
```
Errors: `401` invalid credentials, `429` too many attempts.

### `POST /auth/accept-invite` *(public — no auth required)*
Accept a one-time invitation token (from `POST /members/:id/invite-token`) and
set the account password. Token is invalidated after use.
Request:
```json
{ "token": "<invite-token>", "new_password": "min8chars" }
```
Response `200`:
```json
{ "message": "Invitation accepted. You can now log in.",
  "email": "bob@acme.com", "role": "member" }
```
Errors: `400` token invalid / already used / expired, `400` password length.

### `POST /auth/logout` *(auth required)*
Revokes the caller's current JWT (server-side blocklist by `jti`).
Response `200`: `{ "message": "Logged out" }`

### `POST /auth/change-password` *(auth required)*
Request: `{ "current_password": "...", "new_password": "..." }`
Response `200`: `{ "message": "Password updated" }`
Errors: `400` length, `401` wrong current password.

### `GET /me` *(auth required)*
Response `200`:
```json
{ "user_id": "uuid", "email": "...", "full_name": "...",
  "role": "admin", "status": "active",
  "company_id": "uuid", "company_name": "Acme", "company_domain": "acme.com",
  "organizations": [
    { "id": "uuid", "name": "Engineering", "is_admin": true }
  ]}
```

## Organizations

### `POST /organizations` *(role: top_admin)*
Request: `{ "name": "Engineering", "description": "..." }`
Response `201`: `OrgResponse`.

### `GET /organizations?limit=&offset=` *(role: admin/top_admin)*
Response `200`: `PaginatedResponse<OrgResponse>`.

`OrgResponse`:
```json
{ "id": "uuid", "name": "Engineering",
  "description": null, "created_at": "2026-05-15T..." }
```

### `POST /organizations/invite` *(role: top_admin)*
Creates a new user account, attaches them to an org, and returns a temporary
UUID-based password in the response. Share the temp password out-of-band;
the invited user should call `POST /auth/change-password` after first login.
Alternatively use `POST /members/:id/invite-token` to generate a shareable
link instead.
Request:
```json
{ "email": "bob@acme.com", "full_name": "Bob",
  "role": "member", "org_id": "uuid" }
```
Response `201`:
```json
{ "message": "...", "user_id": "uuid", "temp_password": "..." }
```
Errors: `400` duplicate email, `404` org not found, `400` invalid role.

### `POST /members/:user_id/deactivate` *(role: top_admin)*
Soft-delete a member. Cannot deactivate self or the last active top_admin.
Response `200`: `{ "message": "Member deactivated" }`.

### `GET /members?org_id=&status=&limit=&offset=` *(role: admin/top_admin)*
List members of the caller's company.
Query params (all optional):
- `org_id` — restrict to members of one organization (must belong to your company).
- `status` — `active` (default), `inactive`, or `all`.
- `limit`, `offset` — standard pagination.

Response `200`: `PaginatedResponse<MemberResponse>`
```json
{ "items": [{
    "user_id": "uuid", "email": "bob@acme.com", "full_name": "Bob",
    "role": "member", "status": "active",
    "created_at": "2026-05-15T...",
    "organizations": [{ "id": "uuid", "name": "Engineering" }]
}], "total": 7, "limit": 50, "offset": 0 }
```

### `POST /members/:user_id/invite-token` *(role: top_admin)*
Generate a time-limited, one-time invitation link for an already-created user
(e.g. one created via `POST /organizations/invite`). Invalidates any previously
unused token for that user.
Response `201`:
```json
{ "message": "Invitation token generated",
  "user_id": "uuid",
  "invite_link": "http://localhost:5173/accept-invite?token=<token>",
  "expires_in_hours": 48 }
```
The `invite_link` base URL is read from the `APP_URL` env var
(default `http://localhost:5173`). Share the link with the user;
they use it to set their own password via `POST /auth/accept-invite`.
Errors: `404` user not found in company.

## Documents

### `POST /documents` *(role: admin/top_admin)*
`multipart/form-data` fields: `title`, `description?`, `file` (PDF, max 25 MB).
Server validates `%PDF-` magic bytes and stores SHA-256 hash.
Response `201`: `DocumentResponse`.

### `POST /documents/:id/assign` *(role: admin/top_admin)*
Request:
```json
{ "org_ids": ["uuid", ...], "deadline": "2026-06-01T00:00:00Z" }
```
Response `200`:
```json
{ "message": "...", "document_id": "uuid", "assigned_to": ["uuid"] }
```

### `GET /documents/mine?limit=&offset=` *(any auth)*
Documents the caller can sign (member of an assigned org).
Response `200`: `PaginatedResponse<DocumentResponse>`.

`DocumentResponse`:
```json
{ "id": "uuid", "title": "NDA", "description": null,
  "file_hash": "sha256-hex", "status": "active",
  "created_at": "2026-05-15T...",
  "deadline": "2026-06-01T...",
  "signed_count": 3, "required_count": 7 }
```
For freshly uploaded docs (before assignment) `deadline=null` and counts are 0.

### `GET /documents/:id` *(any auth with access)*
Full detail. Access = admin/top_admin OR member of an assigned org OR has a
signing request.
Response `200`:
```json
{ "id": "uuid", "title": "...", "description": null,
  "file_hash": "...", "status": "active",
  "created_at": "...", "created_by": "uuid", "created_by_name": "...",
  "assigned_orgs": [
    { "org_id": "uuid", "org_name": "Eng", "deadline": "...", "sent_at": "..." }
  ],
  "signers": [
    { "user_id": "uuid", "full_name": "...", "email": "...",
      "status": "signed", "signed_at": "...", "deadline": "..." }
  ],
  "signed_count": 3, "required_count": 7 }
```

### `GET /documents/:id/file` *(same access as above)*
Streams the original PDF.
Response `200` body: raw PDF bytes.
Headers: `Content-Type: application/pdf`,
`Content-Disposition: inline; filename="..."`.

## Signatures

### `POST /documents/:id/sign` *(any member assigned to the doc)*
Browser computes `signature = ed25519(priv, sha256(file_bytes))` and POSTs:
```json
{ "signature_bytes": "base64",
  "public_key": "base64-32-bytes" }
```
Returns `201` on first sign, `200` if already signed:
```json
{ "id": "uuid", "document_id": "uuid", "signer_id": "uuid",
  "signed_at": "...", "already_signed": false }
```
Errors: `403` not entitled, `410 Gone` deadline passed.

### `GET /documents/:id/verify` *(role: admin/top_admin)*
Re-verify all signatures for a document against the stored file hash and the
per-signature `public_key`.
Response `200`: `VerifyResponse[]`
```json
[{ "document_id": "uuid", "signer_id": "uuid", "is_valid": true,
   "signed_at": "...", "message": "Signature is valid",
   "reason": "valid" }]
```
`reason ∈ { "valid", "malformed_public_key", "malformed_signature",
"malformed_document_hash", "verification_failed" }`.

## Signing Requests

### `POST /signing-requests` *(role: admin/top_admin)*
Create per-user signing requests for a document. Either `user_ids` (in caller's
company) OR `org_id` (expands to all active members) is required.
Request:
```json
{ "document_id": "uuid",
  "user_ids": ["uuid", ...],
  "org_id": "uuid",
  "deadline": "2026-06-01T00:00:00Z" }
```
Response `201`: `SigningRequestResponse[]` (one per resolved user).

### `GET /signing-requests/mine?limit=&offset=` *(any auth)*
Response `200`: `PaginatedResponse<MySigningRequestItem>`
```json
{ "items": [{
    "request_id": "uuid", "document_id": "uuid",
    "title": "NDA", "description": null, "file_hash": "...",
    "status": "pending", "deadline": "...", "created_at": "...",
    "requested_by_id": "uuid", "requested_by_name": "Jane Doe"
}], "total": 1, "limit": 50, "offset": 0 }
```

## Misc

### `GET /dashboard` *(any auth)*
Returns the caller's basic identity. Useful for smoke tests.

## Status code summary

| Code | Meaning |
|------|---------|
| 200/201 | Success |
| 400 | Malformed input / bad UUIDs / bad password |
| 401 | Missing / invalid / revoked JWT or wrong password |
| 403 | Authenticated but not authorized for this resource/role |
| 404 | Resource not found in your tenant |
| 410 | Signing deadline already passed |
| 413 | Upload over 25 MB |
| 429 | Rate-limited (login) |
| 500 | Server error — body shape still `{ "error": "..." }` |

## Frontend signing flow (Ed25519)

1. User logs in → store JWT.
2. To sign document `id`:
   1. `GET /documents/:id/file` → arrayBuffer → `sha256` → 32-byte digest.
   2. Generate or load Ed25519 keypair (`@noble/ed25519` or WebCrypto).
      Keep the secret key in IndexedDB; never send it to the server.
   3. `signature = ed25519.sign(digest, secretKey)`.
   4. `POST /documents/:id/sign` with base64 signature + base64 public key.
3. Optional: admin can later call `GET /documents/:id/verify`.

## Environment / CORS

Server reads `CORS_ORIGINS` (comma-separated) at startup. Set e.g.
`CORS_ORIGINS=http://localhost:5173` for local Vite dev.
