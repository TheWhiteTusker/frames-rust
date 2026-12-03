-- Where an imported picture was downloaded from (empty for uploads). `seed-media` skips what is
-- already here, and the built-in templates find their pictures by it. A list, because two addresses
-- can serve the same bytes and a file is stored once.
ALTER TABLE media ADD COLUMN source_urls text[] NOT NULL DEFAULT '{}';
