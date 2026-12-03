-- Address searches already asked of the geocoder, so each is only asked once.
CREATE TABLE geocode_cache (
    query      TEXT PRIMARY KEY,
    results    JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
