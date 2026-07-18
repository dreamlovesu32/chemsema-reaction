use regex::Regex;
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConditionLabelSpec {
    pub role: String,
    pub detail: Option<String>,
    pub is_temperature: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoadingToken {
    pub name: String,
    pub inside: String,
    pub value: f64,
    pub unit: String,
}

pub fn normalize(value: &str) -> String {
    value.nfkc().collect()
}

pub fn norm_token(value: &str) -> String {
    normalize(value)
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

pub fn compact_token(value: &str) -> String {
    normalize(value)
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

pub fn parse_condition_label(value: &str) -> Option<ConditionLabelSpec> {
    let compact = compact_token(value);
    let spec = |role: &str, detail: Option<&str>, is_temperature| ConditionLabelSpec {
        role: role.to_string(),
        detail: detail.map(str::to_string),
        is_temperature,
    };
    match compact.as_str() {
        "t" | "temp" | "temperature" => Some(spec("temperature", None, true)),
        "catalyst" | "catalystloading" => Some(spec("catalyst", None, false)),
        "cucatalyst" => Some(spec("catalyst", Some("Cu catalyst"), false)),
        "pdcatalyst" => Some(spec("catalyst", Some("Pd catalyst"), false)),
        "nicatalyst" => Some(spec("catalyst", Some("Ni catalyst"), false)),
        "solvent" => Some(spec("solvent", None, false)),
        "nf" => Some(spec("oxidant", Some("NF"), false)),
        "base" => Some(spec("base", None, false)),
        "acid" => Some(spec("acid", None, false)),
        "lewisacid" => Some(spec("acid", Some("Lewis acid"), false)),
        "l" | "ligand" => Some(spec("ligand", None, false)),
        "chiralligand" => Some(spec("ligand", Some("chiral ligand"), false)),
        "pligand" | "pliagnd" => Some(spec("ligand", Some("P ligand"), false)),
        "nligand" => Some(spec("ligand", Some("N ligand"), false)),
        "additive" => Some(spec("additive", None, false)),
        "arboh2" => Some(spec("nucleophile", Some("ArB(OH)2"), false)),
        "oxidant" => Some(spec("oxidant", None, false)),
        "reductant" => Some(spec("reductant", None, false)),
        "pc" => Some(spec("photosensitizer", Some("PC"), false)),
        "aq" => Some(spec("photosensitizer", Some("AQ"), false)),
        _ => None,
    }
}

pub fn canonical_unit(value: &str) -> String {
    match norm_token(value).as_str() {
        "eq" | "equiv" => "equiv".to_string(),
        "%" | "mol%" | "%mmol" => "mol%".to_string(),
        "ml" => "mL".to_string(),
        "ul" | "\u{00b5}l" | "\u{03bc}l" => "uL".to_string(),
        other => other.to_string(),
    }
}

pub fn split_conditions(value: &str) -> Vec<String> {
    let mut output = Vec::new();
    let mut buffer = String::new();
    let mut depth = 0usize;
    for character in normalize(value).chars() {
        match character {
            '(' | '\u{ff08}' => {
                depth += 1;
                buffer.push(character);
            }
            ')' | '\u{ff09}' => {
                depth = depth.saturating_sub(1);
                buffer.push(character);
            }
            '\n' | ',' | '\u{ff0c}' if depth == 0 => {
                if !buffer.trim().is_empty() {
                    output.push(buffer.trim().to_string());
                }
                buffer.clear();
            }
            _ => buffer.push(character),
        }
    }
    if !buffer.trim().is_empty() {
        output.push(buffer.trim().to_string());
    }
    output
}

pub fn extract_loading_tokens(value: &str) -> Vec<LoadingToken> {
    let loading = Regex::new(
        r"(?i)([0-9]+(?:\.[0-9]+)?)\s*(mol\s*%|%\s*mmol|%|equiv|eq|ml|ul|\x{00b5}l|\x{03bc}l|mmol)",
    )
    .unwrap();
    let normalized = normalize(value);
    let mut output = Vec::new();
    let mut depth = 0usize;
    let mut top_level_open = None;
    let mut segment_start = 0usize;
    for (index, character) in normalized.char_indices() {
        match character {
            '(' => {
                if depth == 0 {
                    top_level_open = Some(index);
                }
                depth += 1;
            }
            ')' if depth > 0 => {
                depth -= 1;
                if depth != 0 {
                    continue;
                }
                let Some(open) = top_level_open.take() else {
                    continue;
                };
                let inside = normalized[open + 1..index].trim();
                let Some(matched) = loading.captures_iter(inside).last() else {
                    continue;
                };
                let name = normalized[segment_start..open]
                    .trim_matches(|c: char| {
                        c.is_whitespace() || ",;:\u{ff0c}\u{ff1b}\u{3001}".contains(c)
                    })
                    .trim();
                let Some(value) = matched
                    .get(1)
                    .and_then(|capture| capture.as_str().parse().ok())
                else {
                    continue;
                };
                let Some(unit) = matched.get(2) else {
                    continue;
                };
                if !name.is_empty() {
                    output.push(LoadingToken {
                        name: name.to_string(),
                        inside: inside.to_string(),
                        value,
                        unit: canonical_unit(unit.as_str()),
                    });
                    segment_start = index + character.len_utf8();
                }
            }
            _ => {}
        }
    }
    output
}

pub fn parse_loading_cell(value: &str) -> Option<(String, f64, String)> {
    if let Some(token) = extract_loading_tokens(value).into_iter().next() {
        return Some((token.name, token.value, token.unit));
    }
    let simple = Regex::new(r"(?i)^\s*(.*?)\s+([0-9]+(?:\.[0-9]+)?)\s*(mol\s*%|%\s*mmol|%|equiv|eq|mmol|ml|ul|\x{00b5}l|\x{03bc}l)\.?\s*$").unwrap();
    let captures = simple.captures(value)?;
    Some((
        captures.get(1)?.as_str().trim().to_string(),
        captures.get(2)?.as_str().parse().ok()?,
        canonical_unit(captures.get(3)?.as_str()),
    ))
}

pub fn parse_solvent_mix(name: &str, inside: &str) -> Option<Vec<(String, f64, String)>> {
    if !name.contains('/') && !name.contains(':') && !name.contains('\u{ff1a}') {
        return None;
    }
    let names = name
        .split(['/', ':', '\u{ff1a}'])
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .collect::<Vec<_>>();
    if names.len() < 2 {
        return None;
    }
    let first = inside.split([',', '\u{ff0c}']).next()?.trim();
    let ratios = first
        .split(['/', ':', '\u{ff1a}'])
        .map(str::trim)
        .map(str::parse::<f64>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    if ratios.len() != names.len() {
        return None;
    }
    let loading = Regex::new(r"(?i)([0-9]+(?:\.[0-9]+)?)\s*(ml|ul|\x{00b5}l|\x{03bc}l)\b").unwrap();
    let capture = loading.captures_iter(inside).last()?;
    let total: f64 = capture.get(1)?.as_str().parse().ok()?;
    let unit = canonical_unit(capture.get(2)?.as_str());
    let sum: f64 = ratios.iter().sum();
    (sum > 0.0).then(|| {
        names
            .into_iter()
            .zip(ratios)
            .map(|(name, ratio)| (name.to_string(), total * ratio / sum, unit.clone()))
            .collect()
    })
}

pub fn loading_to_amount(value: f64, unit: &str, substrate_mmol: f64) -> Option<f64> {
    match canonical_unit(unit).as_str() {
        "equiv" => Some(substrate_mmol * value),
        "mol%" => Some(substrate_mmol * value / 100.0),
        "mmol" => Some(value),
        _ => None,
    }
}

pub fn is_temperature_header(value: &str) -> bool {
    let normalized = norm_token(value);
    let compact = compact_token(value);
    normalized == "t"
        || compact == "temp"
        || compact == "temperature"
        || matches!(
            normalized.as_str(),
            "t/c" | "t\u{00b0}c" | "toc" | "t\u{00ba}c" | "tc"
        )
        || compact == "toc"
        || compact == "tc"
}

pub fn parse_temperature(value: &str, allow_plain: bool) -> (Option<f64>, Option<String>) {
    let normalized = normalize(value);
    let lower = normalized.to_lowercase();
    if Regex::new(r"(?i)\b(?:r\.?\s*t\.?|room\s+temp(?:erature)?|ambient)\b")
        .unwrap()
        .is_match(&lower)
    {
        return (Some(25.0), Some("rt".to_string()));
    }
    if lower.contains("reflux") {
        return (None, Some("reflux".to_string()));
    }
    let temperature = Regex::new(
        r"(?i)(-?\d+(?:\.\d+)?)\s*(?:\x{00b0}\s*c|\x{2103}|degc|o\s*c|\x{00ba}\s*c|c)\b",
    )
    .unwrap();
    if let Some(capture) = temperature.captures(&normalized) {
        return (capture.get(1).and_then(|v| v.as_str().parse().ok()), None);
    }
    if allow_plain
        && Regex::new(r"^\s*[-+]?\d+(?:\.\d+)?\s*$")
            .unwrap()
            .is_match(&normalized)
    {
        return (normalized.trim().parse().ok(), None);
    }
    (None, None)
}

pub fn parse_atmosphere(value: &str) -> Option<String> {
    let compact = compact_token(value);
    let lower = value.to_lowercase();
    if compact == "ar" || lower.contains("argon") {
        Some("Ar".to_string())
    } else if compact == "n2" || lower.contains("nitrogen") {
        Some("N2".to_string())
    } else if lower.contains("air") {
        Some("air".to_string())
    } else {
        None
    }
}

pub fn parse_light(value: &str) -> (Option<String>, Option<f64>) {
    let wavelength = Regex::new(r"(?i)(\d{2,5}(?:\.\d+)?)\s*nm\b")
        .unwrap()
        .captures(value)
        .and_then(|c| c.get(1))
        .and_then(|v| v.as_str().parse().ok());
    let lower = value.to_lowercase();
    let is_light = wavelength.is_some()
        || [
            "led",
            "lamp",
            "light",
            "irradiat",
            "photo",
            "photolysis",
            "hv",
            "lambda",
        ]
        .iter()
        .any(|n| lower.contains(n))
        || value.contains('\u{03bb}')
        || value.contains('\u{03bd}');
    if !is_light {
        return (None, None);
    }
    (
        (!value.trim().is_empty()).then(|| value.trim().to_string()),
        wavelength,
    )
}

pub fn parse_time(value: &str) -> Option<String> {
    let capture = Regex::new(r"(?i)\b(\d+(?:\.\d+)?)\s*(s|sec|min|h|hr|hrs|hour|hours|day|days)\b")
        .unwrap()
        .captures(value)?;
    Some(format!(
        "{} {}",
        capture.get(1)?.as_str(),
        capture.get(2)?.as_str()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn condition_labels_are_strict_and_normalized() {
        assert_eq!(
            parse_condition_label("Chiral ligand").unwrap().role,
            "ligand"
        );
        assert_eq!(
            parse_condition_label("P liagnd").unwrap().detail.as_deref(),
            Some("P ligand")
        );
        assert!(parse_condition_label("Teperature").is_none());
    }

    #[test]
    fn temperature_and_loading_variants_match_legacy_contract() {
        assert!(is_temperature_header("T\no\nC"));
        assert_eq!(
            parse_temperature("rt", true),
            (Some(25.0), Some("rt".to_string()))
        );
        assert_eq!(parse_temperature("-20 \u{00b0}C", true).0, Some(-20.0));
        assert_eq!(canonical_unit("% mmol"), "mol%");
        assert_eq!(loading_to_amount(20.0, "% mmol", 0.1), Some(0.02));
    }

    #[test]
    fn loading_parser_preserves_nested_parentheses_in_chemical_names() {
        let tokens =
            extract_loading_tokens("Cu(CH3CN)4PF6 (5 mol%), ArB(OH)2 (1 equiv), ligand (6 mol%)");
        assert_eq!(tokens.len(), 3);
        assert_eq!(tokens[0].name, "Cu(CH3CN)4PF6");
        assert_eq!(tokens[0].value, 5.0);
        assert_eq!(tokens[0].unit, "mol%");
        assert_eq!(tokens[1].name, "ArB(OH)2");
        assert_eq!(tokens[1].value, 1.0);
        assert_eq!(tokens[1].unit, "equiv");
        assert_eq!(tokens[2].name, "ligand");
    }

    #[test]
    fn solvent_mix_supports_slash_colon_and_fullwidth_colon() {
        for (name, inside) in [
            ("DCM/DMA", "4/1, 0.75 mL"),
            ("DCM:DMA", "4:1, 0.75 mL"),
            ("DCM\u{ff1a}DMA", "4\u{ff1a}1, 0.75 mL"),
        ] {
            let parsed = parse_solvent_mix(name, inside).unwrap();
            assert_eq!(parsed[0], ("DCM".to_string(), 0.6, "mL".to_string()));
            assert!((parsed[1].1 - 0.15).abs() < 1e-9);
        }
    }
}
