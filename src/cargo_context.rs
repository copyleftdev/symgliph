use std::{collections::BTreeSet, path::Path};

use cargo_metadata::{MetadataCommand, TargetKind};
use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// One Cargo crate namespace participating in semantic resolution.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub struct CrateDescriptor {
    /// Rust crate name used in source paths.
    pub name: String,
    /// Cargo package name.
    pub package: String,
    /// Portable package root relative to the corpus.
    pub root: String,
    /// Direct dependency names as visible from Rust source.
    pub dependencies: BTreeSet<String>,
}

/// Reproducible Cargo workspace facts used by the semantic resolver.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct CargoContext {
    /// Workspace crates ordered by package root and crate name.
    pub crates: Vec<CrateDescriptor>,
}

impl CargoContext {
    pub(crate) fn discover(corpus_root: &Path) -> Result<Self> {
        let root = if corpus_root.is_file() {
            corpus_root.parent().unwrap_or(corpus_root)
        } else {
            corpus_root
        };
        let manifest = root.join("Cargo.toml");
        if !manifest.is_file() {
            return Ok(Self::default());
        }

        let metadata = MetadataCommand::new()
            .manifest_path(&manifest)
            .no_deps()
            .exec()
            .map_err(|error| Error::CargoMetadata {
                manifest: manifest.clone(),
                message: error.to_string(),
            })?;
        let workspace_members: BTreeSet<_> = metadata.workspace_members.iter().collect();
        let mut crates = Vec::new();
        for package in metadata
            .packages
            .iter()
            .filter(|package| workspace_members.contains(&package.id))
        {
            let Some(package_root) = package.manifest_path.parent() else {
                continue;
            };
            let Ok(relative_root) = package_root.strip_prefix(root) else {
                continue;
            };
            let crate_name = package
                .targets
                .iter()
                .find(|target| target.kind.contains(&TargetKind::Lib))
                .or_else(|| package.targets.first())
                .map_or_else(
                    || package.name.to_string().replace('-', "_"),
                    |target| target.name.replace('-', "_"),
                );
            let dependencies = package
                .dependencies
                .iter()
                .map(|dependency| {
                    dependency
                        .rename
                        .as_deref()
                        .unwrap_or(&dependency.name)
                        .replace('-', "_")
                })
                .collect();
            crates.push(CrateDescriptor {
                name: crate_name,
                package: package.name.to_string(),
                root: portable_path(relative_root.as_std_path()),
                dependencies,
            });
        }
        crates.sort();
        crates.dedup();
        Ok(Self { crates })
    }

    pub(crate) fn crate_for_path(&self, path: &str) -> Option<&CrateDescriptor> {
        self.crates
            .iter()
            .filter(|krate| {
                krate.root.is_empty()
                    || path == krate.root
                    || path.starts_with(&format!("{}/", krate.root))
            })
            .max_by_key(|krate| krate.root.len())
    }
}

fn portable_path(path: &Path) -> String {
    path.components()
        .filter_map(|component| component.as_os_str().to_str())
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chooses_the_most_specific_package_root() {
        let context = CargoContext {
            crates: vec![
                CrateDescriptor {
                    name: "root".to_owned(),
                    package: "root".to_owned(),
                    root: String::new(),
                    dependencies: BTreeSet::new(),
                },
                CrateDescriptor {
                    name: "nested".to_owned(),
                    package: "nested".to_owned(),
                    root: "crates/nested".to_owned(),
                    dependencies: BTreeSet::new(),
                },
            ],
        };
        assert_eq!(
            context
                .crate_for_path("crates/nested/src/lib.rs")
                .unwrap()
                .name,
            "nested"
        );
    }
}
