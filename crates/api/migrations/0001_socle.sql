-- Socle : studios (multi-tenant), membres, clients, projets, process.

CREATE TABLE studios (
    id          UUID PRIMARY KEY,
    name        TEXT NOT NULL,
    slug        TEXT NOT NULL UNIQUE,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE members (
    id          UUID PRIMARY KEY,
    studio_id   UUID NOT NULL REFERENCES studios(id) ON DELETE CASCADE,
    email       TEXT NOT NULL,
    name        TEXT NOT NULL,
    role        TEXT NOT NULL CHECK (role IN ('owner', 'admin', 'designer', 'freelance')),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (studio_id, email)
);

CREATE TABLE clients (
    id            UUID PRIMARY KEY,
    studio_id     UUID NOT NULL REFERENCES studios(id) ON DELETE CASCADE,
    name          TEXT NOT NULL,
    company       TEXT,
    email         TEXT NOT NULL,
    locale        TEXT NOT NULL DEFAULT 'fr',
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX clients_studio ON clients(studio_id);

-- Templates de process du studio (copie modifiable des templates intégrés).
CREATE TABLE process_templates (
    id          UUID PRIMARY KEY,
    studio_id   UUID NOT NULL REFERENCES studios(id) ON DELETE CASCADE,
    name        TEXT NOT NULL,
    definition  JSONB NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE projects (
    id           UUID PRIMARY KEY,
    studio_id    UUID NOT NULL REFERENCES studios(id) ON DELETE CASCADE,
    client_id    UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
    name         TEXT NOT NULL,
    -- Instantané du template au lancement : modifier le template ensuite ne
    -- casse pas les projets en cours.
    process      JSONB NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX projects_studio ON projects(studio_id);

CREATE TABLE project_steps (
    project_id   UUID NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    key          TEXT NOT NULL,
    position     INT  NOT NULL,
    status       TEXT NOT NULL CHECK (status IN ('locked', 'ready', 'in_progress', 'done', 'skipped')),
    finished_at  TIMESTAMPTZ,
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (project_id, key)
);
CREATE INDEX project_steps_locked ON project_steps(status) WHERE status = 'locked';
