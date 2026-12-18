use crate::{Result, metadata};
use serde::Deserialize;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
    resolve: Resolve,
}

#[derive(Deserialize)]
struct Package {
    id: String,
    name: String,
    version: String,
    manifest_path: PathBuf,
    license: Option<String>,
    license_file: Option<PathBuf>,
    repository: Option<String>,
    homepage: Option<String>,
}

#[derive(Deserialize)]
struct Resolve {
    root: String,
    nodes: Vec<Node>,
}

#[derive(Deserialize)]
struct Node {
    id: String,
    deps: Vec<Dependency>,
}

#[derive(Deserialize)]
struct Dependency {
    pkg: String,
    dep_kinds: Vec<Kind>,
}

#[derive(Deserialize)]
struct Kind {
    kind: Option<String>,
}

fn dependencies(graph: &Metadata) -> Result<Vec<&Package>> {
    let nodes: HashMap<_, _> = graph
        .resolve
        .nodes
        .iter()
        .map(|node| (&node.id, node))
        .collect();
    let mut seen = HashSet::from([&graph.resolve.root]);
    let mut pending = vec![&graph.resolve.root];
    while let Some(id) = pending.pop() {
        let node = nodes
            .get(id)
            .ok_or_else(|| format!("missing dependency node {id}"))?;
        for dependency in &node.deps {
            if dependency
                .dep_kinds
                .iter()
                .any(|kind| kind.kind.as_deref() != Some("dev"))
                && seen.insert(&dependency.pkg)
            {
                pending.push(&dependency.pkg);
            }
        }
    }
    seen.remove(&graph.resolve.root);
    let mut packages: Vec<_> = graph
        .packages
        .iter()
        .filter(|pkg| seen.contains(&pkg.id))
        .collect();
    packages.sort_by_key(|pkg| (&pkg.name, &pkg.version));
    Ok(packages)
}

fn is_notice(path: &Path) -> bool {
    path.components().any(|part| {
        let name = part.as_os_str().to_string_lossy().to_ascii_lowercase();
        let prefix = name.split(['.', '_', ' ', '-']).next().unwrap();
        matches!(
            prefix,
            "license"
                | "licence"
                | "copying"
                | "copyright"
                | "notice"
                | "ofl"
                | "authors"
                | "patents"
                | "unlicense"
        )
    })
}

fn files(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                pending.push(entry.path());
            } else if kind.is_file() {
                files.push(entry.path());
            }
        }
    }
    files.sort();
    Ok(files)
}

fn copy_into(file: &Path, dir: &Path, relative: &Path) -> Result<()> {
    let output = dir.join(relative);
    fs::create_dir_all(output.parent().unwrap())?;
    fs::copy(file, output)?;
    Ok(())
}

pub fn stage(root: &Path, destination: &Path, platform: &str) -> Result<()> {
    let graph = serde_json::from_value(metadata(root, &["--filter-platform", platform])?)?;
    let docs = destination.join("usr/share/doc/caro-expert");
    let third_party = docs.join("third-party");
    fs::create_dir_all(&third_party)?;
    for name in ["LICENSE", "RELEASE-NOTES.md"] {
        copy_into(&root.join(name), &docs, Path::new(name))?;
    }

    let bundled = root.join("snap/notices");
    for file in files(&bundled)? {
        copy_into(&file, &third_party, file.strip_prefix(&bundled)?)?;
    }

    let mut index = csv::WriterBuilder::new()
        .delimiter(b'\t')
        .from_path(third_party.join("index.tsv"))?;
    index.write_record([
        "package",
        "version",
        "declared license",
        "upstream",
        "local notice files",
    ])?;
    for pkg in dependencies(&graph)? {
        let directory = pkg
            .manifest_path
            .parent()
            .ok_or("package manifest has no parent")?;
        let output = third_party.join(format!("{}-{}", pkg.name, pkg.version));
        let mut notices = Vec::new();
        for file in files(directory)? {
            let relative = file.strip_prefix(directory)?;
            let declared = pkg
                .license_file
                .as_ref()
                .is_some_and(|license| directory.join(license) == file);
            if declared || is_notice(relative) {
                copy_into(&file, &output, relative)?;
                notices.push(
                    output
                        .join(relative)
                        .strip_prefix(&third_party)?
                        .display()
                        .to_string(),
                );
            }
        }
        index.write_record([
            pkg.name.as_str(),
            pkg.version.as_str(),
            pkg.license.as_deref().unwrap_or(""),
            pkg.repository
                .as_deref()
                .or(pkg.homepage.as_deref())
                .unwrap_or(""),
            &notices.join(", "),
        ])?;
    }
    index.flush()?;
    Ok(())
}
