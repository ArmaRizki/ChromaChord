//! The report must satisfy the JSON contract the app is built against.
//!
//! This is a small, purpose-built validator rather than a general JSON Schema
//! library: the schema only uses a handful of keywords, and a dev-dependency
//! that pulls in an HTTP client for a contract test is not worth it.

use ct_engine::{
    Analysis, AudioInfo, Diagnostics, Engine, Report, ReportSegment, Timings, SCHEMA_VERSION,
};
use ct_rhythm::{Bar, BarChord, Meter, Rhythm};
use ct_taxonomy::{ChordType, TypeSource};
use serde_json::Value;
use std::path::PathBuf;

fn schema() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../docs/chord-detection/schemas/analysis-result.schema.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    serde_json::from_str(&text).expect("schema is valid JSON")
}

fn errors(instance: &Value) -> Vec<String> {
    let schema = schema();
    let mut out = Vec::new();
    Validator { root: &schema }.check(&schema, instance, "$", &mut out);
    out
}

struct Validator<'a> {
    root: &'a Value,
}

impl Validator<'_> {
    fn check(&self, schema: &Value, instance: &Value, path: &str, out: &mut Vec<String>) {
        let Some(object) = schema.as_object() else {
            return;
        };

        if let Some(reference) = object.get("$ref").and_then(Value::as_str) {
            let pointer = reference.strip_prefix('#').unwrap_or(reference);
            match self.root.pointer(pointer) {
                Some(target) => self.check(target, instance, path, out),
                None => out.push(format!("{path}: unresolved $ref {reference}")),
            }
            return;
        }

        if let Some(types) = object.get("type") {
            let ok = match types {
                Value::String(t) => type_matches(t, instance),
                Value::Array(list) => list
                    .iter()
                    .any(|t| t.as_str().is_some_and(|t| type_matches(t, instance))),
                _ => true,
            };
            if !ok {
                out.push(format!("{path}: expected {types}, got {instance}"));
                return;
            }
        }

        if let Some(expected) = object.get("const") {
            if expected != instance {
                out.push(format!("{path}: expected {expected}, got {instance}"));
            }
        }

        if let Some(Value::Array(options)) = object.get("enum") {
            if !options.contains(instance) {
                out.push(format!("{path}: {instance} is not one of {options:?}"));
            }
        }

        if let Some(text) = instance.as_str() {
            if let Some(min) = object.get("minLength").and_then(Value::as_u64) {
                if (text.chars().count() as u64) < min {
                    out.push(format!("{path}: {text:?} is shorter than {min}"));
                }
            }
        }

        if let Some(number) = instance.as_f64() {
            if let Some(min) = object.get("minimum").and_then(Value::as_f64) {
                if number < min {
                    out.push(format!("{path}: {number} is below {min}"));
                }
            }
            if let Some(max) = object.get("maximum").and_then(Value::as_f64) {
                if number > max {
                    out.push(format!("{path}: {number} is above {max}"));
                }
            }
            if let Some(min) = object.get("exclusiveMinimum").and_then(Value::as_f64) {
                if number <= min {
                    out.push(format!("{path}: {number} must be greater than {min}"));
                }
            }
        }

        if let Some(value) = instance.as_object() {
            if let Some(required) = object.get("required").and_then(Value::as_array) {
                for key in required.iter().filter_map(Value::as_str) {
                    if !value.contains_key(key) {
                        out.push(format!("{path}: missing required property {key}"));
                    }
                }
            }

            let properties = object.get("properties").and_then(Value::as_object);
            if object.get("additionalProperties") == Some(&Value::Bool(false)) {
                if let Some(properties) = properties {
                    for key in value.keys() {
                        if !properties.contains_key(key) {
                            out.push(format!("{path}: unexpected property {key}"));
                        }
                    }
                }
            }
            if let Some(properties) = properties {
                for (key, sub) in properties {
                    if let Some(field) = value.get(key) {
                        self.check(sub, field, &format!("{path}.{key}"), out);
                    }
                }
            }
        }

        if let (Some(items), Some(array)) = (object.get("items"), instance.as_array()) {
            for (index, item) in array.iter().enumerate() {
                self.check(items, item, &format!("{path}[{index}]"), out);
            }
        }
    }
}

fn type_matches(name: &str, value: &Value) -> bool {
    match name {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "number" => value.is_number(),
        "integer" => {
            value.is_i64() || value.is_u64() || value.as_f64().is_some_and(|f| f.fract() == 0.0)
        }
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        _ => true,
    }
}

