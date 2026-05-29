# SignTrust — Project Overview (A → Z)

A self-hosted, multi-tenant **e-signature backend** written in Rust. Companies
sign up, invite their employees into organizations, upload PDF contracts, and
collect cryptographic signatures (Ed25519, browser-side) from the assigned
members. Every signature can later be re-verified against the document hash.

This document is the single source of truth describing what the project is,
what it can do, what it explicitly cannot do, and what risks remain.

---

## 1. Architecture

- **Language / runtime**: Rust (stable), Tokio async runtime.
- **HTTP framework**: Axum 0.7 (router, extractors, middleware).
- **Database**: PostgreSQL 18, accessed via SQLx 0.7 (compile-time-checked queries).
- **Auth**: JWT (HS256, `jsonwebtoken` crate) + Argon2id password hashing.
- **Crypto**: Ed25519 (`ed25519-dalek`) for signatures, SHA-256 for file hashing.
- **Storage**: Uploaded PDFs are written to local `./uploads/` as
  `<doc_uuid>-<sanitized_filename>`. The DB stores the path + SHA-256 hash.
- **Workspace layout** (Cargo workspace):
  - `crates/api` — the only wired binary, contains everything currently shipped.
  - `crates/core`, `crates/crypto`, `crates/db` — empty scaffolding for future
    extraction; **not used at runtime today**.
- **Process model**: single binary, single Postgres pool (max 20 connections,
  5 s acquire timeout), graceful shutdown on `Ctrl+C`.
- **Frontend contract**: documented in [API.md](API.md). All timestamps
  RFC 3339, all errors `{ "error": "..." }`, all list endpoints paginated.

### Data model (tables)

| Table | Purpose |
|-------|---------|
| `companies` | Tenant root: name + domain. |
| `users` | Members of a company. Has `role` (`top_admin`/`admin`/`member`), `status` (`active`/`inactive`), Argon2 `password_hash`, optional `public_key`. |
| `organizations` | Sub-groups inside a company (e.g. "Engineering"). |
| `user_organizations` | Many-to-many membership of users to orgs. |
| `admin_organizations` | Per-org admins (separate from the company-wide `role`). |
| `documents` | Uploaded PDFs: `title`, `description`, `file_path`, `file_hash`, `created_by`, `status`. |
| `document_organizations` | Which orgs a document is assigned to + per-assignment `deadline`. |
| `signing_requests` | Per-user request to sign a doc with optional `deadline`. |
| `signatures` | The actual Ed25519 signature bytes + per-signature `public_key` + `signed_at`. |
| `audit_logs` | Server-side activity log (currently only `document_signed`). |
| `revoked_tokens` | JWT blocklist by `jti` so logout actually invalidates a token. |
| `invitation_tokens` | One-time, time-limited tokens (48 h TTL) for the link-based invite flow. `used_at` is set on acceptance to prevent reuse. |

All FKs cascade on tenant boundaries (deleting a company tears down its users,
orgs, documents, etc.).

---

## 2. End-to-end functionality (everything it does)

### 2.1 Tenant onboarding
- `POST /auth/register` creates a company **and** the first `top_admin` user
  in one shot. Password policy: 8–128 chars, Argon2id-hashed.
- Duplicate company domain or duplicate user email → `400`.

### 2.2 Authentication & session
- `POST /auth/login` → JWT (24 h TTL, includes `sub`, `company_id`, `role`,
  `exp`, unique `jti`).
- **Per-IP rate limit on `/auth/login`** (~1 req/s, burst of 5) via
  `tower_governor` to slow credential stuffing.
- `POST /auth/logout` inserts the token's `jti` into `revoked_tokens`. The auth
  middleware checks this table on every protected request, so a logged-out
  token is rejected with `401` until it expires naturally.
- `POST /auth/change-password` lets any authenticated user replace their
  password (verifies the current one first, enforces 8–128 length). Required
  for invited users to drop the temp password.
- `GET /me` returns identity + company + per-org membership including
  `is_admin` flag from `admin_organizations`.

### 2.3 Member management
- `POST /organizations` *(top_admin only)* — create an org inside the caller's company.
- `GET /organizations` *(admin/top_admin)* — paginated list (`{items,total,limit,offset}`).
- `POST /organizations/invite` *(top_admin only)* — creates a user (active, with role) and
  attaches them to an org. Server generates a UUID-based temporary password and
  **returns it in the response** (share out-of-band). Invited user must call
  `POST /auth/change-password` after first login.
- `POST /members/:id/invite-token` *(top_admin only)* — generates a time-limited,
  one-time invitation link for an already-created user. Invalidates any prior unused
  token for that user. Returns `invite_link` (48 h TTL) pointing to the frontend
  accept page (`APP_URL` env var, defaults to `http://localhost:5173`).
