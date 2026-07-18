use crate::matcher::{analyze_bundle, apply_carryover_page};
use crate::model::{
    ArrowDraft, ImportWarning, MoleculeDraft, PageInfo, ReactionDraft, ReactionImportBatch,
    ReactionImportBundle, SourceInfo, TextDraft, IMPORT_BATCH_SCHEMA, IMPORT_SCHEMA,
};
use anyhow::{anyhow, bail, Context, Result};
use chemcore_engine::{
    document_to_sdf, parse_cdx_document, parse_cdxml_document, parse_document_json,
    ChemcoreDocument, SceneObject,
};
use serde_json::{to_value, Value};
use sha2::{Digest, Sha256};
use std::ffi::OsStr;
use std::fs;
use std::io::{Cursor, Read};
use std::path::Path;
use zip::ZipArchive;

pub fn parse_batch_path(path: &Path) -> Result<ReactionImportBatch> {
    let bytes = fs::read(path).with_context(|| format!("failed to read {}", path.display()))?;
    let sha256 = format!("{:x}", Sha256::digest(&bytes));
    let extension = path
        .extension()
        .and_then(OsStr::to_str)
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let mut batch_warnings = Vec::new();
    let mut pages = if extension == "pptx" {
        let embedded = extract_pptx_cdx(&bytes)?;
        if embedded.is_empty() {
            batch_warnings.push(ImportWarning {
                code: "NO_CHEMDRAW_EMBEDDINGS".to_string(),
                message: "The PPTX contains no readable ChemDraw OLE embeddings.".to_string(),
                object_id: None,
                node_id: None,
            });
        }
        embedded
            .into_iter()
            .enumerate()
            .map(|(index, (name, cdx))| {
                let document =
                    parse_cdx_document(&cdx, Some(&name)).map_err(|error| anyhow!(error))?;
                build_bundle(
                    &document,
                    format!("{}#{}", path.display(), name),
                    "cdx".to_string(),
                    format!("{:x}", Sha256::digest(&cdx)),
                )
                .with_context(|| format!("failed to parse PPTX embedding {} ({})", index + 1, name))
            })
            .collect::<Result<Vec<_>>>()?
    } else {
        vec![parse_path(path)?]
    };
    let page_count = pages.len();
    pages.retain(|page| {
        !page.molecules.is_empty() || !page.texts.is_empty() || !page.arrows.is_empty()
    });
    let skipped = page_count - pages.len();
    if skipped > 0 {
        batch_warnings.push(ImportWarning {
            code: "EMPTY_CHEMDRAW_EMBEDDING_SKIPPED".to_string(),
            message: format!("Skipped {skipped} empty ChemDraw embedding(s)."),
            object_id: None,
            node_id: None,
        });
    }
    for index in 1..pages.len() {
        let previous = pages[index - 1].clone();
        apply_carryover_page(&mut pages[index], &previous);
    }
    Ok(ReactionImportBatch {
        schema: IMPORT_BATCH_SCHEMA.to_string(),
        source_path: path.display().to_string(),
        source_format: if extension == "pptx" {
            "pptx"
        } else {
            input_format(path)?
        }
        .to_string(),
        sha256,
        pages,
        warnings: batch_warnings,
    })
}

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
        "cdxml" => {
            let text = std::str::from_utf8(&bytes).context("CDXML input is not valid UTF-8")?;
            parse_cdxml_document(text, title).map_err(|error| anyhow!(error))?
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

    let reactions = infer_reactions(&molecules, &texts, &arrows);
    let mut bundle = ReactionImportBundle {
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
        reactions,
        tables: Vec::new(),
        records: Vec::new(),
        matcher: None,
        warnings,
    };
    analyze_bundle(&mut bundle);
    Ok(bundle)
}

fn input_format(path: &Path) -> Result<&'static str> {
    match path
        .extension()
        .and_then(OsStr::to_str)
        .map(str::to_ascii_lowercase)
    {
        Some(extension) if extension == "cdx" => Ok("cdx"),
        Some(extension) if extension == "ccjs" || extension == "json" => Ok("ccjs"),
        Some(extension) if extension == "cdxml" => Ok("cdxml"),
        _ => bail!("unsupported input format; expected .pptx, .cdx, .cdxml, or .ccjs"),
    }
}

fn extract_pptx_cdx(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).context("invalid PPTX ZIP container")?;
    let mut names = (0..archive.len())
        .filter_map(|index| {
            archive
                .by_index(index)
                .ok()
                .map(|entry| entry.name().to_string())
        })
        .filter(|name| name.starts_with("ppt/embeddings/") && name.ends_with(".bin"))
        .collect::<Vec<_>>();
    names.sort_by_key(|name| natural_key(name));
    let mut output = Vec::new();
    for name in names {
        let mut ole_bytes = Vec::new();
        archive.by_name(&name)?.read_to_end(&mut ole_bytes)?;
        if let Some(cdx) = read_best_ole_stream(&ole_bytes)? {
            output.push((
                Path::new(&name)
                    .file_stem()
                    .and_then(OsStr::to_str)
                    .unwrap_or("embedding")
                    .to_string(),
                cdx,
            ));
        }
    }
    Ok(output)
}

