use sqlx::PgPool;

struct Cat {
    name: &'static str,
    slug: &'static str,
    preset: &'static str,
    subs: &'static [&'static str],
}

const CATEGORIES: &[Cat] = &[
    Cat {
        name: "Electronics & Gadgets",
        slug: "electronics-gadgets",
        preset: "tech_dark",
        subs: &[
            "Smartphones & Tablets",
            "Audio & Headphones",
            "Smart Home & IoT",
            "Computer & Accessories",
            "Cameras & Drones",
            "Mobile Accessories",
        ],
    },
    Cat {
        name: "Fashion & Apparel",
        slug: "fashion-apparel",
        preset: "fashion_editorial",
        subs: &[
            "Men's Clothing",
            "Women's Clothing",
            "Bags & Luggage",
            "Shoes & Footwear",
            "Fashion Accessories",
        ],
    },
    Cat {
        name: "Beauty & Skincare",
        slug: "beauty-skincare",
        preset: "beauty_soft",
        subs: &[
            "Skincare",
            "Makeup",
            "Body Care",
            "Hair Care",
            "Beauty Tools",
        ],
    },
    Cat {
        name: "Health & Personal Care",
        slug: "health-personal-care",
        preset: "health_clean",
        subs: &[
            "Supplements & Vitamins",
            "Medical Devices",
            "Oral Care",
            "Feminine Care",
            "Fitness Equipment",
        ],
    },
    Cat {
        name: "Home & Living",
        slug: "home-living",
        preset: "home_warm",
        subs: &[
            "Bedding & Bath",
            "Furniture",
            "Home Decor",
            "Storage & Organization",
        ],
    },
    Cat {
        name: "Kitchen & Household",
        slug: "kitchen-household",
        preset: "home_warm",
        subs: &[
            "Cookware & Bakeware",
            "Kitchen Appliances",
            "Tableware & Dining",
            "Food Storage",
        ],
    },
    Cat {
        name: "Automotive",
        slug: "automotive",
        preset: "auto_carbon",
        subs: &[
            "Car Interior Accessories",
            "Car Exterior Accessories",
            "Car Care & Detailing",
            "Oils & Fluids",
        ],
    },
    Cat {
        name: "Sports & Outdoor",
        slug: "sports-outdoor",
        preset: "sports_energy",
        subs: &["Outdoor Gear", "Camping & Hiking", "Cycling", "Fishing"],
    },
    Cat {
        name: "Baby & Kids",
        slug: "baby-kids",
        preset: "neutral_studio",
        subs: &[
            "Baby Care",
            "Diapers & Wipes",
            "Baby Clothing",
            "Toys & Games",
            "Kids Education",
        ],
    },
    Cat {
        name: "Pet Supplies",
        slug: "pet-supplies",
        preset: "neutral_studio",
        subs: &[
            "Dog Supplies",
            "Cat Supplies",
            "Fish & Aquatic",
            "Pet Grooming",
        ],
    },
    Cat {
        name: "Food & Beverage",
        slug: "food-beverage",
        preset: "food_terracotta",
        subs: &[
            "Snacks",
            "Beverages",
            "Instant & Ready to Eat",
            "Coffee & Tea",
        ],
    },
    Cat {
        name: "Books & Education",
        slug: "books-education",
        preset: "neutral_studio",
        subs: &["Books", "Stationery", "Learning & Hobbies"],
    },
    Cat {
        name: "Toys & Hobbies",
        slug: "toys-hobbies",
        preset: "neutral_studio",
        subs: &[
            "Action Figures & Collectibles",
            "RC & Model Kits",
            "Board Games & Puzzles",
        ],
    },
    Cat {
        name: "Plants & Gardening",
        slug: "plants-gardening",
        preset: "botanical_green",
        subs: &["Indoor Plants", "Outdoor Plants", "Seeds & Bulbs"],
    },
    Cat {
        name: "General / Custom",
        slug: "general-custom",
        preset: "neutral_studio",
        subs: &[],
    },
];

