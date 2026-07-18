use crate::condition::{
    canonical_unit, extract_loading_tokens, is_temperature_header, loading_to_amount,
    parse_atmosphere, parse_condition_label, parse_light, parse_loading_cell, parse_solvent_mix,
    parse_temperature, parse_time, split_conditions,
};
use crate::layout::{split_tables, text_center};
use crate::model::{
    ChemicalRefDraft, ComponentDraft, ImportWarning, MoleculeDraft, ReactionImportBundle,
    ReactionRecordDraft, ResultDraft, RECORD_SCHEMA,
};
use regex::Regex;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
struct PageContext {
    labels: HashMap<String, String>,
    remaining_text_ids: HashSet<String>,
}

pub fn analyze_bundle(bundle: &mut ReactionImportBundle) {
    let (tables, used_text_indices) = split_tables(&bundle.texts);
    bundle.tables = tables;
    let used = used_text_indices
        .into_iter()
        .filter_map(|index| bundle.texts.get(index).map(|text| text.object_id.clone()))
        .collect::<HashSet<_>>();
    let context = assign_molecule_labels(bundle, &used);
    let matcher = if bundle
        .tables
        .first()
        .is_some_and(|table| table.cells.first().is_some_and(|row| row.len() == 3))
    {
        "matcher1"
    } else if !bundle.tables.is_empty() {
        "matcher2"
    } else if bundle.reactions.len() > 1 {
        "matcher4"
    } else {
        "matcher3"
    };
    bundle.matcher = Some(matcher.to_string());
    bundle.records = if let Some(table) = bundle.tables.first() {
        match_table(bundle, &context, table.cells.as_slice(), matcher)
    } else {
        match_reaction_page(bundle, &context, matcher)
    };
    if bundle.records.is_empty() {
        bundle.warnings.push(ImportWarning {
            code: "NO_REACTION_RECORDS".to_string(),
            message: format!("{matcher} did not produce any reaction records."),
            object_id: None,
            node_id: None,
        });
    }
}

pub fn apply_carryover_page(bundle: &mut ReactionImportBundle, previous: &ReactionImportBundle) {
    if !bundle.reactions.is_empty() || !bundle.records.is_empty() || previous.records.is_empty() {
        return;
    }
    let (_tables, used) = split_tables(&bundle.texts);
    let used_ids = used
        .into_iter()
        .filter_map(|index| bundle.texts.get(index).map(|text| text.object_id.clone()))
        .collect::<HashSet<_>>();
    let context = assign_molecule_labels(bundle, &used_ids);
    let mut records = screening_entry_records(
        bundle,
        &context,
        previous.records[0].clone(),
        "matcher3_carryover",
        &HashSet::new(),
    );
    for (index, record) in records.iter_mut().enumerate() {
        record.source_document_id = bundle.source.document_id.clone();
        record.id = format!("{}-record-{:03}", bundle.source.document_id, index + 1);
        record.source_record_index = index + 1;
    }
    if !records.is_empty() {
        bundle.matcher = Some("matcher3_carryover".to_string());
        bundle.records = records;
        bundle
            .warnings
            .retain(|warning| warning.code != "NO_REACTION_RECORDS");
    }
}