- `POST /auth/accept-invite` *(public)* — validates the token, sets the user's
  password (8–128 chars), marks the token as used atomically in a transaction.
- `POST /members/:id/deactivate` *(top_admin only)* — soft delete (`status='inactive'`).
  Refuses to deactivate self or the last active `top_admin`.
- `GET /members?org_id=&status=&limit=&offset=` *(admin/top_admin)* — paginated list of
  members in the caller's company with their org memberships. Optional org filter and
  status filter (`active` default, `inactive`, `all`).

### 2.4 Documents *(role: top_admin / admin to upload & assign)*
- `POST /documents` — multipart upload. Server:
  - Enforces 25 MB body limit (global `DefaultBodyLimit`).
  - Verifies the file starts with `%PDF-` magic bytes (rejects non-PDFs).
  - Computes SHA-256.
  - Sanitizes the filename (strips paths, restricts to safe ASCII).
  - Writes to `./uploads/`, persists row.
- `POST /documents/:id/assign` — assign a document to one or more orgs with an
  optional shared `deadline`. Each `org_id` is verified to belong to the
  caller's company.
- `GET /documents/mine` *(any auth)* — paginated list of documents the caller
  is expected to sign (member of an assigned org). Each item includes
  `deadline` (earliest assigned), `signed_count`, `required_count`.
- `GET /documents/:id` — full detail: assigned orgs, full signer list with
  per-signer status (`signed`/`pending`), `signed_at`, `deadline`,
  `created_by_name`. Access = company admin **or** member of an assigned org
  **or** has an open signing request.
- `GET /documents/:id/file` — streams the original PDF. Same access check as
  above. `Content-Type: application/pdf`, `Content-Disposition: inline`.

### 2.5 Signing requests
- `POST /signing-requests` *(role: top_admin / admin)* — create signing
  requests for a doc, addressed by `user_ids`, by `org_id` (expands to all
  active members), or both. All targets are filtered to the caller's company
  and to `status='active'`.
- `GET /signing-requests/mine` *(any auth)* — paginated inbox: includes title,
  description, file_hash, deadline, requester id + name.

### 2.6 Signatures (Ed25519, client-side keys)
- Browser is expected to:
  1. Download the PDF (`GET /documents/:id/file`),
  2. Compute SHA-256 of the bytes,
  3. Sign that 32-byte digest with an Ed25519 secret key it holds locally,
  4. POST `signature_bytes` (base64) and `public_key` (base64, 32 bytes) to
     `POST /documents/:id/sign`.
- Server flow inside one DB transaction:
  - Single SQL entitlement check: doc in tenant ✓, member of an assigned org
    or has a signing request ✓.
  - Returns `403` if not entitled, `410 Gone` if the deadline passed.
  - If a signature already exists → returns `200 { already_signed: true }`
    (idempotent re-sign attempt).
  - Inserts row in `signatures` (with `public_key`), updates
    `users.public_key` (current key), marks any matching signing_request as
    `signed`, writes `audit_logs`. Commit.
- `GET /documents/:id/verify` *(role: top_admin / admin)* — re-verifies every
  signature for a document against the stored `file_hash` using the
  per-signature `public_key`. Returns one entry per signature with `is_valid`
  and a machine-readable `reason` (`valid`,
  `malformed_public_key`, `malformed_signature`, `malformed_document_hash`,
  `verification_failed`).

### 2.7 Cross-cutting backend behaviour
- Every protected handler re-verifies tenant ownership (`company_id` match)
  before returning data.
- All list endpoints accept `?limit=&offset=` (limit clamped to 1–200,
  default 50) and return `{ items, total, limit, offset }`.
- All timestamps are RFC 3339 (chrono `DateTime<Utc>` serialized by serde).
- All errors share `{ "error": "..." }` shape; logs (`tracing`) capture full
  diagnostics on the server side.
- CORS configurable via `CORS_ORIGINS` env (comma-separated).
- Health probe: `GET /health` does a `SELECT COUNT(*) FROM companies`.
- Graceful shutdown on `Ctrl+C`.

---

## 3. Endpoint inventory

