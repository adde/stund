CREATE TABLE clients (
    id         INTEGER PRIMARY KEY,
    name       TEXT    NOT NULL UNIQUE CHECK (length(trim(name)) > 0),
    archived   INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    created_at INTEGER NOT NULL
);

CREATE TABLE projects (
    id         INTEGER PRIMARY KEY,
    client_id  INTEGER NOT NULL REFERENCES clients(id) ON DELETE RESTRICT,
    name       TEXT    NOT NULL CHECK (length(trim(name)) > 0),
    color      TEXT    NOT NULL,
    archived   INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    created_at INTEGER NOT NULL,
    UNIQUE (client_id, name)
);

CREATE TABLE activities (
    id         INTEGER PRIMARY KEY,
    name       TEXT    NOT NULL UNIQUE CHECK (length(trim(name)) > 0),
    archived   INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    created_at INTEGER NOT NULL
);

CREATE TABLE time_entries (
    id          INTEGER PRIMARY KEY,
    project_id  INTEGER REFERENCES projects(id)   ON DELETE RESTRICT,
    activity_id INTEGER REFERENCES activities(id) ON DELETE RESTRICT,
    ticket      TEXT    NOT NULL DEFAULT '',
    description TEXT    NOT NULL DEFAULT '',
    start_ts    INTEGER NOT NULL,
    end_ts      INTEGER,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL,
    CHECK (end_ts IS NULL OR end_ts >= start_ts)
);

CREATE INDEX idx_time_entries_start   ON time_entries (start_ts);
CREATE INDEX idx_time_entries_project ON time_entries (project_id);

-- At most one running entry: every row in this partial index has the key 1.
CREATE UNIQUE INDEX idx_time_entries_single_running
    ON time_entries ((end_ts IS NULL)) WHERE end_ts IS NULL;

CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) WITHOUT ROWID;

-- Seed data
INSERT INTO activities (name, created_at) VALUES
    ('Programmering', CAST(strftime('%s', 'now') AS INTEGER)),
    ('Möte',          CAST(strftime('%s', 'now') AS INTEGER));

INSERT INTO settings (key, value)
    SELECT 'default_activity_id', CAST(id AS TEXT) FROM activities WHERE name = 'Programmering';
