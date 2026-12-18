use laravel::db::Condition;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

/// Where on the site a group of questions is shown. A second group is a case here; the admin
/// screen and the public section walk `ALL`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum FaqType {
    #[default]
    General,
}

impl FaqType {
    pub const ALL: [FaqType; 1] = [FaqType::General];

    pub fn title(self) -> &'static str {
        match self {
            FaqType::General => "General questions",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            FaqType::General => "Shown in the FAQ section of the landing page, in the order set here.",
        }
    }
}

#[model]
pub struct Faq {
    pub id: u64,
    #[default]
    pub faq_type: FaqType,
    pub question: String,
    /// Sanitised on the way in, so it's safe to render unescaped.
    pub answer: String,
    #[default]
    pub flow_order: u32,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Faq {
    pub fn is_shown() -> Condition {
        Faq::is_active.eq(true)
    }

    /// The questions a visitor sees, in the order set; id breaks ties so the order is stable.
    pub async fn shown(faq_type: FaqType) -> laravel::Result<Vec<Faq>> {
        Faq::query()
            .filter(Faq::faq_type.eq(faq_type) & Faq::is_shown())
            .order_by(Faq::flow_order)
            .order_by(Faq::id)
            .get()
            .await
    }

    pub fn label(&self) -> String {
        match self.question.chars().count() > 60 {
            true => format!("{}…", self.question.chars().take(60).collect::<String>()),
            false => self.question.clone(),
        }
    }
}

#[factory(Faq)]
pub struct FaqFactory;

impl FaqFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Faq> {
        create!(Faq {
            question: format!("{}?", fake.sentence()),
            answer: "<p>Yes.</p>",
            is_active: true,
        })
    }

    pub fn hidden(self) -> Self {
        self.state(|faq, _| faq.is_active(false))
    }

    pub fn at(self, order: u32) -> Self {
        self.state(move |faq, _| faq.flow_order(order))
    }
}
