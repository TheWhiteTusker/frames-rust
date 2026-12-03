-- Every template has a brand and a theme. Built-ins belong to the brand in the setting
-- `builtin_template_brand_id`, which starts as White Tusker's "White Tusker" brand (the oldest, if
-- there is more than one) and replaces `template_preview_brand_id`. A fresh database has no brands
-- yet; the development seed sets it there.
ALTER TABLE templates ADD COLUMN theme_id uuid REFERENCES brand_themes(id) ON DELETE SET NULL;

INSERT INTO app_settings (key, value)
SELECT 'builtin_template_brand_id', b.id::text
FROM brands b JOIN companies c ON c.id = b.company_id
WHERE b.name = 'White Tusker' AND c.name = 'White Tusker'
ORDER BY b.created_at, b.id
LIMIT 1;

DELETE FROM app_settings WHERE key = 'template_preview_brand_id';

-- Templates saved for "any brand" go to that brand; every template gets its brand's default theme.
UPDATE templates SET brand_id =
    (SELECT value::uuid FROM app_settings WHERE key = 'builtin_template_brand_id')
WHERE brand_id IS NULL;
UPDATE templates t SET theme_id = b.default_theme_id FROM brands b WHERE b.id = t.brand_id;
