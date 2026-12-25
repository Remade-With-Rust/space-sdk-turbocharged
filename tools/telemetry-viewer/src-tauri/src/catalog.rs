// SPDX-FileCopyrightText: Cloud Imperium Games
//
// SPDX-License-Identifier: LicenseRef-StarCitizen-Developer-Terms

//! Field catalog definitions and per-frame field readings, as the frontend receives them.

use sc_field_catalog::{FieldDef, Kind, Limits, Surface, Value, FIELDS};
use serde::Serialize;

use crate::proto::TelemetryStreamResponse;

#[derive(Serialize, Clone)]
pub struct JsLimits {
    pub warning: Option<f64>,
    pub danger: Option<f64>,
    pub critical: Option<f64>,
}

impl JsLimits {
    fn from_limits(limits: &Limits) -> Option<Self> {
        (!limits.is_empty()).then_some(Self {
            warning: limits.warning,
            danger: limits.danger,
            critical: limits.critical,
        })
    }
}

#[derive(Serialize, Clone)]
pub struct JsEnumState {
    pub ordinal: i32,
    pub name: &'static str,
}

#[derive(Serialize, Clone)]
pub struct JsFieldDef {
    pub id: &'static str,
    pub label: &'static str,
    pub long_label: Option<&'static str>,
    pub unit: Option<&'static str>,
    /// "scalar", "ratio01", "gauge", "enum", "bool" or "count".
    pub kind: &'static str,
    pub precision: Option<u8>,
    /// Where the reading turns bad as it falls, in display units.
    pub low: Option<JsLimits>,
    /// Where the reading turns bad as it rises, in display units.
    pub high: Option<JsLimits>,
    /// The members of a proto enum field, with the type prefix stripped.
    pub states: Option<Vec<JsEnumState>>,
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Scalar => "scalar",
        Kind::Ratio01 => "ratio01",
        Kind::Gauge => "gauge",
        Kind::Enum => "enum",
        Kind::Bool => "bool",
        Kind::Count => "count",
    }
}

impl From<&FieldDef> for JsFieldDef {
    fn from(def: &FieldDef) -> Self {
        Self {
            id: def.id,
            label: def.label,
            long_label: def.long_label,
            unit: def.unit,
            kind: kind_name(def.kind),
            precision: def.precision,
            low: JsLimits::from_limits(&def.low),
            high: JsLimits::from_limits(&def.high),
            states: def.states().map(|states| {
                states.iter().map(|s| JsEnumState { ordinal: s.ordinal, name: s.name }).collect()
            }),
        }
    }
}

pub fn definitions() -> Vec<JsFieldDef> {
    FIELDS.iter().map(Into::into).collect()
}

/// One catalog field in one frame. A field with no data in the frame has no reading.
///
/// [`write_reading`] writes it as JSON. A test compares that text with serde's.
#[cfg_attr(test, derive(Serialize))]
struct JsFieldReading<'a> {
    /// The catalog text with its unit, for example "1,250 m" or "ON".
    text: &'a str,
    /// `text` without the unit, for a layout that shows the unit apart.
    bare: &'a str,
    /// The unit at the end of `text`. None when `text` has none, for example "170.0k".
    unit: Option<&'a str>,
    /// The number in display units. None for text, enums, bools and sentinels such as "—".
    value: Option<f64>,
    /// The maximum of a gauge field, in the same units as `value`.
    max: Option<f64>,
    /// Bool and availability fields: true when on.
    on: Option<bool>,
    /// "warning", "danger" or "critical" when `value` is at or past a `low` or `high` limit.
    level: Option<&'static str>,
}

/// The finished JSON of every field's reading. Two of three readings are the same as in the frame before, so a
/// reading is written again only when its value changes.
#[derive(Default)]
pub struct Readings {
    /// One per catalog field, in catalog order.
    slots: Vec<Slot>,
    text: String,
}

#[derive(Default)]
struct Slot {
    /// The value that `json` shows. None before the first one.
    key: Option<(u8, u64)>,
    /// The value itself when it is text.
    word: String,
    /// `"id":{...}`
    json: Vec<u8>,
}

