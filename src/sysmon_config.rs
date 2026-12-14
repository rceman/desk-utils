use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetConfig {
    pub width: i32,
    pub x_offset: i32,
    pub font_percent: i32,
    pub bar_height: i32,
}

impl Default for WidgetConfig {
    fn default() -> Self {
        Self {
            width: 560,
            x_offset: 0,
            font_percent: 60,
            bar_height: 3,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct IntegrationConfig {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub label: String,
    pub enabled: bool,
    pub cache_path: String,
    pub credentials_path: String,
    pub sessions_path: String,
    pub project_id: u32,
    pub user_id: u32,
    pub weekly_target_hours: f64,
    pub decimal_places: u32,
    pub api_key: String,
}

impl Default for IntegrationConfig {
    fn default() -> Self {
        Self {
            id: String::new(),
            kind: String::new(),
            label: String::new(),
            enabled: true,
            cache_path: String::new(),
            credentials_path: String::new(),
            sessions_path: String::new(),
            project_id: 0,
            user_id: 0,
            weekly_target_hours: 40.0,
            decimal_places: 1,
            api_key: String::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ActionConfig {
    pub id: String,
    pub label: String,
    pub path: String,
    pub args: String,
    pub verb: String,
    pub working_dir: String,
    pub enabled: bool,
}

impl Default for ActionConfig {
    fn default() -> Self {
        Self {
            id: String::new(),
            label: String::new(),
            path: String::new(),
            args: String::new(),
            verb: String::new(),
            working_dir: String::new(),
            enabled: true,
        }
    }
}

fn missing_config_version() -> u32 {
    0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct TrayConfig {
    #[serde(default = "missing_config_version")]
    pub config_version: u32,
    pub widget: WidgetConfig,
    pub integrations: Vec<IntegrationConfig>,
    pub actions: Vec<ActionConfig>,
}

impl Default for TrayConfig {
    fn default() -> Self {
        Self {
            config_version: 6,
            widget: WidgetConfig::default(),
            integrations: vec![
                IntegrationConfig {
                    id: "devin-main".into(),
                    kind: "devin".into(),
                    label: "DVN".into(),
                    cache_path: r"%USERPROFILE%\.devin_usage.json".into(),
                    ..IntegrationConfig::default()
                },
                IntegrationConfig {
                    id: "codex-main".into(),
                    kind: "codex".into(),
                    label: "CDX".into(),
                    cache_path: r"%USERPROFILE%\.codex\limits_cache.json".into(),
                    sessions_path: r"%USERPROFILE%\.codex\sessions".into(),
                    ..IntegrationConfig::default()
                },
                IntegrationConfig {
                    id: "worksnaps".into(),
                    kind: "worksnaps".into(),
                    label: "WORKSNAPS".into(),
                    ..IntegrationConfig::default()
                },
            ],
            actions: vec![
                ActionConfig {
                    id: "diskhound".into(),
                    label: "Open diskhound".into(),
                    path: r"{exe_dir}\diskhound.exe".into(),
                    ..ActionConfig::default()
                },
                ActionConfig {
                    id: "diskhound-admin".into(),
                    label: "Open diskhound as administrator".into(),
                    path: r"{exe_dir}\diskhound.exe".into(),
                    verb: "runas".into(),
                    ..ActionConfig::default()
                },
                ActionConfig {
                    id: "scrollshot".into(),
                    label: "Open ScrollShot".into(),
                    path: r"C:\Program Files\Python312\pythonw.exe".into(),
                    args: r#""{exe_dir}\tools\scrollshot\scrollshot.py""#.into(),
                    ..ActionConfig::default()
                },
                ActionConfig {
                    id: "video-toolkit".into(),
                    label: "Open VideoToolkit".into(),
                    path: r"{exe_dir}\tools\video_toolkit\VideoToolkit.exe".into(),
                    ..ActionConfig::default()
                },
                ActionConfig {
                    id: "dts-to-ac3".into(),
                    label: "Open DTS to AC3".into(),
                    path: "pythonw.exe".into(),
                    args: r#""{exe_dir}\tools\dts_to_ac3\dts_to_ac3_gui.py""#.into(),
                    ..ActionConfig::default()
                },
            ],
        }
    }
}

fn migrate_config(cfg: &mut TrayConfig) -> bool {
    let mut changed = false;
    if cfg.config_version < 2 {
        if !cfg.actions.iter().any(|action| action.id == "dts-to-ac3") {
            if let Some(action) = TrayConfig::default()
                .actions
                .into_iter()
                .find(|action| action.id == "dts-to-ac3")
            {
                cfg.actions.push(action);
            }
        }
        cfg.config_version = 2;
        changed = true;
    }
    if cfg.config_version < 3 {
        if let Some(action) = cfg
            .actions
            .iter_mut()
            .find(|action| action.id == "video-toolkit")
        {
            if action.path.eq_ignore_ascii_case(r"C:\Tools\VideoToolkit\VideoToolkit.exe") {
                action.path = r"{exe_dir}\tools\video_toolkit\VideoToolkit.exe".into();
            }
        }
        cfg.config_version = 3;
        changed = true;
    }
    if cfg.config_version < 4 {
        if let Some(integration) = cfg
            .integrations
            .iter_mut()
            .find(|integration| integration.id == "worksnaps" && integration.label == "WRK")
        {
            integration.label = "WORKSNAPS".into();
        }
        if cfg.widget.width == 420 {
            cfg.widget.width = 560;
        }
        cfg.config_version = 4;
        changed = true;
    }
    if cfg.config_version < 5 {
        if let Some(integration) = cfg
            .integrations
            .iter_mut()
            .find(|integration| integration.id == "worksnaps" || integration.kind == "worksnaps")
        {
            if integration.decimal_places == 0 {
                integration.decimal_places = 1;
            }
        }
        cfg.config_version = 5;
        changed = true;
    }
    if cfg.config_version < 6 {
        if let Some(integration) = cfg
            .integrations
            .iter_mut()
            .find(|integration| integration.id == "worksnaps" || integration.kind == "worksnaps")
        {
            integration.decimal_places = 1;
        }
        cfg.config_version = 6;
        changed = true;
    }
    changed
}

pub fn load_or_default(path: &str) -> TrayConfig {
    if let Ok(txt) = std::fs::read_to_string(path) {
        let txt = txt.trim_start_matches('\u{feff}');
        if let Ok(mut cfg) = serde_json::from_str::<TrayConfig>(txt) {
            if migrate_config(&mut cfg) {
                let _ = save(path, &cfg);
            }
            return cfg;
        }
        let backup = format!("{path}.bad");
        let _ = std::fs::copy(path, backup);
    }
    let cfg = TrayConfig::default();
    let _ = save(path, &cfg);
    cfg
}

pub fn save(path: &str, cfg: &TrayConfig) -> std::io::Result<()> {
    if let Some(parent) = std::path::Path::new(path).parent() {
        std::fs::create_dir_all(parent)?;
    }
    let txt = serde_json::to_string_pretty(cfg).unwrap_or_default();
    std::fs::write(path, txt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_utf8_bom_and_preserves_bad_json() {
        let base = std::env::temp_dir().join(format!(
            "desk-utils-config-test-{}-good.json",
            std::process::id()
        ));
        std::fs::write(&base, "\u{feff}{\"widget\":{\"width\":555}}").unwrap();
        let parsed = load_or_default(base.to_str().unwrap());
        assert_eq!(parsed.widget.width, 555);
        assert_eq!(parsed.config_version, 6);
        assert!(parsed
            .actions
            .iter()
            .any(|action| action.id == "dts-to-ac3"));
        assert!(parsed
            .actions
            .iter()
            .any(|action| action.id == "video-toolkit"
                && action.path == r"{exe_dir}\tools\video_toolkit\VideoToolkit.exe"));

        let migration = std::env::temp_dir().join(format!(
            "desk-utils-config-test-{}-v4.json",
            std::process::id()
        ));
        std::fs::write(
            &migration,
            r#"{"config_version":4,"integrations":[{"id":"worksnaps","type":"worksnaps","decimal_places":0}]}"#,
        )
        .unwrap();
        let migrated = load_or_default(migration.to_str().unwrap());
        assert_eq!(migrated.config_version, 6);
        assert_eq!(
            migrated
                .integrations
                .iter()
                .find(|integration| integration.id == "worksnaps")
                .unwrap()
                .decimal_places,
            1
        );
        let _ = std::fs::remove_file(&migration);

        let mut edited = parsed.clone();
        edited.actions.retain(|action| action.id != "dts-to-ac3");
        save(base.to_str().unwrap(), &edited).unwrap();
        let reparsed = load_or_default(base.to_str().unwrap());
        assert!(!reparsed
            .actions
            .iter()
            .any(|action| action.id == "dts-to-ac3"));
        let _ = std::fs::remove_file(&base);

        let bad = std::env::temp_dir().join(format!(
            "desk-utils-config-test-{}-bad.json",
            std::process::id()
        ));
        std::fs::write(&bad, "not json").unwrap();
        let _ = load_or_default(bad.to_str().unwrap());
        assert_eq!(
            std::fs::read_to_string(format!("{}.bad", bad.display())).unwrap(),
            "not json"
        );
        let _ = std::fs::remove_file(&bad);
        let _ = std::fs::remove_file(format!("{}.bad", bad.display()));
    }
}

pub fn expand_path(input: &str, exe_dir: &str) -> String {
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    let mut out = input
        .replace("{exe_dir}", exe_dir)
        .replace("{home}", &home)
        .replace("%USERPROFILE%", &home)
        .replace("%userprofile%", &home);
    loop {
        let Some(start) = out.find('%') else { break };
        let Some(end_rel) = out[start + 1..].find('%') else {
            break;
        };
        let end = start + 1 + end_rel;
        let name = out[start + 1..end].to_string();
        let value = std::env::var(&name).unwrap_or_default();
        let token = format!("%{name}%");
        out = out.replacen(&token, &value, 1);
        if value.is_empty() {
            break;
        }
    }
    out
}
