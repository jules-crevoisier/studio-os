-- Brand Hub : une mini-charte en ligne par client, publiée pour lui et par lien.
CREATE TABLE brand_hubs (
    id             UUID PRIMARY KEY,
    studio_id      UUID NOT NULL REFERENCES studios(id) ON DELETE CASCADE,
    client_id      UUID NOT NULL UNIQUE REFERENCES clients(id) ON DELETE CASCADE,
    project_id     UUID REFERENCES projects(id) ON DELETE SET NULL,
    brand_name     TEXT NOT NULL,
    doc            JSONB NOT NULL,
    status         TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'published')),
    token          TEXT NOT NULL UNIQUE,
    password_salt  TEXT,
    password_hash  TEXT,
    published_at   TIMESTAMPTZ,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);
