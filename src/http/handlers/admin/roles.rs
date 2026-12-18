use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::str::Str;
use laravel::validation::invalid;
use serde_json::json;

use crate::models::{ADMIN_GATES, ActivityAction, ActivityLog, GateMap, Role, User};

#[laravel::input]
#[validate(authenticated)]
pub struct RoleForm {
    #[validate(required, max_length(100))]
    name: String,
    #[validate(max_length(255))]
    description: Option<String>,
    #[serde(default)]
    gates: GateMap,
    #[serde(default = "active_by_default")]
    is_active: bool,
}

fn active_by_default() -> bool {
    true
}

pub async fn index() -> laravel::Result<Page> {
    let roles = Role::query().with_count(Role::users).order_by(Role::name).get().await?;

    Ok(inertia::render("admin/roles/Index", props! { roles }))
}

pub async fn create() -> Page {
    inertia::render(
        "admin/roles/Form",
        props! { role => None::<Role>, catalogue => catalogue() },
    )
}

pub async fn store(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<RoleForm>().await?;
    let slug = form.name.slug();

    if slug.is_empty() || Role::query().filter(Role::slug.eq(&slug)).exists().await? {
        invalid!(name => "A role with this name already exists.");
    }

    let role = create!(Role {
        name: &form.name,
        slug,
        description: form.description.clone(),
        gates: known_gates(form.gates.clone()),
        is_active: form.is_active,
    })
    .await?;

    ActivityLog::entry(ActivityAction::RoleCreate, format!("Created the {} role.", role.name))
        .by(&admin)
        .on("role", role.id)
        .from(&request)
        .save()
        .await?;

    Ok(redirect!(index).with("status", "Role created."))
}

pub async fn edit(role: Role) -> Page {
    inertia::render("admin/roles/Form", props! { role, catalogue => catalogue() })
}

pub async fn update(
    Authenticated(admin): Authenticated<User>,
    mut role: Role,
    request: Request,
) -> laravel::Result<Redirect> {
    let form = request.validate::<RoleForm>().await?;
    let original = json!({ "name": role.name, "is_active": role.is_active, "gates": role.gate_map() });

    // A protected role is where the last full-access administrator stands, so only its wording changes...
    if role.is_protected {
        update!(role {
            description: form.description.clone()
        })
        .await?;
    } else {
        update!(role {
            name: &form.name,
            description: form.description.clone(),
            gates: known_gates(form.gates.clone()),
            is_active: form.is_active,
        })
        .await?;
    }

    ActivityLog::entry(ActivityAction::RoleUpdate, format!("Updated the {} role.", role.name))
        .by(&admin)
        .on("role", role.id)
        .changes(
            original,
            json!({ "name": role.name, "is_active": role.is_active, "gates": role.gate_map() }),
        )
        .from(&request)
        .save()
        .await?;

    Ok(redirect!(index).with("status", "Role saved."))
}

pub async fn destroy(
    Authenticated(admin): Authenticated<User>,
    role: Role,
    request: Request,
) -> laravel::Result<Redirect> {
    laravel::abort_if(role.is_protected, 403)?;

    if role.users().count().await? > 0 {
        return Ok(Redirect::back().with("status", "Take this role off everyone who holds it before deleting it."));
    }

    let (name, id) = (role.name.clone(), role.id);

    role.delete().await?;

    ActivityLog::entry(ActivityAction::RoleDelete, format!("Deleted the {name} role."))
        .by(&admin)
        .on("role", id)
        .from(&request)
        .save()
        .await?;

    Ok(redirect!(index).with("status", "Role deleted."))
}

fn catalogue() -> serde_json::Value {
    ADMIN_GATES
        .iter()
        .map(|(key, label)| json!({ "key": key, "label": label }))
        .collect()
}

/// Only keys the workspace actually has, so a crafted form can't store gates nothing reads.
fn known_gates(gates: GateMap) -> GateMap {
    gates
        .into_iter()
        .filter(|(key, _)| ADMIN_GATES.iter().any(|(known, _)| known == key))
        .collect()
}
