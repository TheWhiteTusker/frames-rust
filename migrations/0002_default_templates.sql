-- Plain default looks, available to everyone (brand_id is null).
INSERT INTO templates (name, kind, main_type, content) VALUES
    ('Plain timeline', 'interactive', 'timeline',
     '{"width":1920,"height":1080,"main":{"kind":"timeline"}}'),
    ('Plain showcase', 'interactive', 'showcase',
     '{"width":1920,"height":1080,"main":{"kind":"showcase"}}');
