use chemsema_engine::MoleculeFragment;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const IMPORT_SCHEMA: &str = "chemsema.reaction-document.v1";
pub const IMPORT_BATCH_SCHEMA: &str = "chemsema.reaction-batch.v1";
pub const RECORD_SCHEMA: &str = "chemsema.reaction-record.v1";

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
    pub tables: Vec<TableDraft>,
    pub records: Vec<ReactionRecordDraft>,
    pub matcher: Option<String>,
    pub warnings: Vec<ImportWarning>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableDraft {
    pub cells: Vec<Vec<String>>,
    pub bounds: [f64; 4],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ChemicalRefDraft {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub object_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub abbr: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role_detail: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub molblock2d: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentDraft {
    pub chemical: ChemicalRefDraft,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub equiv: Option<f64>,
    pub equiv_unit: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    pub is_main: bool,
    pub display_order: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultDraft {
    pub chemical: ChemicalRefDraft,
    pub is_main: bool,
    pub display_order: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub yield_percent: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub yield_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ee: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReactionRecordDraft {
    pub schema: String,
    pub id: String,
    pub matcher: String,
    pub source_document_id: String,
    pub source_record_index: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature_label: Option<String>,
    pub atmosphere: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light_source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light_wavelength_nm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reaction_time: Option<String>,
    pub components: Vec<ComponentDraft>,
    pub results: Vec<ResultDraft>,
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
