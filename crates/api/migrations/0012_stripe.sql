-- Paiement en ligne par Stripe Checkout, avec les clés du studio.
ALTER TABLE studios ADD COLUMN stripe_secret_key TEXT;
ALTER TABLE studios ADD COLUMN stripe_webhook_secret TEXT;

-- Identifiant externe (session Checkout) : un webhook rejoué n'encaisse pas deux fois.
ALTER TABLE invoice_payments ADD COLUMN external_id TEXT;
CREATE UNIQUE INDEX invoice_payments_external ON invoice_payments(external_id) WHERE external_id IS NOT NULL;
