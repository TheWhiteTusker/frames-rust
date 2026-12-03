-- Settings for the whole app. `template_preview_brand_id` is the brand built-in templates are shown
-- in (and that a frame made from a template gets when no brand is chosen).
CREATE TABLE app_settings (
    key   text PRIMARY KEY,
    value text NOT NULL
);

-- It starts as White Tusker's Drava (the oldest one, if there is more than one). A fresh database
-- has no brands yet; the development seed sets it there.
INSERT INTO app_settings (key, value)
SELECT 'template_preview_brand_id', b.id::text
FROM brands b JOIN companies c ON c.id = b.company_id
WHERE b.name = 'Drava' AND c.name = 'White Tusker'
ORDER BY b.created_at, b.id
LIMIT 1;

-- Some databases hold the seeded timeline styles as user templates; they are built in.
UPDATE templates SET builtin = true
WHERE brand_id IS NULL AND source_frame_id IS NULL
  AND name IN ('Chain timeline', 'Tab cards timeline', 'Road timeline', 'Pins timeline',
               'Journey timeline', 'Honeycomb timeline', 'Branches timeline', 'Wave timeline');
