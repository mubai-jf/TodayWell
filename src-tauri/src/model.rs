use serde::{Deserialize, Deserializer, Serialize};

fn deserialize_double_option<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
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
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub time: Option<Option<String>>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub reminder_at: Option<Option<i64>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_record_bonus_date: Option<String>,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountState {
    pub logged_in: bool,
    pub phone: Option<String>,
    pub sync_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncState {
    pub enabled: bool,
    pub syncing: bool,
    pub last_sync_at: Option<i64>,
    pub last_error: String,
    pub conflicts: i64,
    pub server_url: String,
}


#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn patch_tri_state_deserialization() {
        let p: EntryPatch = serde_json::from_value(json!({
            "title": "新标题",
            "time": "09:30"
        }))
        .unwrap();
        assert_eq!(p.title.as_deref(), Some("新标题"));
        assert_eq!(p.time, Some(Some("09:30".to_string())));
        assert_eq!(p.reminder_at, None, "缺失字段=不改");

        let cleared: EntryPatch = serde_json::from_value(json!({
            "content": "改内容",
            "time": null,
            "reminder_at": null
        }))
        .unwrap();
        assert_eq!(cleared.content.as_deref(), Some("改内容"));
        assert_eq!(cleared.time, Some(None), "显式 null=置空");
        assert_eq!(cleared.reminder_at, Some(None), "显式 null=置空");
    }
}
