use mlua::{Lua, StdLib, Table, Value as LuaValue};
use std::path::{Path, PathBuf};
use zexium_shared_abi::{COLOR_SUFFIXES, ParamKind, ParamRowOwned, PluginError};

#[derive(Clone, Debug)]
pub struct LuaEffectSource {
    pub id: String,
    pub name: String,
    pub category: String,
    pub param_schema: Vec<ParamRowOwned>,
    pub slang: String,
    pub script_path: PathBuf,
}

fn sandboxed_lua() -> mlua::Result<Lua> {
    Lua::new_with(
        StdLib::TABLE | StdLib::STRING | StdLib::MATH,
        mlua::LuaOptions::new(),
    )
}

pub fn load(path: &Path) -> Result<LuaEffectSource, PluginError> {
    let src = std::fs::read_to_string(path)
        .map_err(|err| PluginError::Load(format!("{}: {err}", path.display())))?;
    let lua = sandboxed_lua().map_err(|err| PluginError::Runtime(err.to_string()))?;
    let chunk_name = path.to_string_lossy().into_owned();
    let value: LuaValue = lua
        .load(&src)
        .set_name(&chunk_name)
        .eval()
        .map_err(|err| PluginError::Runtime(err.to_string()))?;
    let table = match value {
        LuaValue::Table(t) => t,
        _ => return Err(PluginError::InvalidField("(戻り値はtableであること)")),
    };
    build_effect_source(&table, path)
}

pub fn load_dir(dir: &Path) -> Vec<LuaEffectSource> {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return Vec::new(),
    };
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("lua"))
        .collect();
    paths.sort();

    paths
        .into_iter()
        .filter_map(|path| match load(&path) {
            Ok(src) => Some(src),
            Err(err) => {
                eprintln!("[Zexium] Luaエフェクト読込失敗 {}: {err}", path.display());
                None
            }
        })
        .collect()
}

pub fn build_effect_source(table: &Table, path: &Path) -> Result<LuaEffectSource, PluginError> {
    let id: String = table
        .get("id")
        .map_err(|_| PluginError::MissingField("id"))?;
    let name: String = table
        .get("name")
        .map_err(|_| PluginError::MissingField("name"))?;
    let category: String = table
        .get("category")
        .map_err(|_| PluginError::MissingField("category"))?;
    let slang: String = table
        .get("slang")
        .map_err(|_| PluginError::MissingField("slang"))?;
    let params_table: Table = table
        .get("params")
        .map_err(|_| PluginError::MissingField("params"))?;

    let mut param_schema = Vec::new();
    for pair in params_table.sequence_values::<Table>() {
        let row = pair.map_err(|_| PluginError::InvalidField("params[i]"))?;
        param_schema.extend(expand_color(build_param_row(&row)?, &row));
    }

    Ok(LuaEffectSource {
        id,
        name,
        category,
        param_schema,
        slang,
        script_path: path.to_path_buf(),
    })
}

fn build_param_row(row: &Table) -> Result<ParamRowOwned, PluginError> {
    let key: String = row
        .get("key")
        .map_err(|_| PluginError::MissingField("params[i].key"))?;
    let label: String = row.get("label").unwrap_or_else(|_| key.clone());
    let kind_str: String = row
        .get("kind")
        .map_err(|_| PluginError::MissingField("params[i].kind"))?;
    let kind = parse_param_kind(&kind_str)?;

    let (min, max, step, default_float, enum_options) = match kind {
        ParamKind::Float => (
            row.get("min").unwrap_or(0.0),
            row.get("max").unwrap_or(1.0),
            row.get("step").unwrap_or(0.01),
            row.get("default").unwrap_or(0.0),
            Vec::new(),
        ),
        ParamKind::Bool => (0.0, 1.0, 1.0, row.get("default").unwrap_or(0.0), Vec::new()),
        ParamKind::Enum => {
            let opts: Table = row
                .get("options")
                .map_err(|_| PluginError::MissingField("params[i].options"))?;
            let options: Vec<String> =
                opts.sequence_values::<String>()
                    .collect::<Result<_, _>>()
                    .map_err(|_| PluginError::InvalidField("params[i].options"))?;
            if options.is_empty() {
                return Err(PluginError::InvalidField("params[i].options"));
            }
            (0.0, (options.len() - 1) as f32, 1.0, 0.0, options)
        }
        ParamKind::CheckSection => (0.0, 1.0, 1.0, row.get("default").unwrap_or(0.0), Vec::new()),
        ParamKind::Text
        | ParamKind::FilePath
        | ParamKind::Track
        | ParamKind::Separator
        | ParamKind::Group
        | ParamKind::Folder
        | ParamKind::Color
        | ParamKind::Button
        | ParamKind::Data
        | ParamKind::TrackGroup => (0.0, 0.0, 0.0, 0.0, Vec::new()),
    };

    Ok(ParamRowOwned {
        key,
        label,
        kind,
        min,
        max,
        step,
        default_float,
        enum_options,
    })
}

/// 色の宣言 1 件を R, G, B, A の 4 行にする。`default` は `{r, g, b, a}`。
fn expand_color(row: ParamRowOwned, table: &Table) -> Vec<ParamRowOwned> {
    if row.kind != ParamKind::Color {
        return vec![row];
    }
    let default: Option<Table> = table.get("default").ok();
    COLOR_SUFFIXES
        .iter()
        .zip(1..)
        .map(|(suffix, channel)| ParamRowOwned {
            key: format!("{}{suffix}", row.key),
            max: 1.0,
            default_float: default
                .as_ref()
                .and_then(|values| values.get(channel).ok())
                .unwrap_or(1.0),
            ..row.clone()
        })
        .collect()
}

fn parse_param_kind(s: &str) -> Result<ParamKind, PluginError> {
    Ok(match s {
        "float" => ParamKind::Float,
        "bool" => ParamKind::Bool,
        "color" => ParamKind::Color,
        "enum" => ParamKind::Enum,
        "text" => ParamKind::Text,
        "filepath" => ParamKind::FilePath,
        "track" => ParamKind::Track,
        "separator" => ParamKind::Separator,
        "group" => ParamKind::Group,
        "folder" => ParamKind::Folder,
        "button" => ParamKind::Button,
        "checksection" => ParamKind::CheckSection,
        "data" => ParamKind::Data,
        "trackgroup" => ParamKind::TrackGroup,
        other => return Err(PluginError::Unknown(other.to_owned())),
    })
}