| Method | Path | Auth | Role |
|---|---|---|---|
| GET | /health | no | – |
| POST | /auth/register | no | – |
| POST | /auth/login | no (rate-limited) | – |
| POST | /auth/accept-invite | no | – |
| POST | /auth/logout | yes | any |
| POST | /auth/change-password | yes | any |
| GET  | /me | yes | any |
| GET  | /dashboard | yes | any |
| POST | /organizations | yes | top_admin |
| GET  | /organizations | yes | admin/top_admin |
| POST | /organizations/invite | yes | top_admin |
| GET  | /members | yes | admin/top_admin |
| POST | /members/:id/deactivate | yes | top_admin |
| POST | /members/:id/invite-token | yes | top_admin |
| POST | /documents | yes | admin/top_admin |
| GET  | /documents/mine | yes | any |
| GET  | /documents/:id | yes | tenant + access |
| GET  | /documents/:id/file | yes | tenant + access |
| POST | /documents/:id/assign | yes | admin/top_admin |
| POST | /documents/:id/sign | yes | entitled signer |
| GET  | /documents/:id/verify | yes | admin/top_admin |
| POST | /signing-requests | yes | admin/top_admin |
| GET  | /signing-requests/mine | yes | any |

Full request/response contracts live in [API.md](API.md).

---

## 4. What it explicitly does NOT do (gaps & non-features)

These are intentionally out of scope of the current MVP:

### 4.1 Auth / identity
- ❌ **No email delivery.** Both invite flows (temp password and invite-link) require
  the admin to share credentials or the link out-of-band. There is no SMTP
  integration and no automated email sending.
- ❌ **No password reset flow.** A user who forgets their password and has no
  active token cannot self-serve recovery; an admin must generate a new invite
  token via `POST /members/:id/invite-token`.
- ❌ **No MFA / 2FA / TOTP / WebAuthn.**
- ❌ **No SSO / OAuth / SAML / OIDC.**
- ❌ **No email verification** at registration or invite.
- ❌ **No refresh tokens.** Tokens last 24 h; expiry forces a fresh login.
- ❌ **No `super_admin` role.** Only `top_admin`/`admin`/`member` exist.

### 4.2 Crypto / signature semantics
- ❌ **No PKI or trusted CA.** Every browser generates its own Ed25519
  keypair; there is no out-of-band identity binding to that key. A user could
  rotate keys silently between signatures.
- ❌ **Not eIDAS / ESIGN / UETA compliant.** This is not a qualified
  e-signature service. Treat signatures as cryptographic proof of *posession
  of a key* by *a logged-in user*, not as a regulator-recognized signature.
- ❌ **No long-term signature validation (LTV)**, no timestamp authority
  (TSA), no embedded signatures inside the PDF (PAdES). The PDF on disk is
  unchanged; the signature is a sibling DB row.
- ❌ **No revocation of an individual signature** (only token revocation).
- ❌ **No signed document export** with the signature embedded.

### 4.3 Documents / storage
- ❌ **Local filesystem only.** No S3/Azure/GCS adapter. Multi-instance
  deployments would need a shared volume.
- ❌ **No virus scanning** (ClamAV etc.) on uploads.
- ❌ **No file encryption at rest.** PDFs sit in `./uploads/` as plaintext.
- ❌ **No document versioning** or edit history.
- ❌ **No deletion / archival endpoints** for documents.
- ❌ **PDF only.** DOCX/images/etc. are rejected by the magic-bytes check.

### 4.4 Workflow
- ❌ **No reminders / notifications** when a deadline approaches or passes.
- ❌ **No webhook / event bus** for external systems.
- ❌ **No bulk actions** (bulk invite, bulk assign, bulk sign).
- ❌ **No comments / annotations** on documents.
- ❌ **No reordering / sequential signing** — all assigned signers are peers
  and can sign in any order.
- ❌ **No template documents.**

### 4.5 Observability / ops
- ❌ **No metrics exporter** (Prometheus, OpenTelemetry).
- ❌ **No structured request log** beyond default `tracing` output.
- ❌ **No automated background jobs.** `revoked_tokens` rows never get
  cleaned up after expiry — table grows unbounded.
- ❌ **No automated tests in the repo** (no `cargo test` suite). Manual smoke
  tests via `body.json`, `invite.json`, `sign.json`, `sreq.json` payloads.
- ❌ **No CI pipeline / GitHub Actions config.**
- ❌ **No Dockerfile / container image.**

### 4.6 Admin surface
- ❌ **No "edit organization" / rename / delete** endpoints.
- ❌ **No "resend invite" shortcut** — generate a new token via `POST /members/:id/invite-token`.
- ❌ **No audit log viewing endpoint** (the table exists, nothing reads it).

---

## 5. Security posture

### Implemented mitigations
- Argon2id password hashing with random salt.
- Per-IP rate limit on `/auth/login` (1/s, burst 5) — slows credential stuffing.
  Uses `SmartIpKeyExtractor` so it honours `X-Forwarded-For` / `X-Real-IP` /
  `Forwarded` when behind a reverse proxy (and falls back to socket peer).
- Server-side JWT revocation via `revoked_tokens` (real logout). A background
  task purges expired rows hourly so the table stays small.
