//! References from the latest accessibility snapshot of a session.
use super::{because, click_role, main_frame, Tab};
use crate::{failed, files, input, Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{fs, io::ErrorKind, path::Path};

#[derive(Default, Deserialize, Serialize)]
pub(crate) struct Snapshot {
    first: u64,
    document: Option<Document>,
    nodes: Vec<i64>,
}

#[derive(Deserialize, Serialize, PartialEq)]
pub(super) struct Document {
    frame: String,
    loader: String,
}

pub(super) fn document(tab: &mut Tab) -> Result<Document> {
    let frame = main_frame(tab)?;
    let id = frame["id"].as_str();
    let loader = frame["loaderId"].as_str();
    match (id, loader) {
        (Some(frame), Some(loader)) if !frame.is_empty() && !loader.is_empty() => Ok(Document {
            frame: frame.into(),
            loader: loader.into(),
        }),
        _ => Err(failed("the browser did not identify the current document")),
    }
}

impl Snapshot {
    pub(crate) fn load(path: &Path) -> Result<Self> {
        match fs::read(path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error.into()),
        }
    }

    pub(crate) fn save(&self, path: &Path) -> Result<()> {
        files::atomic(path, &serde_json::to_vec(self)?)?
            .persist(path)
            .map_err(|error| failed(format!("{}: {}", files::display(path), error.error)))?;
        Ok(())
    }

    pub(super) fn begin(&mut self, document: Document) -> Result<()> {
        self.first = self
            .first
            .max(1)
            .checked_add(self.nodes.len() as u64)
            .filter(|first| *first <= u64::MAX - super::a11y::MAX_NODES as u64)
            .ok_or_else(|| failed("the session ran out of references; open a new session"))?;
        self.document = Some(document);
        self.nodes.clear();
        Ok(())
    }

    pub(super) fn label(&mut self, node: i64) -> String {
        let id = self.first + self.nodes.len() as u64;
        self.nodes.push(node);
        format!(" [@e{id}]")
    }

    pub(super) fn check_document(&self, tab: &mut Tab) -> Result<()> {
        if self.document.as_ref() != Some(&document(tab)?) {
            return Err(because(
                "not_found",
                failed("the page changed; take a new --a11y snapshot in this tab"),
            ));
        }
        Ok(())
    }

    pub(super) fn click(&self, tab: &mut Tab, reference: &str) -> Result<()> {
        let stale = || missing(reference);
        let index = parse(reference)?
            .checked_sub(self.first)
            .and_then(|n| usize::try_from(n).ok());
        let node = index
            .and_then(|index| self.nodes.get(index))
            .ok_or_else(stale)?;
        self.check_document(tab)?;
        let query = json!({"backendNodeId": node});
        let described = tab
            .call("DOM.describeNode", query.clone())
            .map_err(|error| node_error(error, reference))?;
        let node = &described["node"];
        if node["nodeType"] != 1 || node.get("pseudoType").is_some() {
            return Err(stale());
        }
        let resolved = tab
            .call("DOM.resolveNode", query)
            .map_err(|error| node_error(error, reference))?;
        let object = resolved["object"]["objectId"].as_str().ok_or_else(stale)?;
        // Navigation can race resolution. After this check the object id still identifies
        // the original object, and click() refuses a detached element.
        self.check_document(tab)?;
        if click_role::click(tab, "--click-ref", reference, object)? {
            Ok(())
        } else {
            Err(stale())
        }
    }
}

pub(super) fn parse(reference: &str) -> Result<u64> {
    reference
        .strip_prefix("@e")
        .filter(|digits| !digits.starts_with('0') && digits.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|digits| digits.parse().ok())
        .ok_or_else(|| input("--click-ref expects a reference like @e1"))
}

pub(super) fn missing(reference: &str) -> Error {
    because(
        "not_found",
        failed(format!(
            "{reference} is stale or unknown; take a new --a11y snapshot in this tab"
        )),
    )
}

fn node_error(error: Error, reference: &str) -> Error {
    if error.message.starts_with("DOM.") {
        missing(reference)
    } else {
        error
    }
}
