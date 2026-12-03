-- Frames keep their own copy of the theme, so deleting a brand just detaches them.
ALTER TABLE frames DROP CONSTRAINT frames_brand_id_fkey;
ALTER TABLE frames ADD CONSTRAINT frames_brand_id_fkey
    FOREIGN KEY (brand_id) REFERENCES brands(id) ON DELETE SET NULL;

-- A brand's own templates go with it (they must not turn into templates for everyone).
ALTER TABLE templates DROP CONSTRAINT templates_brand_id_fkey;
ALTER TABLE templates ADD CONSTRAINT templates_brand_id_fkey
    FOREIGN KEY (brand_id) REFERENCES brands(id) ON DELETE CASCADE;
