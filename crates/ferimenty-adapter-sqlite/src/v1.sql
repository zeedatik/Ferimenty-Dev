
CREATE TABLE projects (
    id            TEXT PRIMARY KEY,
    version       INTEGER NOT NULL,
    nombre        TEXT NOT NULL,
    estado        TEXT NOT NULL,
    actualizado_us INTEGER NOT NULL,
    doc           TEXT NOT NULL
);
CREATE INDEX idx_projects_updated ON projects(actualizado_us DESC);
CREATE TABLE jobs (
    id         TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    status     TEXT NOT NULL,
    creado_us  INTEGER NOT NULL,
    doc        TEXT NOT NULL
);
CREATE INDEX idx_jobs_project ON jobs(project_id, creado_us DESC);
CREATE TABLE events (
    project_id TEXT NOT NULL,
    seq        INTEGER NOT NULL,
    ts_us      INTEGER NOT NULL,
    doc        TEXT NOT NULL,
    PRIMARY KEY (project_id, seq)
) WITHOUT ROWID;
