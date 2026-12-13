-- Encaissements (paiements partiels possibles), relances et abonnements du studio.
CREATE TABLE invoice_payments (
    id          UUID PRIMARY KEY,
    invoice_id  UUID NOT NULL REFERENCES invoices(id) ON DELETE CASCADE,
    amount      BIGINT NOT NULL CHECK (amount > 0),   -- centimes
    paid_on     DATE NOT NULL,
    note        TEXT NOT NULL DEFAULT '',
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX invoice_payments_invoice ON invoice_payments(invoice_id);

-- Les factures déjà payées ont un encaissement du total, à la date de paiement.
INSERT INTO invoice_payments (id, invoice_id, amount, paid_on)
SELECT gen_random_uuid(), id, total, COALESCE(paid_at::date, issue_date)
FROM invoices WHERE status = 'paid' AND total > 0;

-- Une ligne par relance envoyée ; `stage` = before_3, due, after_N ou manual-<horodatage>.
CREATE TABLE invoice_reminders (
    id          UUID PRIMARY KEY,
    invoice_id  UUID NOT NULL REFERENCES invoices(id) ON DELETE CASCADE,
    stage       TEXT NOT NULL,
    sent_to     TEXT NOT NULL,
    sent_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (invoice_id, stage)
);

ALTER TABLE studios ADD COLUMN reminders_enabled BOOLEAN NOT NULL DEFAULT false;
ALTER TABLE studios ADD COLUMN reminder_texts JSONB;

CREATE TABLE subscriptions (
    id          UUID PRIMARY KEY,
    studio_id   UUID NOT NULL REFERENCES studios(id) ON DELETE CASCADE,
    name        TEXT NOT NULL,
    amount      BIGINT NOT NULL CHECK (amount >= 0),
    currency    TEXT NOT NULL DEFAULT 'EUR',
    cycle       TEXT NOT NULL CHECK (cycle IN ('monthly', 'quarterly', 'yearly')),
    anchor_date DATE NOT NULL,                      -- une date de prélèvement connue
    category    TEXT NOT NULL DEFAULT 'Logiciels',
    url         TEXT,
    active      BOOLEAN NOT NULL DEFAULT true,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX subscriptions_studio ON subscriptions(studio_id);
