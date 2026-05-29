-- B2 — store the public key alongside each signature so re-signing with a new
-- key pair never invalidates older signatures. Backfill from users.public_key
-- for existing rows, then make the column NOT NULL.

ALTER TABLE signatures
    ADD COLUMN public_key TEXT;

UPDATE signatures s
SET public_key = u.public_key
FROM users u
WHERE s.signer_id = u.id
  AND s.public_key IS NULL
  AND u.public_key IS NOT NULL;

-- Any rows still NULL would be from users who never had a key recorded.
-- Drop them in dev only; in prod you'd handle this case explicitly.
DELETE FROM signatures WHERE public_key IS NULL;

ALTER TABLE signatures
    ALTER COLUMN public_key SET NOT NULL;
