CREATE TABLE profile_requests (
    day INTEGER NOT NULL,
    account_id INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    profile TEXT NOT NULL COLLATE NOCASE,
    requests INTEGER NOT NULL,
    PRIMARY KEY (day, account_id, profile)
) WITHOUT ROWID;
