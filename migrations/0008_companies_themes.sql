-- Company -> Brand -> Theme.
--
-- A company has brands; a brand has an identity (palette, logos, fonts) and one or more themes.
-- Exactly one default at each level: companies.default_brand_id and brands.default_theme_id. Those
-- point at rows that point back, so the foreign keys are checked at commit.

CREATE TABLE companies (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    name             text NOT NULL,
    slug             text NOT NULL UNIQUE,
    logo_media_id    uuid REFERENCES media(id) ON DELETE SET NULL,
    default_brand_id uuid,
    -- Maps to Nex's organisation later.
    external_ref     text,
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now()
);

ALTER TABLE brands
    ADD COLUMN company_id       uuid REFERENCES companies(id),
    ADD COLUMN palette          jsonb NOT NULL DEFAULT '[]',
    ADD COLUMN logos            jsonb NOT NULL DEFAULT '[]',
    ADD COLUMN fonts            jsonb NOT NULL DEFAULT '{}',
    ADD COLUMN default_theme_id uuid;

CREATE TABLE brand_themes (
    id         uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    brand_id   uuid NOT NULL REFERENCES brands(id) ON DELETE CASCADE,
    name       text NOT NULL,
    tokens     jsonb NOT NULL DEFAULT '{}',
    version    int NOT NULL DEFAULT 1,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX brand_themes_brand ON brand_themes (brand_id);

ALTER TABLE companies
    ADD CONSTRAINT companies_default_brand FOREIGN KEY (default_brand_id)
    REFERENCES brands(id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE brands
    ADD CONSTRAINT brands_default_theme FOREIGN KEY (default_theme_id)
    REFERENCES brand_themes(id) DEFERRABLE INITIALLY DEFERRED;

ALTER TABLE frames
    ADD COLUMN company_id     uuid REFERENCES companies(id),
    ADD COLUMN theme_id       uuid REFERENCES brand_themes(id) ON DELETE SET NULL,
    ADD COLUMN theme_version  int,
    -- The resolved theme at the time it was applied. Frames render from this, never the live theme.
    ADD COLUMN theme_snapshot jsonb;
ALTER TABLE templates ADD COLUMN company_id uuid REFERENCES companies(id);
ALTER TABLE media     ADD COLUMN company_id uuid REFERENCES companies(id);

-- ---- Existing data: one company, every brand's colours and fonts become a "Default" theme ----
DO $$
DECLARE
    c uuid;
    b record;
    bid uuid;
    ids uuid[];
    t uuid;
BEGIN
    INSERT INTO companies (name, slug) VALUES ('White Tusker', 'white-tusker') RETURNING id INTO c;
    UPDATE brands SET company_id = c;
    UPDATE frames SET company_id = c;
    UPDATE media SET company_id = c;
    UPDATE templates SET company_id = c WHERE NOT builtin;

    FOR b IN SELECT * FROM brands LOOP
        ids := ARRAY(SELECT gen_random_uuid() FROM generate_series(1, 6));
        UPDATE brands SET
            palette = jsonb_build_array(
                jsonb_build_object('id', ids[1], 'name', 'Background',  'hex', b.background),
                jsonb_build_object('id', ids[2], 'name', 'Surface',     'hex', b.surface),
                jsonb_build_object('id', ids[3], 'name', 'Text',        'hex', b.text),
                jsonb_build_object('id', ids[4], 'name', 'Muted',       'hex', b.muted),
                jsonb_build_object('id', ids[5], 'name', 'Accent',      'hex', b.accent),
                jsonb_build_object('id', ids[6], 'name', 'Accent text', 'hex', b.accent_text)),
            fonts = jsonb_build_object('heading', b.heading_font, 'body', b.body_font),
            logos = CASE WHEN b.logo_media_id IS NULL THEN '[]'::jsonb
                         ELSE jsonb_build_array(jsonb_build_object('name', 'Default', 'media', b.logo_media_id)) END
        WHERE id = b.id;

        INSERT INTO brand_themes (brand_id, name, tokens) VALUES (
            b.id, 'Default',
            jsonb_build_object(
                'background',  jsonb_build_object('palette', ids[1]),
                'surface',     jsonb_build_object('palette', ids[2]),
                'text',        jsonb_build_object('palette', ids[3]),
                'muted',       jsonb_build_object('palette', ids[4]),
                'accent',      jsonb_build_object('palette', ids[5]),
                'accent_text', jsonb_build_object('palette', ids[6]),
                'radius',      b.radius,
                'logo',        CASE WHEN b.logo_media_id IS NULL THEN '' ELSE 'Default' END))
        RETURNING id INTO t;
        UPDATE brands SET default_theme_id = t WHERE id = b.id;

        -- Frames made from this brand start up to date (version 1) on its default theme.
        UPDATE frames SET theme_id = t, theme_version = 1 WHERE brand_id = b.id;
    END LOOP;

    -- A company always has at least one brand.
    IF NOT EXISTS (SELECT 1 FROM brands WHERE company_id = c) THEN
        ids := ARRAY(SELECT gen_random_uuid() FROM generate_series(1, 6));
        INSERT INTO brands (company_id, name, background, surface, text, muted, accent, accent_text,
                            heading_font, body_font, palette, fonts) VALUES (
            c, 'White Tusker', '#101418', '#1b2128', '#f4f6f8', '#9aa5b1', '#4da3ff', '#08121c',
            'Archivo', 'Inter',
            jsonb_build_array(
                jsonb_build_object('id', ids[1], 'name', 'Background',  'hex', '#101418'),
                jsonb_build_object('id', ids[2], 'name', 'Surface',     'hex', '#1b2128'),
                jsonb_build_object('id', ids[3], 'name', 'Text',        'hex', '#f4f6f8'),
                jsonb_build_object('id', ids[4], 'name', 'Muted',       'hex', '#9aa5b1'),
                jsonb_build_object('id', ids[5], 'name', 'Accent',      'hex', '#4da3ff'),
                jsonb_build_object('id', ids[6], 'name', 'Accent text', 'hex', '#08121c')),
            jsonb_build_object('heading', 'Archivo', 'body', 'Inter'))
        RETURNING id INTO bid;
        INSERT INTO brand_themes (brand_id, name, tokens) VALUES (
            bid, 'Default',
            jsonb_build_object(
                'background',  jsonb_build_object('palette', ids[1]),
                'surface',     jsonb_build_object('palette', ids[2]),
                'text',        jsonb_build_object('palette', ids[3]),
                'muted',       jsonb_build_object('palette', ids[4]),
                'accent',      jsonb_build_object('palette', ids[5]),
                'accent_text', jsonb_build_object('palette', ids[6])))
        RETURNING id INTO t;
        UPDATE brands SET default_theme_id = t WHERE id = bid;
    END IF;

    UPDATE frames SET theme_snapshot = content -> 'theme';
    UPDATE companies SET default_brand_id = COALESCE(
        (SELECT id FROM brands WHERE company_id = c AND is_default LIMIT 1),
        (SELECT id FROM brands WHERE company_id = c ORDER BY created_at LIMIT 1));
END $$;

-- Check the deferred default pointers now, before the table changes below.
SET CONSTRAINTS ALL IMMEDIATE;

ALTER TABLE brands DROP COLUMN background, DROP COLUMN surface, DROP COLUMN text, DROP COLUMN muted,
    DROP COLUMN accent, DROP COLUMN accent_text, DROP COLUMN heading_font, DROP COLUMN body_font,
    DROP COLUMN radius, DROP COLUMN logo_media_id, DROP COLUMN version;
DROP INDEX IF EXISTS brands_one_default;
ALTER TABLE brands DROP COLUMN is_default;
ALTER TABLE frames DROP COLUMN theme_brand_version;

ALTER TABLE brands ALTER COLUMN company_id SET NOT NULL;
ALTER TABLE frames ALTER COLUMN company_id SET NOT NULL;
ALTER TABLE media  ALTER COLUMN company_id SET NOT NULL;
CREATE INDEX brands_company ON brands (company_id);
CREATE INDEX frames_company ON frames (company_id);
CREATE INDEX media_company ON media (company_id);
CREATE INDEX templates_company ON templates (company_id);

-- The same file can be uploaded by two companies; each keeps its own copy of the row.
ALTER TABLE media DROP CONSTRAINT media_sha256_key;
ALTER TABLE media ADD CONSTRAINT media_company_sha256 UNIQUE (company_id, sha256);