fn read_best_ole_stream(bytes: &[u8]) -> Result<Option<Vec<u8>>> {
    let mut compound = match cfb::CompoundFile::open(Cursor::new(bytes)) {
        Ok(value) => value,
        Err(_) => return Ok(None),
    };
    let streams = compound
        .walk()
        .filter(|entry| entry.is_stream())
        .map(|entry| entry.path().to_path_buf())
        .collect::<Vec<_>>();
    for preferred in ["CONTENTS", "OlePres000", "OlePres001", "Package"] {
        if let Some(path) = streams
            .iter()
            .find(|path| path.file_name().and_then(OsStr::to_str) == Some(preferred))
        {
            let mut data = Vec::new();
            compound.open_stream(path)?.read_to_end(&mut data)?;
            if !data.is_empty() {
                return Ok(Some(data));
            }
        }
    }
    let mut candidates = Vec::new();
    for path in streams {
        let mut data = Vec::new();
        if compound
            .open_stream(&path)
            .and_then(|mut stream| stream.read_to_end(&mut data))
            .is_ok()
            && data.starts_with(b"VjCD")
        {
            candidates.push(data);
        }
    }
    candidates.sort_by_key(Vec::len);
    Ok(candidates.pop())
}

fn natural_key(value: &str) -> Vec<NaturalPart> {
    let mut output = Vec::new();
    let mut current = String::new();
    let mut digits = None;
    for character in value.chars() {
        let is_digit = character.is_ascii_digit();
        if digits.is_some_and(|state| state != is_digit) {
            output.push(if digits == Some(true) {
                NaturalPart::Number(current.parse().unwrap_or(0))
            } else {
                NaturalPart::Text(current.to_ascii_lowercase())
            });
            current.clear();
        }
        digits = Some(is_digit);
        current.push(character);
    }
    if !current.is_empty() {
        output.push(if digits == Some(true) {
            NaturalPart::Number(current.parse().unwrap_or(0))
        } else {
            NaturalPart::Text(current.to_ascii_lowercase())
        });
    }
    output
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum NaturalPart {
    Text(String),
    Number(u64),
}

fn infer_reactions(
    molecules: &[MoleculeDraft],
    texts: &[TextDraft],
    arrows: &[ArrowDraft],
) -> Vec<ReactionDraft> {
    arrows
        .iter()
        .enumerate()
        .filter_map(|(index, arrow)| {
            let bounds = arrow.bounds?;
            let center = [(bounds[0] + bounds[2]) * 0.5, (bounds[1] + bounds[3]) * 0.5];
            let span = (bounds[2] - bounds[0]).abs().max(20.0);
            let vertical = (bounds[3] - bounds[1]).abs() > span;
            let mut reactants = Vec::new();
            let mut products = Vec::new();
            let mut reagents = Vec::new();
            for molecule in molecules {
                let Some(point) = molecule.center else {
                    continue;
                };
                let molecule_bounds = molecule.bounds.unwrap_or([
                    point[0] - 5.0,
                    point[1] - 5.0,
                    point[0] + 5.0,
                    point[1] + 5.0,
                ]);
                if vertical {
                    let aligned = molecule_bounds[0] <= center[0] + 5.0
                        && molecule_bounds[2] >= center[0] - 5.0;
                    if aligned && point[1] < bounds[1] {
                        reactants.push(molecule.object_id.clone());
                    } else if aligned && point[1] > bounds[3] {
                        products.push(molecule.object_id.clone());
                    } else {
                        reagents.push(molecule.object_id.clone());
                    }
                } else if molecule_bounds[1] <= center[1] + 5.0
                    && molecule_bounds[3] >= center[1] - 5.0
                    && point[0] < bounds[0]
                {
                    reactants.push(molecule.object_id.clone());
                } else if molecule_bounds[1] <= center[1] + 5.0
                    && molecule_bounds[3] >= center[1] - 5.0
                    && point[0] > bounds[2]
                {
                    products.push(molecule.object_id.clone());
                } else {
                    reagents.push(molecule.object_id.clone());
                }
            }
            let condition_text_ids = texts
                .iter()
                .filter_map(|text| {
                    let b = text.bounds?;
                    let p = [(b[0] + b[2]) * 0.5, (b[1] + b[3]) * 0.5];
                    ((!vertical
                        && p[0] >= bounds[0] - span * 0.25
                        && p[0] <= bounds[2] + span * 0.25
                        && (p[1] - center[1]).abs() <= span)
                        || (vertical
                            && p[1] >= bounds[1] - span * 0.25
                            && p[1] <= bounds[3] + span * 0.25
                            && (p[0] - center[0]).abs() <= span))
                        .then(|| text.object_id.clone())
                })
                .collect();
            Some(ReactionDraft {
                id: format!("reaction_{:03}", index + 1),
                arrow_object_id: arrow.object_id.clone(),
                reactant_molecule_ids: reactants,
                product_molecule_ids: products,
                reagent_molecule_ids: reagents,
                condition_text_ids,
            })
        })
        .collect()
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
    let marker = |key: &str| {
        object
            .payload
            .extra
            .get(key)
            .and_then(Value::as_str)
            .is_some_and(|value| {
                !matches!(
                    value.to_ascii_lowercase().as_str(),
                    "" | "none" | "0" | "false"
                )
            })
    };
    if object.payload.extra.contains_key("head") || object.payload.extra.contains_key("tail") {
        return marker("head") || marker("tail");
    }
    object
        .meta
        .pointer("/import/cdxml/kind")
        .and_then(Value::as_str)
        == Some("arrow")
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
