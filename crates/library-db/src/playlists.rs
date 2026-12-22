use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SmartField {
    Codec,
    Lossless,
    SampleRateHz,
    BitrateKbps,
    Genre,
    Artist,
    Album,
    Title,
    Folder,
    Year,
    AddedWithinDays,
    PlayCount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SmartOp {
    Equals,
    NotEquals,
    Contains,
    GreaterThan,
    LessThan,
    AtLeast,
    AtMost,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmartRule {
    pub field: SmartField,
    pub op: SmartOp,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmartPlaylistSpec {
    pub match_all: bool,
    pub rules: Vec<SmartRule>,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistDetail {
    pub id: String,
    pub name: String,
    pub is_smart: bool,
    pub rules: Option<SmartPlaylistSpec>,
    pub track_count: u32,
    pub updated_at_unix: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedEqPreset {
    pub name: String,
    pub preamp_db: f32,
    pub bands_json: String,
    pub updated_at_unix: i64,
}

pub fn default_smart_playlists() -> Vec<(&'static str, &'static str, SmartPlaylistSpec)> {
    vec![
        (
            "smart-hires-lossless",
            "Hi-Res Lossless",
            SmartPlaylistSpec {
                match_all: true,
                rules: vec![
                    SmartRule {
                        field: SmartField::Lossless,
                        op: SmartOp::Equals,
                        value: "true".into(),
                    },
                    SmartRule {
                        field: SmartField::SampleRateHz,
                        op: SmartOp::AtLeast,
                        value: "48000".into(),
                    },
                ],
                limit: None,
            },
        ),
        (
            "smart-recent-30d",
            "Added Last 30 Days",
            SmartPlaylistSpec {
                match_all: true,
                rules: vec![SmartRule {
                    field: SmartField::AddedWithinDays,
                    op: SmartOp::AtMost,
                    value: "30".into(),
                }],
                limit: Some(100),
            },
        ),
        (
            "smart-studio-flac",
            "Studio FLAC",
            SmartPlaylistSpec {
                match_all: true,
                rules: vec![SmartRule {
                    field: SmartField::Codec,
                    op: SmartOp::Equals,
                    value: "FLAC".into(),
                }],
                limit: None,
            },
        ),
    ]
}

/// Builds a parameterized SQL `WHERE` clause and bound string/integer parameters for a `SmartPlaylistSpec`.
pub fn compile_smart_where(spec: &SmartPlaylistSpec, now_unix: i64) -> (String, Vec<rusqlite::types::Value>) {
    if spec.rules.is_empty() {
        return ("1=1".to_string(), Vec::new());
    }

    let mut clauses = Vec::new();
    let mut params = Vec::new();

    for rule in &spec.rules {
        let val = rule.value.trim();
        match rule.field {
            SmartField::Lossless => {
                let flag = if matches!(val.to_ascii_lowercase().as_str(), "true" | "1" | "yes") {
                    1i64
                } else {
                    0i64
                };
                let cmp = if rule.op == SmartOp::NotEquals { "!=" } else { "=" };
                clauses.push(format!("t.lossless {cmp} ?"));
                params.push(rusqlite::types::Value::Integer(flag));
            }
            SmartField::AddedWithinDays => {
                let days = val.parse::<i64>().unwrap_or(30).max(0);
                let cutoff = now_unix.saturating_sub(days.saturating_mul(86_400));
                clauses.push("t.added_at >= ?".to_string());
                params.push(rusqlite::types::Value::Integer(cutoff));
            }
            SmartField::PlayCount => {
                let count = val.parse::<i64>().unwrap_or(0);
                let op = sql_numeric_op(rule.op);
                clauses.push(format!(
                    "(SELECT COUNT(*) FROM play_sessions ps WHERE ps.track_id = t.id AND ps.skipped = 0) {op} ?"
                ));
                params.push(rusqlite::types::Value::Integer(count));
            }
            SmartField::SampleRateHz | SmartField::BitrateKbps | SmartField::Year => {
                let col = match rule.field {
                    SmartField::SampleRateHz => "t.sample_rate_hz",
                    SmartField::BitrateKbps => "t.bitrate_kbps",
                    SmartField::Year => "COALESCE(t.year, 0)",
                    _ => unreachable!(),
                };
                let num = val.parse::<i64>().unwrap_or(0);
                let op = sql_numeric_op(rule.op);
                clauses.push(format!("{col} {op} ?"));
                params.push(rusqlite::types::Value::Integer(num));
            }
            SmartField::Codec
            | SmartField::Genre
            | SmartField::Artist
            | SmartField::Album
            | SmartField::Title
            | SmartField::Folder => {
                let col = match rule.field {
                    SmartField::Codec => "t.codec",
                    SmartField::Genre => "COALESCE(t.genre, '')",
                    SmartField::Artist => "t.artist",
                    SmartField::Album => "t.album",
                    SmartField::Title => "t.title",
                    SmartField::Folder => "t.folder",
                    _ => unreachable!(),
                };
                match rule.op {
                    SmartOp::Contains => {
                        let escaped = val
                            .replace('\\', "\\\\")
                            .replace('%', "\\%")
                            .replace('_', "\\_");
                        clauses.push(format!("{col} LIKE ? ESCAPE '\\' COLLATE NOCASE"));
                        params.push(rusqlite::types::Value::Text(format!("%{escaped}%")));
                    }
                    SmartOp::NotEquals => {
                        clauses.push(format!("{col} != ? COLLATE NOCASE"));
                        params.push(rusqlite::types::Value::Text(val.to_string()));
                    }
                    _ => {
                        clauses.push(format!("{col} = ? COLLATE NOCASE"));
                        params.push(rusqlite::types::Value::Text(val.to_string()));
                    }
                }
            }
        }
    }

    let joiner = if spec.match_all { " AND " } else { " OR " };
    (format!("({})", clauses.join(joiner)), params)
}

fn sql_numeric_op(op: SmartOp) -> &'static str {
    match op {
        SmartOp::Equals => "=",
        SmartOp::NotEquals => "!=",
        SmartOp::GreaterThan => ">",
        SmartOp::LessThan => "<",
        SmartOp::AtLeast => ">=",
        SmartOp::AtMost => "<=",
        SmartOp::Contains => "=",
    }
}
