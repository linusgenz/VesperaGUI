use mlua::{Lua, Table};
use std::path::PathBuf;
use regex::Regex;

//#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
//#[serde(rename_all = "kebab-case")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccentColor {
    Blue,
    Green,
    Yellow,
    Orange,
    Red,
    Purple,
    Brown,
}

impl AccentColor {
    fn from_str(s: &str) -> Option<Self> {
        match s {
            "blue" => Some(Self::Blue),
            "green" => Some(Self::Green),
            "yellow" => Some(Self::Yellow),
            "orange" => Some(Self::Orange),
            "red" => Some(Self::Red),
            "purple" => Some(Self::Purple),
            "brown" => Some(Self::Brown),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Blue => "blue",
            Self::Green => "green",
            Self::Yellow => "yellow",
            Self::Orange => "orange",
            Self::Red => "red",
            Self::Purple => "purple",
            Self::Brown => "brown",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ThemeConfig {
    pub dark_mode: bool,
    pub accent_color: AccentColor,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            dark_mode: true,
            accent_color: AccentColor::Blue,
        }
    }
}

pub fn config_path() -> PathBuf {
    PathBuf::from("/etc/vespera/theme.lua")
}

const DEFAULT_TEMPLATE: &str = r#"-- Vespera theme configuration
return {
  dark_mode = true,
  accent_color = "blue",
}
"#;


pub fn load() -> ThemeConfig {
    let path = config_path();

    if !path.exists() {
        println!("theme: not found, creating default config");
        if let Err(e) = save(&ThemeConfig::default()) {
            println!("theme: failed to create default config: {e}");
        }
    }

    let Ok(src) = std::fs::read_to_string(&path) else {
        println!("theme: still unreadable, falling back to in-memory defaults");
        return ThemeConfig::default();
    };

    let lua = Lua::new();
    let result: mlua::Result<ThemeConfig> = (|| {
        let table: Table = lua.load(&src).eval()?;
        let dark_mode: bool = table.get("dark_mode").unwrap_or(true);
        let accent_str: String = table.get("accent_color").unwrap_or_else(|_| "blue".into());
        let accent_color = AccentColor::from_str(&accent_str).unwrap_or(AccentColor::Blue);
        Ok(ThemeConfig { dark_mode, accent_color })
    })();

    println!("{:?}", result);

    result.unwrap_or_default()
}

pub fn save(cfg: &ThemeConfig) -> std::io::Result<()> {
    let path = config_path();

    // Falls schon eine Config existiert: Werte gezielt ersetzen, Rest (Kommentare etc.) erhalten.
    if let Ok(existing) = std::fs::read_to_string(&path) {
        let updated = update_values(&existing, cfg);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        return std::fs::write(path, updated);
    }

    // Keine Config vorhanden: Default-Template mit aktuellen Werten schreiben.
    let content = DEFAULT_TEMPLATE
        .replace("dark_mode = true", &format!("dark_mode = {}", cfg.dark_mode))
        .replace("accent_color = \"blue\"", &format!("accent_color = \"{}\"", cfg.accent_color.as_str()));

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, content)
}

fn update_values(src: &str, cfg: &ThemeConfig) -> String {
    let dark_mode_re = Regex::new(r"dark_mode\s*=\s*(true|false)").unwrap();
    let accent_re = Regex::new(r#"accent_color\s*=\s*"[^"]*""#).unwrap();

    let updated = dark_mode_re.replace(src, format!("dark_mode = {}", cfg.dark_mode).as_str());
    let updated = accent_re.replace(
        &updated,
        format!("accent_color = \"{}\"", cfg.accent_color.as_str()).as_str(),
    );

    updated.into_owned()
}