/// A report with the same shape the engine produces, built without running the
/// model, so the contract test does not depend on ONNX Runtime.
fn sample_report() -> Report {
    let bar_seconds = 2.0;
    let bars: Vec<Bar> = (0..4)
        .map(|index| {
            let start = index as f64 * bar_seconds;
            let end = start + bar_seconds;
            let name = if index % 2 == 0 { "C:maj" } else { "A:min" };
            Bar {
                index,
                start_seconds: start,
                end_seconds: end,
                chords: vec![BarChord {
                    name: name.to_string(),
                    start_seconds: start,
                    end_seconds: end,
                    share: 1.0,
                }],
                primary: Some(name.to_string()),
            }
        })
        .collect();

    let segments = vec![
        ReportSegment {
            start_sec: 0.0,
            end_sec: 4.0,
            root: 0,
            chord_type: ChordType::Maj,
            bass: None,
            raw_label: "C:maj".into(),
            type_source: TypeSource::Exact,
        },
        ReportSegment {
            start_sec: 4.0,
            end_sec: 8.0,
            root: 9,
            chord_type: ChordType::Min,
            bass: Some(3),
            raw_label: "A:min/b3".into(),
            type_source: TypeSource::Exact,
        },
    ];
    let diagrams = ct_engine::diagrams_for(&segments, 0, 3);
    assert_eq!(diagrams.len(), 2, "one diagram per distinct chord");

    Report {
        version: SCHEMA_VERSION,
        audio: AudioInfo {
            duration_sec: 8.0,
            sample_rate: 22_050,
            channels: Some(1),
        },
        rhythm: Rhythm {
            meter: Meter::FourFour,
            tempo_bpm: 120.0,
            beat_seconds: 0.5,
            bar_seconds,
            first_downbeat_seconds: 0.0,
            beat_fit: 1.0,
            bar_fit: 1.0,
            bars,
        },
        segments,
        diagrams,
        diagnostics: Some(Diagnostics {
            tuning: 0.03,
            tuning_bin: 53,
            frames: 344,
            frame_seconds: 0.023_219_954_648_526_078,
            analyzed_seconds: 8.0,
            timings: Timings::default(),
        }),
    }
}

#[test]
fn the_sample_report_matches_the_schema() {
    let value = serde_json::to_value(sample_report()).expect("serializes");
    let problems = errors(&value);
    assert!(problems.is_empty(), "schema violations:\n{}", problems.join("\n"));
}

#[test]
fn a_missing_required_field_is_reported() {
    let mut value = serde_json::to_value(sample_report()).unwrap();
    value["segments"][0].as_object_mut().unwrap().remove("rawLabel");

    let problems = errors(&value);
    assert!(
        problems.iter().any(|p| p.contains("rawLabel")),
        "expected a rawLabel error, got {problems:?}"
    );
}

#[test]
fn an_unknown_chord_type_is_reported() {
    let mut value = serde_json::to_value(sample_report()).unwrap();
    value["segments"][0]["type"] = Value::String("Hmin".into());

    let problems = errors(&value);
    assert!(
        problems.iter().any(|p| p.contains("Hmin")),
        "expected an enum error, got {problems:?}"
    );
}

#[test]
fn an_extra_property_is_reported() {
    let mut value = serde_json::to_value(sample_report()).unwrap();
    value["audio"]["bitrate"] = Value::from(320);

    let problems = errors(&value);
    assert!(
        problems.iter().any(|p| p.contains("bitrate")),
        "expected an additionalProperties error, got {problems:?}"
    );
}

/// When the model and runtime are available, validate what the engine really
/// emits, not just the hand-built sample.
#[test]
fn a_real_analysis_matches_the_schema() {
    let Ok(mut engine) = Engine::open_default() else {
        eprintln!("assets or runtime unavailable; skipping the live check");
        return;
    };

    let sample_rate = ct_engine::CANONICAL_SAMPLE_RATE;
    let n = sample_rate as usize * 2;
    let pcm: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f64 / sample_rate as f64;
            (2.0 * std::f64::consts::PI * 440.0 * t).sin() as f32
        })
        .collect();

    let analysis: Analysis = engine.analyze_pcm(&pcm, sample_rate).expect("analyses");
    let value = serde_json::to_value(analysis.report()).expect("serializes");
    let problems = errors(&value);
    assert!(problems.is_empty(), "schema violations:\n{}", problems.join("\n"));
}
