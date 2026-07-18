use crate::model::{
    ArrowDraft, ImportWarning, MoleculeDraft, PageInfo, ReactionImportBundle, SourceInfo,
    TextDraft, IMPORT_SCHEMA,
};
use anyhow::{anyhow, bail, Context, Result};
use chemcore_engine::{
    document_to_sdf, parse_cdx_document, parse_document_json, ChemcoreDocument, SceneObject,
};
use serde_json::{to_value, Value};
use sha2::{Digest, Sha256};
use std::ffi::OsStr;
use std::fs;
use std::path::Path;

pub fn parse_path(path: &Path) -> Result<ReactionImportBundle> {
    let bytes = fs::read(path).with_context(|| format!("failed to read {}", path.display()))?;
    let format = input_format(path)?;
    let title = path.file_name().and_then(OsStr::to_str);
    let document = match format {
        "cdx" => parse_cdx_document(&bytes, title).map_err(|error| anyhow!(error))?,
        "ccjs" => {
            let text = std::str::from_utf8(&bytes).context("CCJS input is not valid UTF-8")?;
            parse_document_json(text).map_err(|error| anyhow!(error))?
        }
        _ => unreachable!(),
    };
    build_bundle(
        &document,
        path.display().to_string(),
        format.to_string(),
        format!("{:x}", Sha256::digest(&bytes)),
    )
}

pub fn build_bundle(
    document: &ChemcoreDocument,
    source_path: String,
    source_format: String,
    sha256: String,
) -> Result<ReactionImportBundle> {
    let mut molecules = Vec::new();
    let mut texts = Vec::new();
    let mut arrows = Vec::new();
    let mut warnings = Vec::new();

    for object in document
        .scene_objects()
        .into_iter()
        .filter(|object| object.visible)
    {
        match object.object_type.as_str() {
            "molecule" => {
                let resource_ref = object
                    .payload
                    .resource_ref
                    .as_ref()
                    .with_context(|| format!("molecule {} has no resourceRef", object.id))?;
                let fragment = document
                    .resources
                    .get(resource_ref)
                    .and_then(|resource| resource.data.as_fragment())
                    .with_context(|| {
                        format!(
                            "molecule {} references missing or non-molecule resource {}",
                            object.id, resource_ref
                        )
                    })?;
                for node in &fragment.nodes {
                    if node.is_placeholder || node.atomic_number == 0 {
                        let status = node
                            .meta
                            .pointer("/labelRecognition/status")
                            .and_then(Value::as_str)
                            .or_else(|| {
                                node.label
                                    .as_ref()?
                                    .meta
                                    .pointer("/labelRecognition/status")
                                    .and_then(Value::as_str)
                            });
                        if status != Some("recognized") {
                            warnings.push(ImportWarning {
                                code: "UNRESOLVED_MOLECULE_LABEL".to_string(),
                                message: format!(
                                    "Molecule label '{}' was not expanded by ChemCore.",
                                    node.label
                                        .as_ref()
                                        .map(|label| label.text.as_str())
                                        .unwrap_or(node.element.as_str())
                                ),
                                object_id: Some(object.id.clone()),
                                node_id: Some(node.id.clone()),
                            });
                        }
                    }
                }
                let bounds = object_bounds(object, Some(fragment.bbox));
                molecules.push(MoleculeDraft {
                    object_id: object.id.clone(),
                    resource_ref: resource_ref.clone(),
                    name: object.name.clone(),
                    bounds,
                    center: bounds
                        .map(|value| [(value[0] + value[2]) * 0.5, (value[1] + value[3]) * 0.5]),
                    molblock2d: molecule_molblock(document, object)?,
                    fragment: fragment.clone(),
                });
            }
            "text" => {
                let payload = to_value(&object.payload)?;
                texts.push(TextDraft {
                    object_id: object.id.clone(),
                    bounds: object_bounds(object, None),
                    text: object
                        .payload
                        .extra
                        .get("text")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                    payload,
                });
            }
            "line" if is_arrow(object) => arrows.push(ArrowDraft {
                object_id: object.id.clone(),
                bounds: object_bounds(object, None),
                payload: to_value(&object.payload)?,
            }),
            _ => {}
        }
    }

    if arrows.is_empty() {
        warnings.push(ImportWarning {
            code: "NO_REACTION_ARROW".to_string(),
            message: "No reaction arrow was found in the source document.".to_string(),
            object_id: None,
            node_id: None,
        });
    }

    Ok(ReactionImportBundle {
        schema: IMPORT_SCHEMA.to_string(),
        source: SourceInfo {
            path: source_path,
            format: source_format,
            sha256,
            document_id: document.document.id.clone(),
            title: document.document.title.clone(),
            page: PageInfo {
                width: document.document.page.width,
                height: document.document.page.height,
            },
        },
        molecules,
        texts,
        arrows,
        reactions: Vec::new(),
        warnings,
    })
}

