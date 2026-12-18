-- Each block holds up to 256 consecutive possible track IDs in one time bucket.
-- The store streams the old primary key in order, keeping one block in memory.
CREATE TABLE track_blocks (
    user_id INTEGER NOT NULL,
    lvl INTEGER NOT NULL,
    bucket INTEGER NOT NULL,
    block INTEGER NOT NULL,
    counts BLOB NOT NULL CHECK(length(counts) BETWEEN 2 AND 2560),
    PRIMARY KEY (user_id, lvl, bucket, block)
) WITHOUT ROWID;

-- pack track counts
DROP TABLE user_track_rollup;
