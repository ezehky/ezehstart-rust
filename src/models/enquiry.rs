use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

/// What a visitor is writing about. The case decides which follow-up fields the form offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum EnquiryType {
    #[default]
    General,
    Partnership,
    JobApplication,
}

impl EnquiryType {
    pub const ALL: [EnquiryType; 3] = [
        EnquiryType::General,
        EnquiryType::Partnership,
        EnquiryType::JobApplication,
    ];

    pub fn label(self) -> &'static str {
        match self {
            EnquiryType::General => "General",
            EnquiryType::Partnership => "Partnership",
            EnquiryType::JobApplication => "Job application",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            EnquiryType::General => "A question, or anything else",
            EnquiryType::Partnership => "Press, partnerships or collaborations",
            EnquiryType::JobApplication => "A role on our careers page",
        }
    }

    /// An application offers the open roles and a CV instead of the company field: somebody
    /// asking for a job is writing for themselves.
    pub fn asks_for_role(self) -> bool {
        self == EnquiryType::JobApplication
    }
}

/// Three states rather than read/unread: the question asked of this list is "has anyone picked
/// this up", and one opened but not answered is still waiting on somebody.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum EnquiryStatus {
    #[default]
    New,
    InReview,
    Closed,
}

impl EnquiryStatus {
    pub fn label(self) -> &'static str {
        match self {
            EnquiryStatus::New => "New",
            EnquiryStatus::InReview => "In review",
            EnquiryStatus::Closed => "Closed",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum CareerDepartment {
    Engineering,
    Design,
    Product,
    Marketing,
    Sales,
    Support,
    #[default]
    Operations,
    Finance,
    People,
}

impl CareerDepartment {
    pub const ALL: [CareerDepartment; 9] = [
        CareerDepartment::Engineering,
        CareerDepartment::Design,
        CareerDepartment::Product,
        CareerDepartment::Marketing,
        CareerDepartment::Sales,
        CareerDepartment::Support,
        CareerDepartment::Operations,
        CareerDepartment::Finance,
        CareerDepartment::People,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CareerDepartment::Engineering => "Engineering",
            CareerDepartment::Design => "Design",
            CareerDepartment::Product => "Product",
            CareerDepartment::Marketing => "Marketing",
            CareerDepartment::Sales => "Sales",
            CareerDepartment::Support => "Customer support",
            CareerDepartment::Operations => "Operations",
            CareerDepartment::Finance => "Finance",
            CareerDepartment::People => "People",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum EmploymentType {
    #[default]
    FullTime,
    PartTime,
    Contract,
    Internship,
}

impl EmploymentType {
    pub const ALL: [EmploymentType; 4] = [
        EmploymentType::FullTime,
        EmploymentType::PartTime,
        EmploymentType::Contract,
        EmploymentType::Internship,
    ];

    pub fn label(self) -> &'static str {
        match self {
            EmploymentType::FullTime => "Full-time",
            EmploymentType::PartTime => "Part-time",
            EmploymentType::Contract => "Contract",
            EmploymentType::Internship => "Internship",
        }
    }
}

#[model]
pub struct CareerOpening {
    pub id: u64,
    pub slug: String,
    pub title: String,
    pub department: CareerDepartment,
    pub team: Option<String>,
    pub location: String,
    pub employment_type: EmploymentType,
    pub summary: String,
    #[default]
    pub flow_order: u32,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl CareerOpening {
    pub fn active() -> Condition {
        CareerOpening::is_active.eq(true)
    }
}

#[factory(CareerOpening)]
pub struct CareerOpeningFactory;

impl CareerOpeningFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<CareerOpening> {
        create!(CareerOpening {
            slug: fake.unique().slug(),
            title: fake.sentence(),
            department: CareerDepartment::Engineering,
            location: "Remote",
            employment_type: EmploymentType::FullTime,
            summary: fake.sentence(),
            is_active: true,
        })
    }
}

#[model]
pub struct Enquirer {
    pub id: u64,
    pub name: String,
    pub email: String,
    pub cv_url: Option<String>,
    #[serde(skip)]
    pub cv_path: Option<String>,
    pub cv_name: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub enquiries: HasMany<Enquiry>,
}

#[model]
pub struct Enquiry {
    pub id: u64,
    pub enquirer_id: u64,
    pub career_opening_id: Option<u64>,
    pub cv_url: Option<String>,
    #[serde(skip)]
    pub cv_path: Option<String>,
    pub cv_name: Option<String>,
    pub company: Option<String>,
    pub description: String,
    pub ip_address: Option<String>,
    pub notified_at: Option<Timestamp>,
    pub enquiry_type: EnquiryType,
    #[default]
    pub status: EnquiryStatus,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub enquirer: BelongsTo<Enquirer>,
    #[belongs_to]
    pub career_opening: BelongsTo<Option<CareerOpening>>,
}

impl Enquiry {
    pub fn has_cv_file(&self) -> bool {
        self.cv_path.is_some()
    }
}
