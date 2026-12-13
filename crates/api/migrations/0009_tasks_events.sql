-- Tâches internes du studio et agenda.

CREATE TABLE tasks (
    id           UUID PRIMARY KEY,
    studio_id    UUID NOT NULL REFERENCES studios(id) ON DELETE CASCADE,
    client_id    UUID REFERENCES clients(id) ON DELETE CASCADE,
    project_id   UUID REFERENCES projects(id) ON DELETE SET NULL,
    parent_id    UUID REFERENCES tasks(id) ON DELETE CASCADE,
    title        TEXT NOT NULL,
    notes        TEXT NOT NULL DEFAULT '',
    status       TEXT NOT NULL DEFAULT 'todo' CHECK (status IN ('todo', 'doing', 'done')),
    due_date     DATE,
    assignee_id  UUID REFERENCES members(id) ON DELETE SET NULL,
    position     DOUBLE PRECISION NOT NULL DEFAULT 0,
    done_at      TIMESTAMPTZ,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX tasks_studio ON tasks(studio_id, status);

CREATE TABLE events (
    id          UUID PRIMARY KEY,
    studio_id   UUID NOT NULL REFERENCES studios(id) ON DELETE CASCADE,
    client_id   UUID REFERENCES clients(id) ON DELETE CASCADE,
    project_id  UUID REFERENCES projects(id) ON DELETE SET NULL,
    title       TEXT NOT NULL,
    kind        TEXT NOT NULL DEFAULT 'call' CHECK (kind IN ('call', 'deadline', 'milestone', 'other')),
    starts_at   TIMESTAMPTZ NOT NULL,
    ends_at     TIMESTAMPTZ NOT NULL,
    all_day     BOOLEAN NOT NULL DEFAULT false,
    location    TEXT,
    notes       TEXT NOT NULL DEFAULT '',
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (ends_at >= starts_at)
);
CREATE INDEX events_studio ON events(studio_id, starts_at);

-- Lien d'abonnement iCal (agenda en lecture seule dans Google Agenda, Apple...).
ALTER TABLE studios ADD COLUMN ical_token TEXT UNIQUE;
