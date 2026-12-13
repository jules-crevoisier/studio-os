-- Artefacts : prototypes HTML (fichier ou archive) et liens intégrés.
CREATE TABLE artifacts (
    id          UUID PRIMARY KEY,
    studio_id   UUID NOT NULL REFERENCES studios(id) ON DELETE CASCADE,
    client_id   UUID REFERENCES clients(id) ON DELETE CASCADE,
    title       TEXT NOT NULL,
    kind        TEXT NOT NULL CHECK (kind IN ('html', 'bundle', 'link')),
    url         TEXT,                 -- pour un lien
    entry       TEXT,                 -- page d'entrée d'un prototype
    files       INT NOT NULL DEFAULT 0,
    size        BIGINT NOT NULL DEFAULT 0,
    token       TEXT NOT NULL,        -- capacité de lecture (adresse de partage)
    shared      BOOLEAN NOT NULL DEFAULT false,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX artifacts_scope ON artifacts(studio_id, client_id);
