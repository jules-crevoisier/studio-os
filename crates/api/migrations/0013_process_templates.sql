-- Process modifiés par le studio (copies des process intégrés ou créés de zéro).
-- La table existe depuis le socle sans être utilisée : le nom vit désormais
-- dans la définition.
ALTER TABLE process_templates DROP COLUMN name;
ALTER TABLE process_templates ADD COLUMN updated_at TIMESTAMPTZ NOT NULL DEFAULT now();
CREATE INDEX process_templates_studio ON process_templates(studio_id);

-- Process proposé par défaut au lancement d'un projet (intégré ou UUID).
ALTER TABLE studios ADD COLUMN default_template TEXT;

-- Process d'origine d'un projet (identifiant intégré ou UUID), pour l'affichage.
ALTER TABLE projects ADD COLUMN template_id TEXT;
UPDATE projects SET template_id = 'identite-de-marque' WHERE template_id IS NULL;
