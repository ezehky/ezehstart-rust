//! The media libraries, the same screens in both workspaces: the rows decide what each account
//! sees, so nothing here is workspace-specific except the gate in front of the admin routes.

pub mod image_choices;
pub mod image_crops;
pub mod image_folders;
pub mod image_moves;
pub mod images;
pub mod video_choices;
pub mod video_folders;
pub mod video_moves;
pub mod videos;

use serde::Serialize;
use serde_json::{Value, json};

use crate::models::{GateAccess, User};

pub const IMAGE_GATE: &str = "content.image-library";
pub const VIDEO_GATE: &str = "content.video-library";
const PER_PAGE: u64 = 24;

#[laravel::query]
#[derive(Serialize)]
pub struct Filters {
    #[validate(max_length(100))]
    search: Option<String>,
    folder: Option<u64>,
    sort: Option<String>,
}

impl Filters {
    fn search(&self) -> Option<&str> {
        self.search
            .as_deref()
            .map(str::trim)
            .filter(|search| !search.is_empty())
    }

    /// An order nobody offered falls through to newest, so a hand-typed sort can't leave a grid unordered.
    fn sort(&self) -> Option<&str> {
        self.sort.as_deref()
    }
}

/// What the screen offers this account. A hidden control is a courtesy; each route checks again.
#[derive(Serialize)]
pub struct Abilities {
    create: bool,
    import: bool,
    modify: bool,
    delete: bool,
}

async fn abilities(viewer: &User, owner: Option<&User>, gate: &str) -> laravel::Result<Abilities> {
    // The member workspace isn't gated: a member manages their own library in full...
    if !viewer.is_admin() {
        return Ok(Abilities {
            create: owner.is_none(),
            import: false,
            modify: true,
            delete: true,
        });
    }

    let held = viewer.gate_map().await?.get(gate).copied().unwrap_or_default();

    Ok(Abilities {
        create: owner.is_none() && held.covers(GateAccess::Create),
        import: owner.is_none() && held.covers(GateAccess::Create),
        modify: held.covers(GateAccess::Modify),
        delete: held.covers(GateAccess::Full),
    })
}

fn owner_summary(owner: Option<&User>) -> Option<Value> {
    owner.map(|owner| json!({ "id": owner.id, "name": owner.name }))
}
