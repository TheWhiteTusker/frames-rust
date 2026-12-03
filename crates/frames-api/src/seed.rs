//! Development data: companies and brands to try the UI with.

use sqlx::PgPool;

fn palette(colours: [(&str, &str); 6]) -> Vec<frames_core::PaletteColor> {
    colours
        .into_iter()
        .map(|(name, hex)| frames_core::PaletteColor {
            id: uuid::Uuid::new_v4(),
            name: name.into(),
            hex: hex.into(),
        })
        .collect()
}

/// Development data: the companies and brands the UI is tried with. Safe to run repeatedly.
pub async fn dev_data(pool: &PgPool) -> Result<(), Box<dyn std::error::Error>> {
    let mut tx = pool.begin().await?;
    let companies = [
        (
            "White Tusker",
            "white-tusker",
            vec!["White Tusker", "Drava"],
        ),
        ("Lattice Lane", "lattice-lane", vec!["Lattice Lane"]),
    ];
    for (name, slug, brands) in companies {
        let company: uuid::Uuid =
            match sqlx::query_scalar("SELECT id FROM companies WHERE slug = $1")
                .bind(slug)
                .fetch_optional(&mut *tx)
                .await?
            {
                Some(id) => id,
                None => {
                    sqlx::query_scalar(
                        "INSERT INTO companies (name, slug) VALUES ($1,$2) RETURNING id",
                    )
                    .bind(name)
                    .bind(slug)
                    .fetch_one(&mut *tx)
                    .await?
                }
            };
        for brand in brands {
            let exists: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM brands WHERE company_id = $1 AND name = $2)",
            )
            .bind(company)
            .bind(brand)
            .fetch_one(&mut *tx)
            .await?;
            if exists {
                continue;
            }
            let colours = if brand == "Drava" {
                Some(palette([
                    ("Background", "#0b0d12"),
                    ("Surface", "#161a22"),
                    ("Text", "#f4f6f8"),
                    ("Muted", "#9aa5b1"),
                    ("Accent", "#92ff5f"),
                    ("Accent text", "#0b0d12"),
                ]))
            } else {
                None
            };
            crate::routes::brands::create_brand(&mut tx, company, brand, "", colours, None)
                .await
                .map_err(|e| e.message)?;
        }
        sqlx::query(
            "UPDATE companies SET default_brand_id = (SELECT b.id FROM brands b WHERE b.company_id = $1              ORDER BY b.created_at LIMIT 1) WHERE id = $1 AND default_brand_id IS NULL",
        )
        .bind(company)
        .execute(&mut *tx)
        .await?;
    }
    // Built-in templates belong to the White Tusker brand unless another has been set.
    sqlx::query(
        "INSERT INTO app_settings (key, value)
         SELECT 'builtin_template_brand_id', b.id::text FROM brands b
         JOIN companies c ON c.id = b.company_id
         WHERE b.name = 'White Tusker' AND c.name = 'White Tusker'
         ORDER BY b.created_at, b.id LIMIT 1
         ON CONFLICT (key) DO NOTHING",
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}