fn input_format(path: &Path) -> Result<&'static str> {
    match path
        .extension()
        .and_then(OsStr::to_str)
        .map(str::to_ascii_lowercase)
    {
        Some(extension) if extension == "cdx" => Ok("cdx"),
        Some(extension) if extension == "ccjs" || extension == "json" => Ok("ccjs"),
        _ => bail!("unsupported input format; expected .cdx or .ccjs"),
    }
}

fn molecule_molblock(document: &ChemcoreDocument, object: &SceneObject) -> Result<String> {
    let mut isolated = document.clone();
    let mut isolated_object = object.clone();
    isolated_object.children.clear();
    isolated.objects = vec![isolated_object];
    let sdf = document_to_sdf(&isolated).map_err(|error| anyhow!(error))?;
    let end = sdf
        .find("\nM  END")
        .map(|index| index + "\nM  END".len())
        .context("ChemCore SDF output did not contain M  END")?;
    Ok(sdf[..end].to_string())
}

fn is_arrow(object: &SceneObject) -> bool {
    object
        .meta
        .pointer("/import/cdxml/kind")
        .and_then(Value::as_str)
        == Some("arrow")
        || object.payload.extra.contains_key("arrowHead")
        || object.payload.extra.contains_key("arrowTail")
}

fn object_bounds(object: &SceneObject, fallback: Option<[f64; 4]>) -> Option<[f64; 4]> {
    if let Some(bbox) = object
        .payload
        .bbox
        .or_else(|| payload_array4(object, "box"))
        .or(fallback)
    {
        return local_bbox_world_bounds(object, bbox);
    }
    points_world_bounds(object)
}

fn local_bbox_world_bounds(object: &SceneObject, bbox: [f64; 4]) -> Option<[f64; 4]> {
    let [x, y, width, height] = bbox;
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let tx = object.transform.translate[0];
    let ty = object.transform.translate[1];
    let min_x = tx + x;
    let min_y = ty + y;
    let max_x = min_x + width;
    let max_y = min_y + height;
    if object.transform.rotate.abs() <= f64::EPSILON {
        return Some([min_x, min_y, max_x, max_y]);
    }
    let center = [(min_x + max_x) * 0.5, (min_y + max_y) * 0.5];
    let mut out = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for point in [
        [min_x, min_y],
        [max_x, min_y],
        [max_x, max_y],
        [min_x, max_y],
    ] {
        let radians = object.transform.rotate.to_radians();
        let dx = point[0] - center[0];
        let dy = point[1] - center[1];
        let rotated = [
            center[0] + dx * radians.cos() - dy * radians.sin(),
            center[1] + dx * radians.sin() + dy * radians.cos(),
        ];
        out[0] = out[0].min(rotated[0]);
        out[1] = out[1].min(rotated[1]);
        out[2] = out[2].max(rotated[0]);
        out[3] = out[3].max(rotated[1]);
    }
    Some(out)
}

fn payload_array4(object: &SceneObject, key: &str) -> Option<[f64; 4]> {
    let values = object.payload.extra.get(key)?.as_array()?;
    Some([
        values.first()?.as_f64()?,
        values.get(1)?.as_f64()?,
        values.get(2)?.as_f64()?,
        values.get(3)?.as_f64()?,
    ])
}

fn points_world_bounds(object: &SceneObject) -> Option<[f64; 4]> {
    let points = object.payload.extra.get("points")?.as_array()?;
    let mut out = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    let radians = object.transform.rotate.to_radians();
    for point in points {
        let point = point.as_array()?;
        let x = point.first()?.as_f64()? * object.transform.scale[0];
        let y = point.get(1)?.as_f64()? * object.transform.scale[1];
        let rotated = [
            x * radians.cos() - y * radians.sin() + object.transform.translate[0],
            x * radians.sin() + y * radians.cos() + object.transform.translate[1],
        ];
        out[0] = out[0].min(rotated[0]);
        out[1] = out[1].min(rotated[1]);
        out[2] = out[2].max(rotated[0]);
        out[3] = out[3].max(rotated[1]);
    }
    out[0].is_finite().then_some(out)
}
