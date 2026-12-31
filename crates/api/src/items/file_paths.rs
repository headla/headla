//! What waits for a file, in the OpenAPI document (issue #1470). `/files/{id}` answers its draft and its schedules with the handlers of
//! `/items/{collection}/{id}` (`revisions::waiting`), and a handler has one annotation, so this hook describes each of those routes once more for
//! a file: the same operation without the collection in its path, among the files. A route added to `waiting` is described by it too; one that a
//! file answers itself (`/files/{id}/revisions`) has its own annotation, which stays.

use utoipa::openapi::path::{Operation, PathItem};
use utoipa::openapi::{OpenApi, RefOr};
use utoipa::Modify;

/// What lies below one item, and below one file.
const ITEM: &str = "/items/{collection}/{id}/";
const FILE: &str = "/files/{id}/";

/// The OpenAPI hook that describes what waits for a file. It comes before the hooks that complete every operation.
#[derive(Debug)]
pub struct FilePaths;

/// `op` of an item as it is for a file.
fn for_a_file(op: &mut Operation) {
    op.tags = Some(vec!["files".into()]);
    if let Some(all) = op.parameters.as_mut() {
        all.retain(|p| !matches!(p, RefOr::T(p) if p.name == "collection"));
    }
}

impl Modify for FilePaths {
    fn modify(&self, doc: &mut OpenApi) {
        let below = |(path, item): (&String, &PathItem)| {
            let rest = path.strip_prefix(ITEM)?;
            let path = format!("{FILE}{rest}");
            (!doc.paths.paths.contains_key(&path)).then(|| (path, item.clone()))
        };
        let files: Vec<(String, PathItem)> = doc.paths.paths.iter().filter_map(below).collect();
        for (path, mut item) in files {
            let ops = [
                &mut item.get,
                &mut item.post,
                &mut item.patch,
                &mut item.delete,
            ];
            ops.into_iter().flatten().for_each(for_a_file);
            doc.paths.paths.insert(path, item);
        }
    }
}
