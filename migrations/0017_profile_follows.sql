-- NULL belongs to the instance. A personal follow belongs to one account.
CREATE TABLE profile_follows (
    account_id INTEGER REFERENCES accounts(id) ON DELETE CASCADE,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    UNIQUE (account_id, user_id)
);
CREATE UNIQUE INDEX instance_follows ON profile_follows(user_id) WHERE account_id IS NULL;
CREATE INDEX profile_followers ON profile_follows(user_id);

INSERT INTO profile_follows (user_id)
SELECT id FROM users WHERE id IN (
    SELECT CAST(value AS INTEGER) FROM settings WHERE key GLOB 'follow:*'
);
DELETE FROM settings WHERE key GLOB 'follow:*';

-- Several requests can arrive in the same second.
CREATE TABLE profile_attempts (
    account_id INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    attempted_at INTEGER NOT NULL
);
CREATE INDEX profile_attempts_by_account ON profile_attempts(account_id, attempted_at);
