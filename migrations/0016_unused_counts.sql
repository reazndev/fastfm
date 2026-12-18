-- Ties are sorted by name at read time. No query uses the per-ID tie counts.
DROP TABLE user_artist_tie;
DROP TABLE user_album_tie;
DROP TABLE user_track_tie;

-- Artist remaps follow tracks.artist_id and the covering scrobbles_track index.
DROP INDEX scrobbles_artist;
