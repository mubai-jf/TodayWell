use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub kind: String,
    pub date: String,
    pub time: Option<String>,
    pub title: String,
    pub content: String,
    pub reminder_at: Option<i64>,
    pub reminder_fired: i64,
    pub done_at: Option<i64>,
    pub xp_awarded_at: Option<i64>,
    pub deleted_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EntryInput {
    pub kind: String,
    pub date: String,
    #[serde(default)]
    pub time: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub reminder_at: Option<i64>,
}

/// 三态字段：外层 None = 未提供（不改），Some(None) = 显式置空，Some(Some(v)) = 改为 v
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EntryPatch {
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default)]
    pub time: Option<Option<String>>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub reminder_at: Option<Option<i64>>,
    #[serde(default)]
    pub done_at: Option<Option<i64>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Title {
    pub id: String,
    pub name: String,
    pub min_level: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileState {
    pub xp: i64,
    pub level: i32,
    pub level_start_xp: i64,
    pub next_level_xp: i64,
    pub is_max_level: bool,
    pub current_title_id: String,
    pub unlocked_title_ids: Vec<String>,
    pub titles: Vec<Title>,
    pub weekly_done_count: i64,
    pub weekly_limit: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupProfile {
    pub xp: i64,
    pub selected_title: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupFile {
    #[serde(rename = "schemaVersion")]
    pub schema_version: u32,
    #[serde(rename = "exportedAt")]
    pub exported_at: i64,
    pub entries: Vec<Entry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<BackupProfile>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ImportResult {
    pub created: u32,
    pub updated: u32,
    pub skipped: u32,
}
