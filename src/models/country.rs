use laravel::db::Condition;
use laravel::model::{HasMany, model};
use laravel::time::Timestamp;

#[model]
pub struct Country {
    pub id: u64,
    pub name: String,
    pub iso2: String,
    pub iso3: Option<String>,
    pub phone_code: Option<String>,
    pub currency: Option<String>,
    pub currency_symbol: Option<String>,
    pub flag: Option<String>,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub regions: HasMany<Region>,
}

impl Country {
    pub fn active() -> Condition {
        Country::is_active.eq(true)
    }

    /// The name with its flag in front, for a picker or a profile line.
    pub fn label(&self) -> String {
        match &self.flag {
            Some(flag) => format!("{flag} {}", self.name),
            None => self.name.clone(),
        }
    }

    /// The dialling code as it is written, with the plus the column doesn't store.
    pub fn dial_code(&self) -> Option<String> {
        self.phone_code
            .as_deref()
            .filter(|code| !code.is_empty())
            .map(|code| format!("+{}", code.trim_start_matches('+')))
    }
}

/// A state or region inside a country, for whatever a project hangs on a place.
#[model]
pub struct Region {
    pub id: u64,
    pub country_id: u64,
    pub name: String,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Region {
    pub fn active() -> Condition {
        Region::is_active.eq(true)
    }
}
