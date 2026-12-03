-- Companies only group brands. Frames, templates and media are no longer scoped to a company: a
-- frame's company is derived (frame -> brand -> company), and a frame may have no brand at all.

ALTER TABLE frames DROP COLUMN company_id;
ALTER TABLE templates DROP COLUMN company_id;

-- Media was unique per company; it is global again. The same file uploaded by two companies is
-- merged into the oldest row, and everything pointing at the others is redirected first.
DO $$
DECLARE
    dup record;
BEGIN
    FOR dup IN
        SELECT m.id AS gone,
               (SELECT k.id FROM media k WHERE k.sha256 = m.sha256 ORDER BY k.created_at, k.id LIMIT 1) AS keep
        FROM media m
    LOOP
        IF dup.gone <> dup.keep THEN
            UPDATE frames SET thumbnail_media_id = dup.keep WHERE thumbnail_media_id = dup.gone;
            UPDATE templates SET preview_media_id = dup.keep WHERE preview_media_id = dup.gone;
            UPDATE companies SET logo_media_id = dup.keep WHERE logo_media_id = dup.gone;
            UPDATE frames SET content = replace(content::text, dup.gone::text, dup.keep::text)::jsonb
                WHERE content::text LIKE '%' || dup.gone::text || '%';
            UPDATE templates SET content = replace(content::text, dup.gone::text, dup.keep::text)::jsonb
                WHERE content::text LIKE '%' || dup.gone::text || '%';
            UPDATE brands SET logos = replace(logos::text, dup.gone::text, dup.keep::text)::jsonb
                WHERE logos::text LIKE '%' || dup.gone::text || '%';
            DELETE FROM media WHERE id = dup.gone;
        END IF;
    END LOOP;
END $$;

ALTER TABLE media DROP COLUMN company_id;
ALTER TABLE media ADD CONSTRAINT media_sha256_key UNIQUE (sha256);

-- A frame without a brand has no theme to follow.
ALTER TABLE frames ALTER COLUMN theme_snapshot DROP NOT NULL;
