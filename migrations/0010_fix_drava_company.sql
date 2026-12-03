-- Drava belongs to White Tusker. Move it if it ended up in another company, and keep the old
-- company's default brand valid (the dev seed adds a "Lattice Lane" brand if it is left empty).
DO $$
DECLARE
    wt uuid;
    d record;
BEGIN
    SELECT id INTO wt FROM companies WHERE slug = 'white-tusker';
    IF wt IS NULL THEN
        RETURN;
    END IF;
    FOR d IN SELECT id, company_id FROM brands WHERE name = 'Drava' AND company_id <> wt LOOP
        UPDATE brands SET company_id = wt WHERE id = d.id;
        UPDATE companies SET default_brand_id =
            (SELECT b.id FROM brands b WHERE b.company_id = d.company_id ORDER BY b.created_at LIMIT 1)
            WHERE id = d.company_id AND default_brand_id = d.id;
    END LOOP;
END $$;