/// The kind and the raw bits of a value. By bits, 0.0 differs from -0.0 and a NaN equals itself.
/// Text needs a comparison of its own.
fn key(value: Value<'_>) -> (u8, u64) {
    let pair = |a: u32, b: u32| u64::from(a) << 32 | u64::from(b);
    match value {
        Value::F32(v) => (0, u64::from(v.to_bits())),
        Value::Bool(v) => (1, u64::from(v)),
        Value::I32(v) => (2, u64::from(v.cast_unsigned())),
        Value::I64(v) => (3, v.cast_unsigned()),
        Value::U32(v) => (4, u64::from(v)),
        Value::Enum { ordinal, .. } => (5, u64::from(ordinal.cast_unsigned())),
        Value::Gauge { current, max } => (6, pair(current.to_bits(), max.to_bits())),
        Value::Availability { enabled, active } => (7, pair(enabled.into(), active.into())),
        Value::Str(_) => (8, 0),
    }
}

impl Readings {
    /// Appends a JSON object with the reading of each catalog field that has data in the frame.
    /// The keys are the field ids, in catalog order.
    pub fn write(&mut self, out: &mut Vec<u8>, frame: &TelemetryStreamResponse) -> serde_json::Result<()> {
        self.slots.resize_with(FIELDS.len(), Slot::default);
        out.push(b'{');
        let mut first = true;
        for (def, slot) in FIELDS.iter().zip(&mut self.slots) {
            let Some(value) = def.read(frame) else { continue };
            let shown = slot.key == Some(key(value)) && !matches!(value, Value::Str(s) if s != slot.word);
            if !shown {
                slot.write(&mut self.text, def, value)?;
            }
            if !first {
                out.push(b',');
            }
            first = false;
            out.extend_from_slice(&slot.json);
        }
        out.push(b'}');
        Ok(())
    }
}

impl Slot {
    fn write(&mut self, text: &mut String, def: &'static FieldDef, value: Value<'_>) -> serde_json::Result<()> {
        self.key = None; // until the JSON is complete
        text.clear();
        sc_field_catalog::format_into(text, def, value, Surface::Title);
        self.json.clear();
        self.json.push(b'"');
        self.json.extend_from_slice(def.id.as_bytes()); // an id needs no escaping: a test checks it
        self.json.extend_from_slice(b"\":");
        write_reading(&mut self.json, &reading(def, value, text))?;
        if let Value::Str(word) = value {
            self.word.clear();
            self.word.push_str(word);
        }
        self.key = Some(key(value));
        Ok(())
    }
}

fn write_reading(out: &mut Vec<u8>, reading: &JsFieldReading<'_>) -> serde_json::Result<()> {
    out.extend_from_slice(b"{\"text\":");
    write_str(out, reading.text)?;
    out.extend_from_slice(b",\"bare\":");
    write_str(out, reading.bare)?;
    out.extend_from_slice(b",\"unit\":");
    match reading.unit {
        Some(unit) => write_str(out, unit)?,
        None => out.extend_from_slice(b"null"),
    }
    out.extend_from_slice(b",\"value\":");
    serde_json::to_writer(&mut *out, &reading.value)?;
    out.extend_from_slice(b",\"max\":");
    serde_json::to_writer(&mut *out, &reading.max)?;
    out.extend_from_slice(match reading.on {
        None => b",\"on\":null",
        Some(true) => b",\"on\":true",
        Some(false) => b",\"on\":false",
    });
    out.extend_from_slice(b",\"level\":");
    match reading.level {
        Some(level) => write_str(out, level)?,
        None => out.extend_from_slice(b"null"),
    }
    out.push(b'}');
    Ok(())
}

/// Copies plain text in one piece. serde_json writes text that needs escaping.
fn write_str(out: &mut Vec<u8>, text: &str) -> serde_json::Result<()> {
    if text.bytes().any(|b| b < b' ' || b == b'"' || b == b'\\') {
        return serde_json::to_writer(out, text);
    }
    out.push(b'"');
    out.extend_from_slice(text.as_bytes());
    out.push(b'"');
    Ok(())
}

