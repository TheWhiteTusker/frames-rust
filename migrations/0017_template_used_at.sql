-- When a saved template was last used to make a frame; "Your templates" lists those first.
ALTER TABLE templates ADD COLUMN used_at timestamptz;