- Tenant isolation re-checked in every handler (no row leaks across companies).
- SQLx compile-time verification → no string-concatenated SQL → no SQL injection.
- Filename sanitization on uploads (no path traversal).
- PDF magic-bytes check (no arbitrary file uploads disguised as PDFs).
- 25 MB global body limit (DoS guard).
- Argon2 password length cap 128 (DoS guard against long-password hashing).
- CORS allow-list driven by env (no `*` by default in prod-ready config).
- Graceful shutdown drains in-flight requests.
- Per-signature `public_key` stored so re-signing with a new key cannot
  invalidate older signatures.
- Single-SQL entitlement check on signing prevents TOCTOU between the auth
  check and the insert.
- Soft-delete safeguards: cannot deactivate self; cannot deactivate the last
  active `top_admin` (no orphan-tenant scenario).

### Known risks / things to watch
1. **Temp passwords echoed in `POST /organizations/invite` response.** Anyone who
   can read the admin's HTTP traffic / browser DevTools sees the password.
   Mitigated by the token-based flow (`POST /members/:id/invite-token` +
   `POST /auth/accept-invite`) which never exposes a password — the user sets
   their own via the link. Prefer the token flow for production use.
2. **No PKI binding the Ed25519 key to a real-world identity.** The signature
   only proves "the holder of this key, who was logged in as this user at
   this moment, signed this hash." Loss of the browser's IndexedDB key store
   makes future verifications meaningless for that user.
3. **Per-IP login throttle is bypassable behind a proxy.** The server uses
   `SmartIpKeyExtractor`, but it will only be safe **if** your proxy strips
   incoming `X-Forwarded-For` headers and writes its own — otherwise a client
   could spoof its IP.
4. **`revoked_tokens` is purged hourly by a background task.** Acceptable for
   normal load; for very high churn consider a Postgres index on
   `expires_at` (already present) and tighter cadence.
5. **Uploads are world-readable to the OS user running the server** and are
   not encrypted at rest. Anyone with shell access to the host can read every
   uploaded contract.
6. **No backup / restore strategy is shipped.** Standard `pg_dump` of
   Postgres + tar of `./uploads/` is required externally.
7. **JWT signing key is symmetric (HS256)** read from `JWT_SECRET` env. If
   the host is compromised, an attacker can forge tokens for any user.
   Rotation requires invalidating all sessions (no key-id support today).
8. **No request size limits per route** — the 25 MB cap applies globally,
   including JSON endpoints. Acceptable but worth tightening.
9. **`audit_logs` only records `document_signed`.** Logins, invites,
   deactivations, document uploads, etc. are NOT audit-logged.
10. **No HTTPS in the binary.** TLS termination must be done at the
    reverse proxy (nginx, Caddy, ALB). Running this directly on the public
    internet without TLS leaks JWTs over the wire.
11. **`crates/core`, `crates/crypto`, `crates/db` are empty.** Anyone reading
    the workspace might assume there's separation that doesn't exist; today
    everything lives in `crates/api`.
12. **`sqlx-postgres` future-incompat warning resolved by upgrading to sqlx
    0.8** — no further upstream warnings as of the current pin.

---

## 6. How to run it locally

1. Postgres 18 running locally; create a DB.
2. `.env` at repo root:
   ```env
   DATABASE_URL=postgres://user:pass@localhost:5432/signtrust
   JWT_SECRET=<long random string>
   HOST=127.0.0.1
   PORT=3000
   CORS_ORIGINS=http://localhost:5173
   ```
3. `cargo install sqlx-cli --no-default-features --features postgres`
4. `sqlx migrate run`
5. `cargo run -p api`
6. Health check: `curl http://127.0.0.1:3000/health`

---

## 7. File map (where to find what)

- `crates/api/src/main.rs` — bootstrap, pool, CORS, routers, governor, body limit, shutdown.
- `crates/api/src/routes/mod.rs` — public / login / protected router split.
- `crates/api/src/middleware/mod.rs` — JWT decoding, revocation check, role helper.
- `crates/api/src/handlers/auth.rs` — register, login, logout, change-password, /me, generate_invite_token, accept_invite.
- `crates/api/src/handlers/organizations.rs` — orgs + invites + deactivate.
- `crates/api/src/handlers/documents.rs` — upload, assign, list, detail, download.
- `crates/api/src/handlers/signatures.rs` — sign + verify.
- `crates/api/src/handlers/signing_requests.rs` — create + inbox.
- `crates/api/src/models/mod.rs` — every request/response DTO.
- `migrations/*.sql` — DB schema, applied in filename order.
- `API.md` — frontend contract.
- `PROJECT.md` — this file.
