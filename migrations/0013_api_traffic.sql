CREATE TABLE api_traffic (
    day INTEGER NOT NULL,
    account_id INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    requests INTEGER NOT NULL,
    ingress INTEGER NOT NULL,
    egress INTEGER NOT NULL,
    PRIMARY KEY (day, account_id)
) WITHOUT ROWID;
