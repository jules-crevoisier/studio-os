-- Mentions légales du studio (émetteur des factures) et adresse de facturation client.
ALTER TABLE studios ADD COLUMN legal_name TEXT;
ALTER TABLE studios ADD COLUMN address TEXT;
ALTER TABLE studios ADD COLUMN siret TEXT;
ALTER TABLE studios ADD COLUMN vat_number TEXT;
ALTER TABLE studios ADD COLUMN iban TEXT;
ALTER TABLE studios ADD COLUMN bic TEXT;
-- Compteur de numérotation continue des factures (obligation légale : pas de trou).
ALTER TABLE studios ADD COLUMN invoice_seq BIGINT NOT NULL DEFAULT 0;
ALTER TABLE clients ADD COLUMN billing_address TEXT;

CREATE TABLE contracts (
    id               UUID PRIMARY KEY,
    studio_id        UUID NOT NULL REFERENCES studios(id) ON DELETE CASCADE,
    client_id        UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
    project_id       UUID REFERENCES projects(id) ON DELETE SET NULL,
    title            TEXT NOT NULL,
    effective_date   DATE,
    sections         JSONB NOT NULL,
    status           TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'sent', 'signed', 'void')),
    version          INT  NOT NULL DEFAULT 1,
    replaces_id      UUID REFERENCES contracts(id),
    token            TEXT NOT NULL UNIQUE,
    studio_signer    TEXT,
    studio_signed_at TIMESTAMPTZ,
    client_signer    TEXT,
    client_signed_at TIMESTAMPTZ,
    client_sign_ip   TEXT,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX contracts_client ON contracts(studio_id, client_id);

CREATE TABLE invoices (
    id            UUID PRIMARY KEY,
    studio_id     UUID NOT NULL REFERENCES studios(id) ON DELETE CASCADE,
    client_id     UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
    project_id    UUID REFERENCES projects(id) ON DELETE SET NULL,
    -- Attribué à la publication seulement, pour garder une suite sans trou.
    number        TEXT,
    issue_date    DATE NOT NULL,
    due_date      DATE NOT NULL,
    currency      TEXT NOT NULL DEFAULT 'EUR',
    lines         JSONB NOT NULL DEFAULT '[]'::jsonb,
    vat_rate      INT  NOT NULL DEFAULT 2000,   -- points de base : 2000 = 20 %
    notes         TEXT NOT NULL DEFAULT '',
    payment_link  TEXT,
    status        TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'sent', 'paid', 'void')),
    total         BIGINT NOT NULL DEFAULT 0,     -- TTC en centimes, recalculé à chaque enregistrement
    token         TEXT NOT NULL UNIQUE,
    sent_at       TIMESTAMPTZ,
    paid_at       TIMESTAMPTZ,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (studio_id, number)
);
CREATE INDEX invoices_client ON invoices(studio_id, client_id);
