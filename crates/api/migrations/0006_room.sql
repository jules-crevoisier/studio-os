-- Espace client : carte d'accueil, validations d'étapes, discussion studio/client.

ALTER TABLE studios ADD COLUMN welcome_title TEXT;
ALTER TABLE studios ADD COLUMN welcome_body TEXT;
ALTER TABLE clients ADD COLUMN welcomed_at TIMESTAMPTZ;
ALTER TABLE clients ADD COLUMN last_seen_at TIMESTAMPTZ;

-- Chaque réponse du client sur une étape (validation ou demande de modifications).
CREATE TABLE step_reviews (
    id           UUID PRIMARY KEY,
    studio_id    UUID NOT NULL REFERENCES studios(id) ON DELETE CASCADE,
    project_id   UUID NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    step_key     TEXT NOT NULL,
    decision     TEXT NOT NULL CHECK (decision IN ('approved', 'changes')),
    comment      TEXT NOT NULL DEFAULT '',
    author_name  TEXT NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX step_reviews_project ON step_reviews(project_id, step_key, created_at DESC);

-- Fil de discussion entre le studio et un client.
CREATE TABLE messages (
    id           UUID PRIMARY KEY,
    studio_id    UUID NOT NULL REFERENCES studios(id) ON DELETE CASCADE,
    client_id    UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
    author_kind  TEXT NOT NULL CHECK (author_kind IN ('member', 'client')),
    author_name  TEXT NOT NULL,
    body         TEXT NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX messages_client ON messages(client_id, created_at);
