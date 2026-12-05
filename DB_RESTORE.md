# Loading the Frames database into Neon

Dump taken 2026-12-05 from PostgreSQL 16.16. You get two files (sent privately, not in git):

| File | Size | Use |
| --- | --- | --- |
| `db_backup.dump` | 29.9 MB | **Use this one**, with `pg_restore` |
| `db_backup.sql` | 60.7 MB | Fallback only, with `psql` |

SHA-256:

```text
4e6a24b9a7ea044d68451f85a91b8d405e4165b1210271765459937fc5675bdd  db_backup.dump
53fffb7869cdc2fc28c1dab55ace5433ccf3e870478b83341929be632bb2b422  db_backup.sql
```

## Before you start

- Create an **empty** database in Neon. Postgres 17 or newer is the safe choice.
- Your `pg_restore` must be version 16 or newer, and not newer than the Neon server's major version.
- Copy the **direct** connection string (not the `-pooler` one) and make sure it ends with
  `?sslmode=require` (it may already have other settings after that; keep them).

## Restore (main method)

```powershell
pg_restore --no-owner --no-privileges --exit-on-error --single-transaction -d "<NEON_CONNECTION_STRING>" db_backup.dump
```

No Postgres tools installed? With Docker, from the folder holding the dump:

```powershell
docker run --rm -v "${PWD}:/dump" postgres:17 pg_restore --no-owner --no-privileges --exit-on-error --single-transaction -d "<NEON_CONNECTION_STRING>" /dump/db_backup.dump
```

### Fallback, only if `pg_restore` cannot be used

Do not run this after a successful `pg_restore`.

```powershell
psql "<NEON_CONNECTION_STRING>" -v ON_ERROR_STOP=1 --single-transaction -f db_backup.sql
```

`psql` must be 16.10+ or 17.6+, because the file starts with `\restrict`. The Neon web SQL editor
cannot run it.

Both files were restored into an empty local PostgreSQL 16 on 2026-12-05 and matched the row counts
below. Neither has been tried on Neon.

## Check the row counts

> **Warning: compare the row counts BEFORE you start the app.** On startup (and every hour after) the
> app deletes media that nothing uses and is more than a day old. Once it has run, a lower `media`
> count no longer tells you whether the restore was complete.

```sql
SELECT '_sqlx_migrations' t, count(*) FROM _sqlx_migrations
UNION ALL SELECT 'app_settings', count(*) FROM app_settings
UNION ALL SELECT 'brand_themes', count(*) FROM brand_themes
UNION ALL SELECT 'brands', count(*) FROM brands
UNION ALL SELECT 'companies', count(*) FROM companies
UNION ALL SELECT 'frames', count(*) FROM frames
UNION ALL SELECT 'geocode_cache', count(*) FROM geocode_cache
UNION ALL SELECT 'media', count(*) FROM media
UNION ALL SELECT 'publications', count(*) FROM publications
UNION ALL SELECT 'templates', count(*) FROM templates;
```

| Table | Rows |
| --- | --- |
| _sqlx_migrations | 17 |
| app_settings | 2 |
| brand_themes | 3 |
| brands | 3 |
| companies | 2 |
| frames | 35 (13 live, 22 deleted) |
| geocode_cache | 17 |
| media | 134 |
| publications | 4 |
| templates | 5 |

## Point the app at Neon

1. **Pull the latest code first** (`git pull` on `master`). It must include the TLS fix: the root
   `Cargo.toml` lists `"tls-rustls-ring-webpki"` in the `sqlx` features. Without it the app cannot
   connect to Neon.
2. Check that your row counts matched (above).
3. Copy `.env.example` to `.env` and set:

   ```text
   DATABASE_URL=<NEON_CONNECTION_STRING>
   FRAMES_SEED=0
   ```

   `FRAMES_SEED=0` stops debug builds adding development companies and brands.
4. `cargo run -p frames-api`, then open http://127.0.0.1:3000/frames. See `README.md` for building
   the web apps.

## Migrations and seeds

- **Migrations:** nothing to run. The dump holds the schema and the record of migrations 0001–0017.
  The app checks them at every start and applies only newer ones. Do not edit files in `migrations/`.
- **Seeds:** none. Do not run `seed-media` or `seed-demo`.

## Good to know

- Pictures and videos are stored in the database, so there are no media files to copy.
- **Do not run `cargo test` with `DATABASE_URL` pointing at Neon.** Tests create their own databases
  on whatever server that is. `scripts/smoke.ps1` is meant for the local database too.

## Maps

The map data is **not** in the dump and not in git (about 5.3 GB). Saved map pictures show without
it; you only need it to add or change a map in the editor.

On the owner's machine it is in `J:\Shrutha\Github\frames-rust\data\maps\`:

| Item | Size |
| --- | --- |
| `india.pmtiles` (India to street level) | 5.3 GB |
| `world.pmtiles` (whole world, low detail) | 45 MB |
| `fonts\` (map lettering) | about 6 MB |

Ways to get it:

- **Copy the folder (simplest):** the owner copies the whole `data\maps` folder to a USB drive, or
  uploads it to a private cloud drive and sends you the link.
- **Download it yourself:** follow "Maps" in `README.md` (needs the `pmtiles` tool and a recent build
  date). That gets the two `.pmtiles` files but not `fonts\`, so still copy that folder.

Put the files in `data/maps/` inside your copy of the project, then restart the app.
