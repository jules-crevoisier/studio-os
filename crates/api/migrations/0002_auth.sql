-- Connexion sans mot de passe : un code à 6 chiffres envoyé par e-mail,
-- pour les membres du studio comme pour les clients.

CREATE TABLE login_codes (
    id           UUID PRIMARY KEY,
    kind         TEXT NOT NULL CHECK (kind IN ('member', 'client')),
    subject_id   UUID NOT NULL,          -- members.id ou clients.id
    code_hash    TEXT NOT NULL,
    attempts     INT  NOT NULL DEFAULT 0,
    expires_at   TIMESTAMPTZ NOT NULL,
    consumed_at  TIMESTAMPTZ,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX login_codes_subject ON login_codes(kind, subject_id, created_at DESC);

CREATE TABLE sessions (
    token_hash   TEXT PRIMARY KEY,
    kind         TEXT NOT NULL CHECK (kind IN ('member', 'client')),
    subject_id   UUID NOT NULL,
    studio_id    UUID NOT NULL REFERENCES studios(id) ON DELETE CASCADE,
    expires_at   TIMESTAMPTZ NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX sessions_subject ON sessions(kind, subject_id);

-- Un e-mail client est unique par studio (il sert d'identifiant de connexion).
CREATE UNIQUE INDEX clients_studio_email ON clients(studio_id, lower(email));