#[path = "../migrate.rs"]
mod migrate;

#[tokio::main]
async fn main() {
    dotenvy::from_filename(".env").ok();
    let db_url = std::env::var("DATABASE_URL").expect("DATABASE_URL wajib diisi");
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(2)
        .connect(&db_url)
        .await
        .expect("koneksi DB gagal");

    migrate::run(&pool).await;
    seed(&pool).await;
    println!("seeder selesai.");
}

async fn seed(pool: &PgPool) {
    let email = std::env::var("SEED_OWNER_EMAIL").unwrap_or_else(|_| "owner@avia.local".into());
    let password = std::env::var("SEED_OWNER_PASSWORD").unwrap_or_else(|_| "change-me-now".into());
    let name = std::env::var("SEED_OWNER_NAME").unwrap_or_else(|_| "AVIA Owner".into());
    let hash = bcrypt::hash(&password, bcrypt::DEFAULT_COST).expect("hash gagal");
    let _ = sqlx::query("INSERT INTO users (name, email, password, role) VALUES ($1,$2,$3,'owner') ON CONFLICT (email) DO NOTHING")
        .bind(&name).bind(&email).bind(hash)
        .execute(pool).await;
    println!("user owner siap: {email}");

    let _ = sqlx::query("INSERT INTO ai_providers (slug,name,driver,base_url,is_active,is_default,connection_status,settings)
        VALUES ('openrouter','OpenRouter','openrouter','https://openrouter.ai/api/v1',true,true,'not_configured','{}'::jsonb),
               ('google_gemini','Google Gemini','google_gemini','https://generativelanguage.googleapis.com/v1beta',true,false,'not_configured','{}'::jsonb)
        ON CONFLICT DO NOTHING").execute(pool).await;
    println!("ai_providers default siap.");

    let mut roots = 0i64;
    let mut subs = 0i64;
    for (i, cat) in CATEGORIES.iter().enumerate() {
        let existing_root: Option<i64> = sqlx::query_scalar(
            "SELECT id FROM product_categories WHERE slug=$1 AND parent_id IS NULL ORDER BY id LIMIT 1",
        )
        .bind(cat.slug)
        .fetch_optional(pool)
        .await
        .expect("cek kategori root");
        let root_id: i64 = match existing_root {
            Some(id) => id,
            None => sqlx::query_scalar(
                "INSERT INTO product_categories (parent_id, name, slug, theme_preset, accent_color, sort_order, is_active)
                 VALUES (NULL,$1,$2,$3,'#00000000',$4,true) RETURNING id",
            )
            .bind(cat.name).bind(cat.slug).bind(cat.preset).bind(i as i32 * 10)
            .fetch_one(pool)
            .await
            .expect("insert kategori root"),
        };
        roots += 1;
        for (j, sub) in cat.subs.iter().enumerate() {
            let sub_slug = format!(
                "{}-{}",
                cat.slug,
                sub.to_lowercase()
                    .replace(' ', "-")
                    .replace('&', "and")
                    .replace(',', "")
            );
            let existing_sub: Option<i64> = sqlx::query_scalar(
                "SELECT id FROM product_categories WHERE slug=$1 AND parent_id=$2 LIMIT 1",
            )
            .bind(&sub_slug)
            .bind(root_id)
            .fetch_optional(pool)
            .await
            .expect("cek subkategori");
            if existing_sub.is_none() {
                let _ = sqlx::query(
                    "INSERT INTO product_categories (parent_id, name, slug, theme_preset, accent_color, sort_order, is_active)
                     VALUES ($1,$2,$3,$4,'#00000000',$5,true)",
                )
                .bind(root_id).bind(*sub).bind(&sub_slug).bind(cat.preset).bind(i as i32 * 10 + j as i32)
                .execute(pool).await;
            }
            subs += 1;
        }
    }
    println!("kategori: {roots} root, {subs} subkategori.");
}
