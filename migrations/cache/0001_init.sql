CREATE TABLE upstream_cache (
    id INTEGER PRIMARY KEY,
    key TEXT NOT NULL,
    format TEXT NOT NULL,
    body BLOB NOT NULL,
    status INTEGER NOT NULL,
    fetched_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL,
    content_type TEXT NOT NULL,
    headers TEXT NOT NULL,
    original_bytes INTEGER,
    UNIQUE (key, format)
);
CREATE INDEX upstream_cache_expires ON upstream_cache (expires_at);
