-- Built-in templates are defined in frames-core (builtin.rs), not stored. This removes the rows that
-- earlier migrations and the start-up seeding created. The template brand setting from 0011 stays.
DELETE FROM templates WHERE builtin;
