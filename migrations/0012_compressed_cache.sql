-- NULL identifies uncompressed rows, including entries written before this migration.
ALTER TABLE upstream_cache ADD COLUMN original_bytes INTEGER;