fn assign_molecule_labels(
    bundle: &ReactionImportBundle,
    table_text_ids: &HashSet<String>,
) -> PageContext {
    let mut labels = HashMap::new();
    let mut remaining_text_ids = bundle
        .texts
        .iter()
        .filter(|text| !table_text_ids.contains(&text.object_id))
        .map(|text| text.object_id.clone())
        .collect::<HashSet<_>>();
    let mut candidates = bundle
        .molecules
        .iter()
        .filter_map(|molecule| Some((molecule, molecule.center?)))
        .collect::<Vec<_>>();
    candidates.sort_by(|left, right| {
        left.1[0]
            .partial_cmp(&right.1[0])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for (molecule, [mx, my]) in candidates {
        let best = bundle
            .texts
            .iter()
            .filter(|text| remaining_text_ids.contains(&text.object_id))
            .filter_map(|text| {
                let [x, y] = text_center(text)?;
                let dy = y - my;
                (dy > 0.0 && dy <= 90.0 && (x - mx).abs() <= 60.0 && text.text.lines().count() <= 6)
                    .then_some((dy, (x - mx).abs(), text))
            })
            .min_by(|left, right| {
                left.0
                    .partial_cmp(&right.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| {
                        left.1
                            .partial_cmp(&right.1)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
            });
        if let Some((_dy, _dx, text)) = best {
            labels.insert(molecule.object_id.clone(), text.text.trim().to_string());
            remaining_text_ids.remove(&text.object_id);
        }
    }
    PageContext {
        labels,
        remaining_text_ids,
    }
}

fn molecule_ref(
    molecule: &MoleculeDraft,
    label: Option<&str>,
    role: Option<&str>,
) -> ChemicalRefDraft {
    ChemicalRefDraft {
        object_id: Some(molecule.object_id.clone()),
        name: None,
        abbr: None,
        label: label
            .filter(|value| !value.trim().is_empty())
            .map(str::to_string),
        role: role.map(str::to_string),
        role_detail: None,
        molblock2d: Some(molecule.molblock2d.clone()),
    }
}

fn token_ref(token: &str, role: Option<&str>, detail: Option<&str>) -> ChemicalRefDraft {
    ChemicalRefDraft {
        object_id: None,
        name: None,
        abbr: (!token.trim().is_empty()).then(|| token.trim().to_string()),
        label: (!token.trim().is_empty()).then(|| token.trim().to_string()),
        role: role.map(str::to_string),
        role_detail: detail.map(str::to_string),
        molblock2d: None,
    }
}

fn parse_amount_equiv(label: &str) -> (Option<f64>, Option<f64>) {
    let amount = Regex::new(r"(?i)([0-9]+(?:\.[0-9]+)?)\s*mmol\b")
        .unwrap()
        .captures(label)
        .and_then(|c| c.get(1))
        .and_then(|v| v.as_str().parse().ok());
    let equiv = Regex::new(r"(?i)([0-9]+(?:\.[0-9]+)?)\s*(?:equiv|eq)\b")
        .unwrap()
        .captures(label)
        .and_then(|c| c.get(1))
        .and_then(|v| v.as_str().parse().ok());
    (amount, equiv)
}

fn base_record(
    bundle: &ReactionImportBundle,
    context: &PageContext,
    reaction_index: usize,
    matcher: &str,
) -> Option<ReactionRecordDraft> {
    let reaction = bundle.reactions.get(reaction_index)?;
    let molecules = bundle
        .molecules
        .iter()
        .map(|molecule| (molecule.object_id.as_str(), molecule))
        .collect::<HashMap<_, _>>();
    let mut components = Vec::new();
    for (index, object_id) in reaction.reactant_molecule_ids.iter().enumerate() {
        let molecule = molecules.get(object_id.as_str())?;
        let label = context
            .labels
            .get(object_id)
            .map(String::as_str)
            .unwrap_or("");
        let (amount, equiv) = parse_amount_equiv(label);
        components.push(ComponentDraft {
            chemical: molecule_ref(molecule, Some(label), Some("substrate")),
            equiv: Some(equiv.unwrap_or(1.0)),
            equiv_unit: "equiv".to_string(),
            role: Some("substrate".to_string()),
            is_main: index + 1 == reaction.reactant_molecule_ids.len(),
            display_order: components.len() + 1,
            amount: Some(amount.unwrap_or(0.1)),
            note: (!label.is_empty()).then(|| label.to_string()),
        });
    }
    let mut record = ReactionRecordDraft {
        schema: RECORD_SCHEMA.to_string(),
        id: format!(
            "{}-record-{:03}",
            bundle.source.document_id,
            reaction_index + 1
        ),
        matcher: matcher.to_string(),
        source_document_id: bundle.source.document_id.clone(),
        source_record_index: reaction_index + 1,
        temperature: None,
        temperature_label: None,
        atmosphere: "air".to_string(),
        light_source: None,
        light_wavelength_nm: None,
        reaction_time: None,
        components,
        results: Vec::new(),
        warnings: Vec::new(),
    };
    let text = condition_text(bundle, context, reaction_index);
    apply_conditions(&mut record, bundle, context, &text);
    Some(record)
}

fn condition_text(
    bundle: &ReactionImportBundle,
    context: &PageContext,
    reaction_index: usize,
) -> String {
    let reaction_ids = bundle
        .reactions
        .get(reaction_index)
        .map(|reaction| {
            reaction
                .condition_text_ids
                .iter()
                .cloned()
                .collect::<HashSet<_>>()
        })
        .unwrap_or_default();
    let mut selected = bundle
        .texts
        .iter()
        .filter(|text| {
            context.remaining_text_ids.contains(&text.object_id)
                && (reaction_ids.is_empty() || reaction_ids.contains(&text.object_id))
        })
        .collect::<Vec<_>>();
    if selected.is_empty() {
        selected = bundle
            .texts
            .iter()
            .filter(|text| context.remaining_text_ids.contains(&text.object_id))
            .collect();
    }
    selected.sort_by_key(|text| text.object_id.as_str());
    selected
        .into_iter()
        .map(|text| text.text.trim())
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn find_molecule_by_label<'a>(
    bundle: &'a ReactionImportBundle,
    context: &PageContext,
    token: &str,
) -> Option<&'a MoleculeDraft> {
    let token = token.split_whitespace().collect::<String>().to_lowercase();
    bundle.molecules.iter().find(|molecule| {
        context
            .labels
            .get(&molecule.object_id)
            .is_some_and(|label| {
                label
                    .lines()
                    .any(|line| line.split_whitespace().collect::<String>().to_lowercase() == token)
            })
    })
}

fn append_component(
    record: &mut ReactionRecordDraft,
    chemical: ChemicalRefDraft,
    value: Option<f64>,
    unit: &str,
    role: Option<String>,
    amount: Option<f64>,
    note: Option<String>,
) {
    record.components.push(ComponentDraft {
        chemical,
        equiv: value,
        equiv_unit: canonical_unit(unit),
        role,
        is_main: false,
        display_order: record.components.len() + 1,
        amount,
        note,
    });
}

fn apply_conditions(
    record: &mut ReactionRecordDraft,
    bundle: &ReactionImportBundle,
    context: &PageContext,
    text: &str,
) {
    let substrate_mmol = record
        .components
        .iter()
        .find(|component| component.is_main)
        .and_then(|component| component.amount)
        .unwrap_or(0.1);
    for item in split_conditions(text) {
        let loadings = extract_loading_tokens(&item);
        for loading in loadings {
            if let Some(mixture) = parse_solvent_mix(&loading.name, &loading.inside) {
                for (name, amount, unit) in mixture {
                    let chemical = find_molecule_by_label(bundle, context, &name)
                        .map(|molecule| molecule_ref(molecule, Some(&name), Some("solvent")))
                        .unwrap_or_else(|| token_ref(&name, Some("solvent"), None));
                    append_component(
                        record,
                        chemical,
                        Some(amount),
                        &unit,
                        Some("solvent".to_string()),
                        None,
                        None,
                    );
                }
                continue;
            }
            let spec = parse_condition_label(&loading.name);
            if spec.as_ref().is_some_and(|value| value.is_temperature) {
                continue;
            }
            let role = spec.as_ref().map(|value| value.role.clone());
            let chemical = find_molecule_by_label(bundle, context, &loading.name)
                .map(|molecule| molecule_ref(molecule, Some(&loading.name), role.as_deref()))
                .unwrap_or_else(|| {
                    token_ref(
                        &loading.name,
                        role.as_deref(),
                        spec.as_ref().and_then(|value| value.detail.as_deref()),
                    )
                });
            append_component(
                record,
                chemical,
                Some(loading.value),
                &loading.unit,
                role,
                loading_to_amount(loading.value, &loading.unit, substrate_mmol),
                None,
            );
        }
        let (temperature, temperature_label) = parse_temperature(&item, false);
        if temperature.is_some() || temperature_label.is_some() {
            record.temperature = temperature;
            record.temperature_label = temperature_label;
        }
        if let Some(atmosphere) = parse_atmosphere(&item) {
            record.atmosphere = atmosphere;
        }
        let (light_source, wavelength) = parse_light(&item);
        if light_source.is_some() || wavelength.is_some() {
            record.light_source = light_source;
            record.light_wavelength_nm = wavelength;
        }
        if let Some(time) = parse_time(&item) {
            record.reaction_time = Some(time);
        }
    }
}

fn result_header_kind(header: &str) -> Option<&'static str> {
    let compact = header
        .chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect::<String>();
    if compact.contains("ee") {
        Some("ee")
    } else if [
        "yield",
        "prod",
        "product",
        "sub",
        "substrate",
        "bp",
        "result",
    ]
    .iter()
    .any(|token| compact.starts_with(token))
    {
        Some("result")
    } else {
        None
    }
}

fn parse_yield(value: &str) -> (Option<f64>, Option<String>) {
    let normalized = value.trim().to_lowercase();
    if normalized.is_empty() || matches!(normalized.as_str(), "-" | "--") {
        return (None, None);
    }
    if matches!(normalized.as_str(), "n.d." | "n.d" | "nd") {
        return (Some(0.0), Some("n.d.".to_string()));
    }
    if matches!(normalized.as_str(), "trace" | "tr." | "tr" | "traces")
        || normalized.starts_with('<')
    {
        return (Some(0.0), Some("trace".to_string()));
    }
    let number = Regex::new(r"[-+]?\d+(?:\.\d+)?")
        .unwrap()
        .find(&normalized)
        .and_then(|value| value.as_str().parse().ok());
    (number, None)
}

fn result_target(
    bundle: &ReactionImportBundle,
    context: &PageContext,
    header: &str,
    reaction_index: usize,
) -> ChemicalRefDraft {
    let compact = header.to_lowercase();
    if let Some(molecule) = find_molecule_by_label(bundle, context, header) {
        return molecule_ref(
            molecule,
            context.labels.get(&molecule.object_id).map(String::as_str),
            None,
        );
    }
    let reaction = bundle.reactions.get(reaction_index);
    let target_id = if compact.starts_with("sub") || compact == "s" {
        reaction.and_then(|reaction| reaction.reactant_molecule_ids.last())
    } else {
        reaction.and_then(|reaction| reaction.product_molecule_ids.first())
    };
    if let Some(molecule) = target_id.and_then(|id| {
        bundle
            .molecules
            .iter()
            .find(|molecule| &molecule.object_id == id)
    }) {
        return molecule_ref(
            molecule,
            context.labels.get(&molecule.object_id).map(String::as_str),
            Some(if compact.starts_with("sub") {
                "substrate"
            } else {
                "product"
            }),
        );
    }
    token_ref(header, Some("product"), None)
}

fn apply_result_cell(
    record: &mut ReactionRecordDraft,
    bundle: &ReactionImportBundle,
    context: &PageContext,
    header: &str,
    value: &str,
    reaction_index: usize,
) {
    let ee = Regex::new(
        r"(?i)(<\s*\d+(?:\.\d+)?|n\.?d\.?|trace|tr\.?|-{1,2}|\d+(?:\.\d+)?)\s*%?\s*ee\b",
    )
    .unwrap()
    .captures(value)
    .and_then(|capture| capture.get(1))
    .and_then(|raw| parse_yield(raw.as_str()).0);
    if value.to_lowercase().contains("no reaction") {
        record.results.push(ResultDraft {
            chemical: result_target(bundle, context, "product", reaction_index),
            is_main: true,
            display_order: record.results.len() + 1,
            yield_percent: Some(0.0),
            yield_label: Some("n.d.".to_string()),
            ee,
        });
        return;
    }
    if result_header_kind(header) == Some("ee") {
        let ee = parse_yield(value).0;
        if let Some(last) = record.results.last_mut() {
            last.ee = ee;
        } else {
            record.results.push(ResultDraft {
                chemical: result_target(bundle, context, "product", reaction_index),
                is_main: true,
                display_order: 1,
                yield_percent: None,
                yield_label: None,
                ee,
            });
        }
        return;
    }
    let aliases = Regex::new(r"(?i)([a-z][a-z0-9-]*\.?)(?:[ \t]*[:=][ \t]*|[ \t]+)(<[ \t]*\d+(?:\.\d+)?|n\.?d\.?|trace|tr\.?|\d+(?:\.\d+)?)|(<[ \t]*\d+(?:\.\d+)?|n\.?d\.?|trace|tr\.?|\d+(?:\.\d+)?)[ \t]*%?[ \t]*([a-z][a-z0-9-]*)").unwrap();
    let mut matched = false;
    let mut main_product_seen = false;
    for capture in aliases.captures_iter(value) {
        let species = capture
            .get(1)
            .or_else(|| capture.get(4))
            .map(|value| value.as_str())
            .unwrap_or(header);
        if species.eq_ignore_ascii_case("ee") {
            continue;
        }
        let raw = capture
            .get(2)
            .or_else(|| capture.get(3))
            .map(|value| value.as_str())
            .unwrap_or("");
        let (yield_percent, yield_label) = parse_yield(raw);
        let is_main = species.to_lowercase().starts_with("prod")
            || species.eq_ignore_ascii_case("product")
            || species.eq_ignore_ascii_case("yield");
        main_product_seen |= is_main;
        record.results.push(ResultDraft {
            chemical: result_target(bundle, context, species, reaction_index),
            is_main,
            display_order: record.results.len() + 1,
            yield_percent,
            yield_label,
            ee: None,
        });
        matched = true;
    }
    if let Some(ee) = ee {
        if let Some(result) = record
            .results
            .iter_mut()
            .rev()
            .find(|result| result.is_main)
        {
            result.ee = Some(ee);
        } else if let Some(result) = record.results.last_mut() {
            result.ee = Some(ee);
        }
    }
    if !matched {
        let (yield_percent, yield_label) = parse_yield(value);
        if yield_percent.is_some() || yield_label.is_some() {
            record.results.push(ResultDraft {
                chemical: result_target(bundle, context, header, reaction_index),
                is_main: !header.to_lowercase().starts_with("sub"),
                display_order: record.results.len() + 1,
                yield_percent,
                yield_label,
                ee: None,
            });
        }
    }
    if matched
        && !main_product_seen
        && ["result", "yield"]
            .iter()
            .any(|kind| header.trim().eq_ignore_ascii_case(kind))
    {
        record.results.push(ResultDraft {
            chemical: result_target(bundle, context, "product", reaction_index),
            is_main: true,
            display_order: record.results.len() + 1,
            yield_percent: Some(0.0),
            yield_label: Some("n.d.".to_string()),
            ee: None,
        });
    }
}

fn apply_screening_cell(
    record: &mut ReactionRecordDraft,
    bundle: &ReactionImportBundle,
    context: &PageContext,
    header: &str,
    value: &str,
) {
    if value.trim().is_empty() || matches!(value.trim(), "-" | "--") {
        return;
    }
    if is_temperature_header(header) {
        let (temperature, label) = parse_temperature(value, true);
        record.temperature = temperature;
        record.temperature_label = label;
        return;
    }
    let spec = parse_condition_label(header);
    if spec.as_ref().is_some_and(|value| value.is_temperature) {
        return;
    }
    let parsed = parse_loading_cell(value);
    let token = parsed
        .as_ref()
        .map(|parsed| parsed.0.clone())
        .unwrap_or_else(|| value.trim().to_string());
    let role = spec
        .as_ref()
        .map(|value| value.role.clone())
        .or_else(|| Some("additive".to_string()));
    if parsed.is_none() {
        if let Some(existing) = record.components.iter_mut().find(|component| {
            component
                .chemical
                .abbr
                .as_deref()
                .is_some_and(|abbr| abbr.eq_ignore_ascii_case(header))
                || (spec.is_some()
                    && component.role.as_deref() == spec.as_ref().map(|value| value.role.as_str()))
        }) {
            existing.chemical = find_molecule_by_label(bundle, context, &token)
                .map(|molecule| molecule_ref(molecule, Some(&token), existing.role.as_deref()))
                .unwrap_or_else(|| token_ref(&token, existing.role.as_deref(), None));
            return;
        }
    }
    let (_parsed_token, loading, unit) =
        parsed.unwrap_or_else(|| (token.clone(), 1.0, "equiv".to_string()));
    let chemical = find_molecule_by_label(bundle, context, &token)
        .map(|molecule| molecule_ref(molecule, Some(&token), role.as_deref()))
        .unwrap_or_else(|| {
            token_ref(
                &token,
                role.as_deref(),
                spec.as_ref().and_then(|value| value.detail.as_deref()),
            )
        });
    let substrate_mmol = record
        .components
        .iter()
        .find(|component| component.is_main)
        .and_then(|component| component.amount)
        .unwrap_or(0.1);
    append_component(
        record,
        chemical,
        Some(loading),
        &unit,
        role,
        loading_to_amount(loading, &unit, substrate_mmol),
        None,
    );
}

fn match_table(
    bundle: &ReactionImportBundle,
    context: &PageContext,
    table: &[Vec<String>],
    matcher: &str,
) -> Vec<ReactionRecordDraft> {
    let Some(header) = table.first() else {
        return Vec::new();
    };
    let mut output = Vec::new();
    for (row_index, row) in table.iter().enumerate().skip(1) {
        let Some(mut record) = base_record(bundle, context, 0, matcher) else {
            continue;
        };
        record.id = format!("{}-record-{:03}", bundle.source.document_id, row_index);
        record.source_record_index = row_index;
        for column in 1..header.len().min(row.len()) {
            if result_header_kind(&header[column]).is_some() {
                apply_result_cell(
                    &mut record,
                    bundle,
                    context,
                    &header[column],
                    &row[column],
                    0,
                );
            } else {
                apply_screening_cell(&mut record, bundle, context, &header[column], &row[column]);
            }
        }
        output.push(record);
    }
    output
}

fn match_reaction_page(
    bundle: &ReactionImportBundle,
    context: &PageContext,
    matcher: &str,
) -> Vec<ReactionRecordDraft> {
    if bundle.reactions.len() == 1 {
        if let Some(base) = base_record(bundle, context, 0, matcher) {
            let excluded = bundle.reactions[0]
                .reactant_molecule_ids
                .iter()
                .chain(bundle.reactions[0].product_molecule_ids.iter())
                .cloned()
                .collect::<HashSet<_>>();
            let screened = screening_entry_records(bundle, context, base, matcher, &excluded);
            if !screened.is_empty() {
                return screened;
            }
        }
    }
    let mut output = Vec::new();
    for reaction_index in 0..bundle.reactions.len() {
        let Some(mut record) = base_record(bundle, context, reaction_index, matcher) else {
            continue;
        };
        if condition_text(bundle, context, reaction_index)
            .to_lowercase()
            .split_whitespace()
            .collect::<String>()
            .contains("noligand")
        {
            record
                .components
                .retain(|component| component.role.as_deref() != Some("ligand"));
        }
        let reaction = &bundle.reactions[reaction_index];
        if let Some(product_id) = reaction.product_molecule_ids.first() {
            if let Some(label) = context.labels.get(product_id) {
                apply_result_cell(
                    &mut record,
                    bundle,
                    context,
                    "product",
                    label,
                    reaction_index,
                );
            }
        }
        output.push(record);
    }
    output
}

fn has_result_annotation(value: &str) -> bool {
    let lower = value.to_lowercase();
    lower.contains("no reaction")
        || lower.contains("no ligand")
        || lower.contains("trace")
        || lower.contains("n.d")
        || Regex::new(r"(?i)(?:\d+(?:\.\d+)?|<\s*\d+)\s*%?(?:\s*(?:yield|prod(?:uct)?|sub(?:strate)?|BP[1-6]?|ee)\b)")
            .unwrap()
            .is_match(value)
}

fn screening_entry_records(
    bundle: &ReactionImportBundle,
    context: &PageContext,
    base: ReactionRecordDraft,
    matcher: &str,
    excluded: &HashSet<String>,
) -> Vec<ReactionRecordDraft> {
    let mut entries = bundle
        .molecules
        .iter()
        .filter(|molecule| !excluded.contains(&molecule.object_id))
        .filter_map(|molecule| {
            let mut label = context
                .labels
                .get(&molecule.object_id)
                .cloned()
                .unwrap_or_default();
            if !has_result_annotation(&label) {
                let [mx, my] = molecule.center?;
                if let Some(text) = bundle
                    .texts
                    .iter()
                    .filter(|text| {
                        context.remaining_text_ids.contains(&text.object_id)
                            && has_result_annotation(&text.text)
                    })
                    .filter_map(|text| {
                        let [x, y] = text_center(text)?;
                        (y > my && y - my <= 100.0 && (x - mx).abs() <= 70.0).then_some((
                            y - my,
                            (x - mx).abs(),
                            text,
                        ))
                    })
                    .min_by(|left, right| {
                        left.0
                            .partial_cmp(&right.0)
                            .unwrap_or(std::cmp::Ordering::Equal)
                            .then_with(|| {
                                left.1
                                    .partial_cmp(&right.1)
                                    .unwrap_or(std::cmp::Ordering::Equal)
                            })
                    })
                {
                    if !label.is_empty() {
                        label.push('\n');
                    }
                    label.push_str(text.2.text.trim());
                }
            }
            has_result_annotation(&label).then_some((
                Some(molecule),
                label,
                molecule.center.unwrap_or([0.0, 0.0]),
            ))
        })
        .collect::<Vec<_>>();
    for text in bundle.texts.iter().filter(|text| {
        context.remaining_text_ids.contains(&text.object_id)
            && text
                .text
                .to_lowercase()
                .split_whitespace()
                .collect::<String>()
                .contains("noligand")
    }) {
        let center = text_center(text).unwrap_or([0.0, 0.0]);
        let mut label = text.text.clone();
        if let Some((_distance, result)) = bundle
            .texts
            .iter()
            .filter(|candidate| {
                context.remaining_text_ids.contains(&candidate.object_id)
                    && candidate.object_id != text.object_id
                    && has_result_annotation(&candidate.text)
            })
            .filter_map(|candidate| {
                let point = text_center(candidate)?;
                (point[1] >= center[1]
                    && point[1] - center[1] <= 100.0
                    && (point[0] - center[0]).abs() <= 70.0)
                    .then_some((point[1] - center[1], candidate))
            })
            .min_by(|left, right| {
                left.0
                    .partial_cmp(&right.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        {
            label.push('\n');
            label.push_str(result.text.trim());
        }
        if has_result_annotation(&label) {
            entries.push((None, label, center));
        }
    }
    entries.sort_by(|left, right| {
        let lc = left.2;
        let rc = right.2;
        lc[1]
            .partial_cmp(&rc[1])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                lc[0]
                    .partial_cmp(&rc[0])
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });
    entries
        .into_iter()
        .enumerate()
        .map(|(index, (molecule, label, _center))| {
            let mut record = base.clone();
            record.matcher = matcher.to_string();
            record.id = format!("{}-record-{:03}", bundle.source.document_id, index + 1);
            record.source_record_index = index + 1;
            let no_ligand = label
                .to_lowercase()
                .split_whitespace()
                .collect::<String>()
                .contains("noligand");
            let screen_index = record
                .components
                .iter()
                .position(|component| {
                    component.chemical.object_id.is_none()
                        && matches!(
                            component.role.as_deref(),
                            Some("ligand" | "nucleophile" | "catalyst" | "additive")
                        )
                })
                .or_else(|| {
                    record.components.iter().position(|component| {
                        matches!(
                            component.role.as_deref(),
                            Some("ligand" | "nucleophile" | "catalyst" | "additive")
                        )
                    })
                });
            if no_ligand {
                if let Some(index) = screen_index {
                    record.components.remove(index);
                }
            } else if let (Some(index), Some(molecule)) = (screen_index, molecule) {
                let role = record.components[index].role.clone();
                record.components[index].chemical =
                    molecule_ref(molecule, label.lines().next(), role.as_deref());
            } else if let Some(molecule) = molecule {
                append_component(
                    &mut record,
                    molecule_ref(molecule, label.lines().next(), Some("ligand")),
                    None,
                    "equiv",
                    Some("ligand".to_string()),
                    None,
                    None,
                );
            }
            record.results.clear();
            apply_result_cell(&mut record, bundle, context, "result", &label, 0);
            record
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yield_parser_supports_trace_and_numeric_values() {
        assert_eq!(parse_yield("trace"), (Some(0.0), Some("trace".to_string())));
        assert_eq!(parse_yield("82 %").0, Some(82.0));
    }
}
