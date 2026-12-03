-- Brands: exactly one default, and a version that goes up whenever the look (colours, fonts,
-- corners) changes, so frames made from an older version can be found.
ALTER TABLE brands ADD COLUMN is_default boolean NOT NULL DEFAULT false;
ALTER TABLE brands ADD COLUMN version int NOT NULL DEFAULT 1;
CREATE UNIQUE INDEX brands_one_default ON brands (is_default) WHERE is_default;
-- The oldest brand becomes the default if nobody has chosen one yet.
UPDATE brands SET is_default = true
WHERE id = (SELECT id FROM brands ORDER BY created_at LIMIT 1);

-- The brand version a frame's theme was copied from.
ALTER TABLE frames ADD COLUMN theme_brand_version int;
UPDATE frames SET theme_brand_version = (SELECT version FROM brands WHERE brands.id = frames.brand_id)
WHERE brand_id IS NOT NULL;

-- Built-in templates are read-only; everything else was saved by a user.
ALTER TABLE templates ADD COLUMN builtin boolean NOT NULL DEFAULT false;
ALTER TABLE templates ADD COLUMN updated_at timestamptz NOT NULL DEFAULT now();
UPDATE templates SET builtin = true WHERE brand_id IS NULL AND source_frame_id IS NULL;