/// `text` is the catalog text of `value` with its unit.
fn reading<'a>(def: &FieldDef, value: Value<'_>, text: &'a str) -> JsFieldReading<'a> {
    let numeric = matches!(
        value,
        Value::F32(_) | Value::I32(_) | Value::U32(_) | Value::I64(_) | Value::Gauge { .. }
    );
    let (bare, unit) = if numeric { split_unit(def, text) } else { (text, None) };
    let (number, max, on) = match value {
        Value::F32(v) => (display_number(def, f64::from(v)), None, None),
        Value::I32(v) => (display_number(def, f64::from(v)), None, None),
        Value::U32(v) => (display_number(def, f64::from(v)), None, None),
        #[allow(clippy::cast_precision_loss)] // the catalog formatter makes the same conversion
        Value::I64(v) => (display_number(def, v as f64), None, None),
        Value::Gauge { current, max } => (
            display_number(def, f64::from(current)),
            display_number(def, f64::from(max)),
            None,
        ),
        Value::Bool(v) => (None, None, Some(v)),
        Value::Availability { enabled, active } => (None, None, Some(enabled && active)),
        Value::Str(_) | Value::Enum { .. } => (None, None, None),
    };
    JsFieldReading {
        level: number.and_then(|n| level(def, n)),
        text,
        bare,
        unit,
        value: number,
        max,
        on,
    }
}

/// Applies the catalog transform. None where the formatter shows a sentinel instead of a number.
fn display_number(def: &FieldDef, raw: f64) -> Option<f64> {
    if !raw.is_finite() || (raw == 0.0 && def.zero_sentinel.is_some()) {
        return None;
    }
    if def.sentinel.is_some_and(|s| s.abs_ge.is_some_and(|limit| raw.abs() >= limit)) {
        return None;
    }
    Some(def.transform.map_or(raw, |t| raw * t.multiply))
}

/// Splits numeric text into number and unit. The unit can differ from the field's, as in "2.50 Gm".
fn split_unit<'a>(def: &FieldDef, text: &'a str) -> (&'a str, Option<&'a str>) {
    // The formatter writes "°" and "%" units with no space: "21.5°C", "73%".
    if let Some(unit) = def.unit.filter(|u| u.starts_with(['°', '%'])) {
        if let Some(bare) = text.strip_suffix(unit) {
            return (bare, Some(&text[bare.len()..]));
        }
    }
    match text.rsplit_once(' ') {
        Some((bare, unit)) if !unit.is_empty() && !unit.contains(|c: char| c.is_ascii_digit()) => {
            (bare, Some(unit))
        }
        _ => (text, None),
    }
}

