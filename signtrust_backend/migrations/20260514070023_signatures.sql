CREATE TABLE signatures (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    document_id UUID NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    signer_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    signature_bytes TEXT NOT NULL,
    algorithm VARCHAR(50) NOT NULL DEFAULT 'Ed25519',
    signed_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(document_id, signer_id)
);

CREATE TABLE audit_logs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    company_id UUID NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    user_id UUID REFERENCES users(id),
    document_id UUID REFERENCES documents(id),
    action VARCHAR(100) NOT NULL,
    meta TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
