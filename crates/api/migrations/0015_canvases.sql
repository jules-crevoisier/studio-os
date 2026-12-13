-- Canvas : surface libre, rangée côté studio ou chez un client.
CREATE TABLE canvases (
    id          UUID PRIMARY KEY,
    studio_id   UUID NOT NULL REFERENCES studios(id) ON DELETE CASCADE,
    client_id   UUID REFERENCES clients(id) ON DELETE CASCADE,
    title       TEXT NOT NULL,
    doc         JSONB NOT NULL DEFAULT '{"items": []}'::jsonb,
    version     INT NOT NULL DEFAULT 1,
    shared      BOOLEAN NOT NULL DEFAULT false,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX canvases_scope ON canvases(studio_id, client_id);

-- Commentaires épinglés sur la surface.
CREATE TABLE canvas_comments (
    id           UUID PRIMARY KEY,
    canvas_id    UUID NOT NULL REFERENCES canvases(id) ON DELETE CASCADE,
    x            DOUBLE PRECISION NOT NULL,
    y            DOUBLE PRECISION NOT NULL,
    author_kind  TEXT NOT NULL CHECK (author_kind IN ('member', 'client')),
    author_name  TEXT NOT NULL,
    body         TEXT NOT NULL,
    resolved     BOOLEAN NOT NULL DEFAULT false,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX canvas_comments_canvas ON canvas_comments(canvas_id);
