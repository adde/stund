-- The ids clients and projects have in Tidig, for those that were imported
-- from there. They let a later import recognise something that was renamed
-- in Tidig, and tell which client an imported project belongs to.
ALTER TABLE clients ADD COLUMN tidig_id INTEGER;
ALTER TABLE projects ADD COLUMN tidig_id INTEGER;

CREATE UNIQUE INDEX idx_clients_tidig_id ON clients (tidig_id) WHERE tidig_id IS NOT NULL;
CREATE UNIQUE INDEX idx_projects_tidig_id ON projects (tidig_id) WHERE tidig_id IS NOT NULL;
