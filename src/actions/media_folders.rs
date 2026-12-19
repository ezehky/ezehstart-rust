//! What the image and video libraries share about folders. Each library keeps its own tables
//! (a folder of banners has nothing to say about videos), but a tree is a tree.

use std::collections::BTreeMap;

use laravel::prelude::*;
use serde::Serialize;

use crate::models::{ImageFolder, MediaVisibility, UserType, VideoFolder};

/// One folder as a library screen shows it, `label` indented by depth for a select.
#[derive(Clone, Debug, Serialize)]
pub struct FolderSummary {
    pub id: u64,
    pub label: String,
    pub name: String,
    pub parent_id: Option<u64>,
    pub shared: bool,
    pub visibility: MediaVisibility,
    pub visible_to_type: Option<UserType>,
}

impl From<&ImageFolder> for FolderSummary {
    fn from(folder: &ImageFolder) -> Self {
        FolderSummary {
            id: folder.id,
            label: folder.name.clone(),
            name: folder.name.clone(),
            parent_id: folder.parent_id,
            shared: folder.is_shared(),
            visibility: folder.visibility,
            visible_to_type: folder.visible_to_type,
        }
    }
}

impl From<&VideoFolder> for FolderSummary {
    fn from(folder: &VideoFolder) -> Self {
        FolderSummary {
            id: folder.id,
            label: folder.name.clone(),
            name: folder.name.clone(),
            parent_id: folder.parent_id,
            shared: folder.is_shared(),
            visibility: folder.visibility,
            visible_to_type: folder.visible_to_type,
        }
    }
}

/// The folders in tree order, depth-first and by name, each label indented by its depth.
pub fn tree(mut folders: Vec<FolderSummary>) -> Vec<FolderSummary> {
    folders.sort_by_key(|folder| folder.name.to_lowercase());

    let ids: Vec<u64> = folders.iter().map(|folder| folder.id).collect();
    let mut children: BTreeMap<Option<u64>, Vec<&FolderSummary>> = BTreeMap::new();

    // A parent this account can't browse would strand its children, so they show at the top...
    for folder in &folders {
        let parent = folder.parent_id.filter(|id| ids.contains(id));
        children.entry(parent).or_default().push(folder);
    }

    let mut ordered = Vec::with_capacity(folders.len());
    let mut stack: Vec<(&FolderSummary, usize)> = children
        .get(&None)
        .into_iter()
        .flatten()
        .rev()
        .map(|folder| (*folder, 0))
        .collect();

    // The depth guard stops a hand-edited cycle from looping forever...
    while let Some((folder, depth)) = stack.pop() {
        ordered.push(FolderSummary {
            label: format!("{}{}", "— ".repeat(depth), folder.name),
            ..folder.clone()
        });

        if depth < 10 {
            let nested = children.get(&Some(folder.id)).into_iter().flatten().rev();
            stack.extend(nested.map(|child| (*child, depth + 1)));
        }
    }

    ordered
}

/// The key that keeps sibling names unique, so "Trips" and "trips" are one folder.
pub fn slug(name: &str) -> String {
    match name.slug() {
        slug if slug.is_empty() => name.to_lowercase(),
        slug => slug,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(id: u64, parent_id: Option<u64>, name: &str) -> FolderSummary {
        FolderSummary {
            id,
            label: name.to_owned(),
            name: name.to_owned(),
            parent_id,
            shared: false,
            visibility: MediaVisibility::Private,
            visible_to_type: None,
        }
    }

    #[test]
    fn children_follow_their_parent_and_a_cycle_ends() {
        let labels: Vec<String> = tree(vec![
            folder(1, None, "Zoo"),
            folder(2, Some(1), "Lions"),
            folder(3, None, "Art"),
            folder(4, Some(9), "Orphan"),
        ])
        .into_iter()
        .map(|folder| folder.label)
        .collect();

        assert_eq!(labels, ["Art", "Orphan", "Zoo", "— Lions"]);
        assert!(tree(vec![folder(1, Some(2), "A"), folder(2, Some(1), "B")]).is_empty());
    }
}
