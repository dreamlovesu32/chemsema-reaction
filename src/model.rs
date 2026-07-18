use chemcore_engine::MoleculeFragment;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const IMPORT_SCHEMA: &str = "chemrecords.reaction-import.v1";
pub const IMPORT_BATCH_SCHEMA: &str = "chemrecords.reaction-import-batch.v1";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReactionImportBatch {
    pub schema: String,
    pub source_path: String,
    pub source_format: String,
    pub sha256: String,
    pub pages: Vec<ReactionImportBundle>,
    pub warnings: Vec<ImportWarning>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReactionImportBundle {
    pub schema: String,
    pub source: SourceInfo,
    pub molecules: Vec<MoleculeDraft>,
    pub texts: Vec<TextDraft>,
    pub arrows: Vec<ArrowDraft>,
    pub reactions: Vec<ReactionDraft>,
    pub warnings: Vec<ImportWarning>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceInfo {
    pub path: String,
    pub format: String,
    pub sha256: String,
    pub document_id: String,
    pub title: String,
    pub page: PageInfo,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageInfo {
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoleculeDraft {
    pub object_id: String,
    pub resource_ref: String,
    pub name: String,
    pub bounds: Option<[f64; 4]>,
    pub center: Option<[f64; 2]>,
    pub molblock2d: String,
    pub fragment: MoleculeFragment,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextDraft {
    pub object_id: String,
    pub bounds: Option<[f64; 4]>,
    pub text: String,
    pub payload: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArrowDraft {
    pub object_id: String,
    pub bounds: Option<[f64; 4]>,
    pub payload: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReactionDraft {
    pub id: String,
    pub arrow_object_id: String,
    pub reactant_molecule_ids: Vec<String>,
    pub product_molecule_ids: Vec<String>,
    pub reagent_molecule_ids: Vec<String>,
    pub condition_text_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportWarning {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub object_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_id: Option<String>,
}
