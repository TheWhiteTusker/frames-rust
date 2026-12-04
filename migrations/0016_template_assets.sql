-- Pictures that came in with an imported template belong to it: Media does not list them.
ALTER TABLE media ADD COLUMN template_asset boolean NOT NULL DEFAULT false;

-- The ones already imported (approved by the owner): the importer named them by hash.
UPDATE media SET template_asset = true
WHERE filename ~ '^[0-9a-f]{12}\.(png|jpg)$'
   OR filename IN ('Six TVs, one tablet preview.png', 'Three products preview.jpg');
