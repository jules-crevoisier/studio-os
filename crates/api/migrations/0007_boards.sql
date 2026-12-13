-- Boards (moodboards) : directions visuelles générées depuis le profil de marque,
-- images, avis du client et direction retenue.

CREATE TABLE boards (
    id                UUID PRIMARY KEY,
    studio_id         UUID NOT NULL REFERENCES studios(id) ON DELETE CASCADE,
    client_id         UUID REFERENCES clients(id) ON DELETE CASCADE,
    project_id        UUID REFERENCES projects(id) ON DELETE SET NULL,
    title             TEXT NOT NULL,
    status            TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'shared')),
    chosen_direction  TEXT,
    chosen_comment    TEXT,
    chosen_at         TIMESTAMPTZ,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX boards_studio ON boards(studio_id, client_id);

CREATE TABLE board_directions (
    board_id   UUID NOT NULL REFERENCES boards(id) ON DELETE CASCADE,
    key        TEXT NOT NULL,
    name       TEXT NOT NULL,
    summary    TEXT NOT NULL DEFAULT '',
    palette    JSONB NOT NULL DEFAULT '[]'::jsonb,
    fonts      JSONB,
    queries    JSONB NOT NULL DEFAULT '[]'::jsonb,
    fit        INT,
    position   INT NOT NULL,
    PRIMARY KEY (board_id, key)
);

CREATE TABLE board_items (
    id              UUID PRIMARY KEY,
    board_id        UUID NOT NULL REFERENCES boards(id) ON DELETE CASCADE,
    direction       TEXT,
    url             TEXT NOT NULL,
    thumb           TEXT,
    width           INT,
    height          INT,
    caption         TEXT NOT NULL DEFAULT '',
    credit          TEXT,
    source_url      TEXT,
    position        INT NOT NULL,
    client_vote     TEXT CHECK (client_vote IN ('like', 'dislike')),
    client_comment  TEXT,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX board_items_board ON board_items(board_id, direction, position);
