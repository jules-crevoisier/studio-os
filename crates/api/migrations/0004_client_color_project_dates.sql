-- Couleur de pastille par client (rail, barres de phases) et dates de projet.
ALTER TABLE clients ADD COLUMN color TEXT NOT NULL DEFAULT '#6366f1';
ALTER TABLE projects ADD COLUMN start_date DATE;
ALTER TABLE projects ADD COLUMN end_date DATE;
