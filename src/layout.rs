use crate::model::{TableDraft, TextDraft};
use std::cmp::Ordering;

#[derive(Debug, Clone)]
struct Point {
    index: usize,
    text: String,
    x: f64,
    y: f64,
}

fn center(text: &TextDraft) -> Option<[f64; 2]> {
    let bounds = text.bounds?;
    Some([(bounds[0] + bounds[2]) * 0.5, (bounds[1] + bounds[3]) * 0.5])
}

fn normalized(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn cluster(values: impl Iterator<Item = f64>, tolerance: f64) -> Vec<f64> {
    let mut values = values.collect::<Vec<_>>();
    values.sort_by(|left, right| left.partial_cmp(right).unwrap_or(Ordering::Equal));
    let mut groups: Vec<Vec<f64>> = Vec::new();
    for value in values {
        if groups
            .last()
            .and_then(|group| group.last())
            .is_some_and(|last| (value - last).abs() <= tolerance)
        {
            groups.last_mut().unwrap().push(value);
        } else {
            groups.push(vec![value]);
        }
    }
    groups
        .into_iter()
        .map(|group| group.iter().sum::<f64>() / group.len() as f64)
        .collect()
}

pub fn split_tables(texts: &[TextDraft]) -> (Vec<TableDraft>, Vec<usize>) {
    let mut points = texts
        .iter()
        .enumerate()
        .filter_map(|(index, text)| {
            let [x, y] = center(text)?;
            (!text.text.trim().is_empty()).then(|| Point {
                index,
                text: text.text.trim().to_string(),
                x,
                y,
            })
        })
        .collect::<Vec<_>>();
    points.sort_by(|left, right| {
        left.y
            .partial_cmp(&right.y)
            .unwrap_or(Ordering::Equal)
            .then_with(|| left.x.partial_cmp(&right.x).unwrap_or(Ordering::Equal))
    });
    let mut rows: Vec<Vec<Point>> = Vec::new();
    for point in points {
        if rows.last().is_some_and(|row| {
            (row.iter().map(|item| item.y).sum::<f64>() / row.len() as f64 - point.y).abs() <= 3.5
        }) {
            rows.last_mut().unwrap().push(point);
        } else {
            rows.push(vec![point]);
        }
    }
    for row in &mut rows {
        row.sort_by(|left, right| left.x.partial_cmp(&right.x).unwrap_or(Ordering::Equal));
    }

    let mut tables = Vec::new();
    let mut used = Vec::new();
    for header_index in 0..rows.len() {
        let Some(entry) = rows[header_index]
            .iter()
            .find(|point| normalized(&point.text).eq_ignore_ascii_case("entry"))
        else {
            continue;
        };
        if used.contains(&entry.index) {
            continue;
        }
        let header = rows[header_index]
            .iter()
            .filter(|point| point.x >= entry.x - 2.0)
            .cloned()
            .collect::<Vec<_>>();
        let columns = cluster(header.iter().map(|point| point.x), 10.0);
        if columns.len() < 2 {
            continue;
        }
        let boundaries = columns
            .windows(2)
            .map(|pair| (pair[0] + pair[1]) * 0.5)
            .collect::<Vec<_>>();
        let column_for = |x: f64| {
            boundaries
                .iter()
                .take_while(|boundary| x > **boundary)
                .count()
        };
        let left = columns[0] - (columns[1] - columns[0]) * 0.6;
        let right = columns[columns.len() - 1]
            + (columns[columns.len() - 1] - columns[columns.len() - 2]) * 0.6;
        let mut selected_rows = vec![header_index];
        let mut expected: Option<usize> = None;
        let mut misses = 0;
        for (row_index, row) in rows.iter().enumerate().skip(header_index + 1) {
            let candidates = row
                .iter()
                .filter(|point| point.x >= left && point.x <= right)
                .collect::<Vec<_>>();
            let number = candidates
                .iter()
                .filter(|point| column_for(point.x) == 0)
                .find_map(|point| point.text.trim().parse::<usize>().ok());
            match number {
                Some(value) if expected.is_none() || expected == Some(value) => {
                    expected = Some(value + 1);
                    selected_rows.push(row_index);
                    misses = 0;
                }
                Some(_) => break,
                None => {
                    misses += 1;
                    if misses >= 3 {
                        break;
                    }
                }
            }
        }
        if selected_rows.len() < 2 {
            continue;
        }

        let row_y = selected_rows
            .iter()
            .map(|index| {
                rows[*index].iter().map(|point| point.y).sum::<f64>() / rows[*index].len() as f64
            })
            .collect::<Vec<_>>();
        let mut cells = vec![vec![Vec::<Point>::new(); columns.len()]; selected_rows.len()];
        for (out_row, source_row) in selected_rows.iter().enumerate() {
            for point in &rows[*source_row] {
                if point.x >= left && point.x <= right {
                    cells[out_row][column_for(point.x)].push(point.clone());
                }
            }
        }
        let y_min = row_y[0] - 3.5;
        let y_max = row_y[row_y.len() - 1] + 18.0;
        for row in &rows {
            for point in row {
                if point.x < left
                    || point.x > right
                    || point.y < y_min
                    || point.y > y_max
                    || cells
                        .iter()
                        .flatten()
                        .flatten()
                        .any(|item| item.index == point.index)
                {
                    continue;
                }
                let column = column_for(point.x);
                if column == 0 {
                    continue;
                }
                let target = (1..row_y.len())
                    .min_by(|left_index, right_index| {
                        (point.y - row_y[*left_index])
                            .abs()
                            .partial_cmp(&(point.y - row_y[*right_index]).abs())
                            .unwrap_or(Ordering::Equal)
                    })
                    .unwrap_or(1);
                cells[target][column].push(point.clone());
            }
        }
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        let grid = cells
            .into_iter()
            .map(|row| {
                row.into_iter()
                    .map(|mut fragments| {
                        fragments.sort_by(|left, right| {
                            left.y
                                .partial_cmp(&right.y)
                                .unwrap_or(Ordering::Equal)
                                .then_with(|| {
                                    left.x.partial_cmp(&right.x).unwrap_or(Ordering::Equal)
                                })
                        });
                        for point in &fragments {
                            used.push(point.index);
                            min_x = min_x.min(point.x);
                            min_y = min_y.min(point.y);
                            max_x = max_x.max(point.x);
                            max_y = max_y.max(point.y);
                        }
                        normalized(
                            &fragments
                                .into_iter()
                                .map(|point| point.text)
                                .collect::<Vec<_>>()
                                .join("\n"),
                        )
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        if grid
            .first()
            .and_then(|row| row.first())
            .is_some_and(|value| value.eq_ignore_ascii_case("entry"))
        {
            used.sort_unstable();
            used.dedup();
            tables.push(TableDraft {
                cells: grid,
                bounds: [min_x, min_y, max_x, max_y],
            });
        }
    }
    (tables, used)
}

pub fn text_center(text: &TextDraft) -> Option<[f64; 2]> {
    center(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(id: &str, value: &str, x: f64, y: f64) -> TextDraft {
        TextDraft {
            object_id: id.to_string(),
            bounds: Some([x, y, x + 1.0, y + 1.0]),
            text: value.to_string(),
            payload: json!({}),
        }
    }

    #[test]
    fn splits_entry_table_into_rows_and_columns() {
        let input = vec![
            text("h1", "Entry", 0.0, 0.0),
            text("h2", "Solvent", 50.0, 0.0),
            text("h3", "Yield", 100.0, 0.0),
            text("a1", "1", 0.0, 20.0),
            text("a2", "THF", 50.0, 20.0),
            text("a3", "80", 100.0, 20.0),
            text("b1", "2", 0.0, 40.0),
            text("b2", "DCM", 50.0, 40.0),
            text("b3", "trace", 100.0, 40.0),
        ];
        let (tables, used) = split_tables(&input);
        assert_eq!(tables[0].cells[1], ["1", "THF", "80"]);
        assert_eq!(used.len(), input.len());
    }
}