/// `low` trips at or below a limit, `high` at or above. The worst level wins.
fn level(def: &FieldDef, value: f64) -> Option<&'static str> {
    let at = |pick: fn(&Limits) -> Option<f64>| {
        pick(&def.low).is_some_and(|l| value <= l) || pick(&def.high).is_some_and(|l| value >= l)
    };
    if at(|l| l.critical) {
        Some("critical")
    } else if at(|l| l.danger) {
        Some("danger")
    } else if at(|l| l.warning) {
        Some("warning")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto::{VehicleFrame, VehiclePowerState, VehicleState};

    #[test]
    fn every_catalog_field_has_a_definition() {
        assert_eq!(definitions().len(), FIELDS.len());
    }

    fn readings(frame: &TelemetryStreamResponse) -> serde_json::Value {
        let mut json = Vec::new();
        Readings::default().write(&mut json, frame).expect("readings are always valid JSON");
        serde_json::from_slice(&json).expect("the readings are valid JSON")
    }

    #[test]
    fn an_empty_frame_has_no_readings() {
        assert_eq!(readings(&TelemetryStreamResponse::default()), serde_json::json!({}));
    }

    #[test]
    fn the_readings_stand_in_catalog_order() {
        let frame = TelemetryStreamResponse {
            vehicle: Some(VehicleFrame {
                state: Some(VehicleState {
                    power: Some(VehiclePowerState::default()),
                    ..Default::default()
                }),
            }),
            ..Default::default()
        };
        let mut json = Vec::new();
        Readings::default().write(&mut json, &frame).unwrap();
        let json = String::from_utf8(json).unwrap();
        let places: Vec<_> = FIELDS
            .iter()
            .filter(|def| def.read(&frame).is_some())
            .map(|def| json.find(&format!("\"{}\":{{", def.id)).expect("the field has a reading"))
            .collect();
        assert!(places.len() > 1);
        assert!(places.is_sorted());
    }

    #[test]
    fn a_reading_is_written_as_serde_writes_it() {
        let numbers = [0.0, -0.0, 1.0, -137.25, 0.1, 1417.36, 1e-7, 1e9, f32::MAX, f32::NAN, f32::INFINITY];
        let mut values: Vec<_> = numbers.map(Value::F32).to_vec();
        values.extend(numbers.map(|current| Value::Gauge { current, max: 100.0 }));
        values.extend([0, 1, -5, i32::MAX].map(Value::I32));
        values.extend([0, 7, u32::MAX].map(Value::U32));
        values.extend([0, 1_234_567, i64::MIN].map(Value::I64));
        values.extend(["", "Aurora MR", "\"A\\B\"", "a\tb\nc\u{1}", "\u{7f} caf\u{e9} \u{1f680}"].map(Value::Str));
        for on in [false, true] {
            values.push(Value::Bool(on));
            values.push(Value::Availability { enabled: true, active: on });
            values.push(Value::Availability { enabled: false, active: on });
        }
        for def in FIELDS {
            let states = (0..12).filter_map(|ordinal| Some(Value::enum_at(def.states()?, ordinal)));
            for value in values.iter().copied().chain(states) {
                let text = sc_field_catalog::format(def, value, Surface::Title);
                let reading = reading(def, value, &text);
                let mut json = Vec::new();
                write_reading(&mut json, &reading).unwrap();
                assert_eq!(
                    String::from_utf8(json).unwrap(),
                    serde_json::to_string(&reading).unwrap(),
                    "`{}` with {value:?}",
                    def.id
                );
            }
        }
    }

    #[test]
    fn kept_readings_match_new_ones() {
        use crate::proto::{ActorEnvironment, ActorFrame, ActorState, ActorVitals, Gauge};
        let frame = |number: f32, name: &str, uec_balance: i64| TelemetryStreamResponse {
            actor: Some(ActorFrame {
                vitals: Some(ActorVitals {
                    health: Some(Gauge { current: number, max: 100.0 }),
                    heart_rate: number,
                    ..Default::default()
                }),
                state: Some(ActorState { player_name: name.to_owned(), uec_balance, ..Default::default() }),
                environment: Some(ActorEnvironment { external_temperature: number, ..Default::default() }),
            }),
            ..Default::default()
        };
        let gone = TelemetryStreamResponse::default();
        let steps = [
            frame(0.0, "", 0),
            frame(-0.0, "", 0),
            frame(f32::NAN, "A", 1),
            frame(f32::NAN, "A", 1),
            frame(1.0, "B", -1),
            gone.clone(),
            frame(1.0, "B", -1),
            frame(1.0, "", i64::MAX),
            gone,
        ];
        let mut kept = Readings::default();
        for step in &steps {
            let (mut a, mut b) = (Vec::new(), Vec::new());
            kept.write(&mut a, step).unwrap();
            Readings::default().write(&mut b, step).unwrap();
            assert_eq!(String::from_utf8(a).unwrap(), String::from_utf8(b).unwrap());
        }
    }

    #[test]
    fn a_field_id_needs_no_escaping() {
        for def in FIELDS {
            assert_eq!(serde_json::to_string(def.id).unwrap(), format!("\"{}\"", def.id));
        }
    }

    #[test]
    fn a_bool_field_reads_as_on() {
        let frame = TelemetryStreamResponse {
            vehicle: Some(VehicleFrame {
                state: Some(VehicleState {
                    power: Some(VehiclePowerState { shield_generators: true, ..Default::default() }),
                    ..Default::default()
                }),
            }),
            ..Default::default()
        };
        let shields = &readings(&frame)["pwr_shields"];
        assert_eq!(shields["text"], "ON");
        assert_eq!(shields["on"], true);
        assert!(shields["value"].is_null());
    }

    #[test]
    fn the_unit_is_split_as_shown() {
        let dist = sc_field_catalog::field("qt_dist").expect("qt_dist is in fields.toml");
        assert_eq!(split_unit(dist, "2.50 Gm"), ("2.50", Some("Gm")));
        assert_eq!(split_unit(dist, "850 m"), ("850", Some("m")));
        let temp = sc_field_catalog::field("ext_temp").expect("ext_temp is in fields.toml");
        assert_eq!(split_unit(temp, "21.5°C"), ("21.5", Some("°C")));
        assert_eq!(split_unit(temp, "\u{2014}"), ("\u{2014}", None));
    }

    #[test]
    fn limits_pick_the_worst_level() {
        let def = FIELDS
            .iter()
            .find(|d| d.high.is_empty() && d.low.critical.is_some() && d.low.warning.is_some())
            .expect("a field with only low limits, critical and warning");
        let (critical, warning) = (def.low.critical.unwrap(), def.low.warning.unwrap());
        assert_eq!(level(def, critical), Some("critical"));
        assert_eq!(level(def, warning), Some("warning"));
        assert_eq!(level(def, warning + 1.0), None);
    }
}
