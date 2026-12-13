-- Questionnaires envoyés aux clients. Le lien public (token) suffit pour
-- répondre : le client n'a pas besoin de compte pour le quiz de découverte.

CREATE TABLE form_requests (
    id            UUID PRIMARY KEY,
    studio_id     UUID NOT NULL REFERENCES studios(id) ON DELETE CASCADE,
    project_id    UUID NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    step_key      TEXT NOT NULL,
    form_id       TEXT NOT NULL,
    -- Instantané du formulaire au moment de l'envoi.
    definition    JSONB NOT NULL,
    token         TEXT NOT NULL UNIQUE,
    answers       JSONB NOT NULL DEFAULT '{}'::jsonb,
    profile       JSONB,
    submitted_at  TIMESTAMPTZ,
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (project_id, step_key)
);
