-- Bibliothèque (fichiers et dossiers) et documents versionnés.
-- client_id NULL = espace interne du studio, jamais visible des clients.
CREATE TABLE folders (
    id          UUID PRIMARY KEY,
    studio_id   UUID NOT NULL REFERENCES studios(id) ON DELETE CASCADE,
    client_id   UUID REFERENCES clients(id) ON DELETE CASCADE,
    parent_id   UUID REFERENCES folders(id) ON DELETE CASCADE,
    name        TEXT NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX folders_scope ON folders(studio_id, client_id);

CREATE TABLE files (
    id            UUID PRIMARY KEY,
    studio_id     UUID NOT NULL REFERENCES studios(id) ON DELETE CASCADE,
    client_id     UUID REFERENCES clients(id) ON DELETE CASCADE,
    folder_id     UUID REFERENCES folders(id) ON DELETE SET NULL,
    name          TEXT NOT NULL,
    mime          TEXT NOT NULL,
    size          BIGINT NOT NULL,
    sha256        TEXT NOT NULL,
    -- Partage explicite : un fichier du client n'apparaît dans son espace que partagé.
    shared        BOOLEAN NOT NULL DEFAULT false,
    uploaded_by   TEXT NOT NULL CHECK (uploaded_by IN ('studio', 'client')),
    uploader_name TEXT NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX files_scope ON files(studio_id, client_id);

CREATE TABLE documents (
    id          UUID PRIMARY KEY,
    studio_id   UUID NOT NULL REFERENCES studios(id) ON DELETE CASCADE,
    client_id   UUID REFERENCES clients(id) ON DELETE CASCADE,
    project_id  UUID REFERENCES projects(id) ON DELETE SET NULL,
    title       TEXT NOT NULL,
    kind        TEXT NOT NULL CHECK (kind IN ('page', 'link', 'file')),
    -- Brouillon en cours (contenu de la prochaine version).
    draft_body  TEXT NOT NULL DEFAULT '',
    draft_url   TEXT,
    draft_file  UUID REFERENCES files(id) ON DELETE SET NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX documents_scope ON documents(studio_id, client_id);

-- Une version publiée est figée : V1, V2... Le client voit la dernière.
CREATE TABLE document_versions (
    id           UUID PRIMARY KEY,
    document_id  UUID NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    number       INT NOT NULL,
    body         TEXT NOT NULL DEFAULT '',
    url          TEXT,
    file_id      UUID REFERENCES files(id) ON DELETE SET NULL,
    note         TEXT NOT NULL DEFAULT '',
    needs_review BOOLEAN NOT NULL DEFAULT true,
    -- Décision du client sur cette version.
    decision     TEXT CHECK (decision IN ('approved', 'changes')),
    decided_at   TIMESTAMPTZ,
    decided_by   TEXT,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (document_id, number)
);

CREATE TABLE document_comments (
    id           UUID PRIMARY KEY,
    document_id  UUID NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    version      INT,
    author_kind  TEXT NOT NULL CHECK (author_kind IN ('studio', 'client')),
    author_name  TEXT NOT NULL,
    body         TEXT NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX document_comments_doc ON document_comments(document_id, created_at);
