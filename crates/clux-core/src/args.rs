//! Builds JVM and game argument lists from a version JSON.
//!
//! Argument templates come straight from Mojang's version JSON. Placeholders
//! like `${auth_player_name}` or `${classpath}` are replaced with launch
//! values; conditional entries are filtered through the same rule evaluator
//! used for libraries.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::Regex;

use crate::account::Account;
use crate::rules::{RuleContext, rules_allow};
use crate::version::{Argument, VersionJson};
use crate::{LAUNCHER_NAME, LAUNCHER_VERSION};

pub const DEFAULT_MEMORY_MIN_MB: u32 = 512;
pub const DEFAULT_MEMORY_MAX_MB: u32 = 2048;

/// Values needed to turn a version JSON into command line arguments.
#[derive(Debug, Clone)]
pub struct LaunchOptions {
    /// Value passed to `--version` (usually the instance's version id).
    pub version_id: String,
    pub game_dir: PathBuf,
    pub natives_dir: PathBuf,
    pub assets_dir: PathBuf,
    /// Asset index id, e.g. `29`.
    pub asset_index_id: String,
    /// Absolute classpath entries, in order.
    pub classpath: Vec<PathBuf>,
    /// Logging argument template and the config file it should point at.
    pub logging: Option<(String, PathBuf)>,
    pub account: Account,
    pub memory_min_mb: u32,
    pub memory_max_mb: u32,
    /// Optional custom window size. Sets the `has_custom_resolution` feature.
    pub resolution: Option<(u32, u32)>,
    pub extra_jvm_args: Vec<String>,
    pub extra_game_args: Vec<String>,
}

impl LaunchOptions {
    /// Rule context for argument evaluation: host OS plus launcher features.
    pub fn rule_context(&self) -> RuleContext {
        let mut ctx = RuleContext::host();
        ctx.features.insert(
            "has_custom_resolution".to_string(),
            self.resolution.is_some(),
        );
        // Features that stay off for now.
        for name in [
            "is_demo_user",
            "has_quick_plays_support",
            "is_quick_play_singleplayer",
            "is_quick_play_multiplayer",
            "is_quick_play_realms",
        ] {
            ctx.features.insert(name.to_string(), false);
        }
        ctx
    }

    fn placeholders(&self, ctx: &RuleContext) -> HashMap<String, String> {
        let mut map = HashMap::new();
        let account = &self.account;
        map.insert("auth_player_name".into(), account.username.clone());
        map.insert("version_name".into(), self.version_id.clone());
        map.insert("game_directory".into(), self.game_dir.display().to_string());
        map.insert("assets_root".into(), self.assets_dir.display().to_string());
        map.insert("assets_index_name".into(), self.asset_index_id.clone());
        map.insert("auth_uuid".into(), account.uuid.clone());
        map.insert("auth_access_token".into(), account.access_token.clone());
        map.insert(
            "auth_session".into(),
            format!("token:{}:{}", account.access_token, account.uuid),
        );
        map.insert("clientid".into(), account.client_id.clone());
        map.insert("auth_xuid".into(), account.xuid.clone());
        map.insert("user_type".into(), account.user_type.clone());
        map.insert(
            "natives_directory".into(),
            self.natives_dir.display().to_string(),
        );
        map.insert("launcher_name".into(), LAUNCHER_NAME.to_string());
        map.insert("launcher_version".into(), LAUNCHER_VERSION.to_string());
        map.insert(
            "classpath".into(),
            std::env::join_paths(&self.classpath)
                .map(|joined| joined.to_string_lossy().into_owned())
                .unwrap_or_default(),
        );
        if let Some((width, height)) = self.resolution {
            map.insert("resolution_width".into(), width.to_string());
            map.insert("resolution_height".into(), height.to_string());
        }
        let _ = ctx;
        map
    }
}

fn placeholder_regex() -> &'static Regex {
    static REGEX: OnceLock<Regex> = OnceLock::new();
    REGEX.get_or_init(|| Regex::new(r"\$\{([A-Za-z0-9_]+)\}").expect("regex valid"))
}

/// Replaces every `${name}` with its value; unknown names become empty.
pub fn substitute(template: &str, values: &HashMap<String, String>) -> String {
    placeholder_regex()
        .replace_all(template, |captures: &regex::Captures| {
            values.get(&captures[1]).cloned().unwrap_or_default()
        })
        .into_owned()
}

fn argument_values(argument: &Argument, ctx: &RuleContext) -> Vec<String> {
    match argument {
        Argument::Plain(value) => vec![value.clone()],
        Argument::Conditional { rules, value } => {
            if !rules_allow(Some(rules), ctx) {
                return Vec::new();
            }
            match value {
                crate::version::ArgumentValue::One(one) => vec![one.clone()],
                crate::version::ArgumentValue::Many(many) => many.clone(),
            }
        }
    }
}

/// Builds the JVM arguments (memory, manifest JVM args, logging, extras)
/// without the main class or game arguments.
pub fn build_jvm_args(version: &VersionJson, options: &LaunchOptions) -> Vec<String> {
    let ctx = options.rule_context();
    let placeholders = options.placeholders(&ctx);

    let mut args: Vec<String> = Vec::new();
    if options.memory_min_mb > 0 {
        args.push(format!("-Xms{}m", options.memory_min_mb));
    }
    if options.memory_max_mb > 0 {
        args.push(format!("-Xmx{}m", options.memory_max_mb));
    }

    let mut logging_added = false;
    let mut append_logging = |args: &mut Vec<String>| {
        if logging_added {
            return;
        }
        logging_added = true;
        if let Some((template, path)) = &options.logging {
            let mut values = placeholders.clone();
            values.insert("path".to_string(), path.display().to_string());
            args.push(substitute(template, &values));
        }
    };

    match &version.arguments {
        Some(arguments) => {
            for entry in &arguments.jvm {
                for raw in argument_values(entry, &ctx) {
                    args.push(substitute(&raw, &placeholders));
                }
            }
            append_logging(&mut args);
        }
        None => {
            // Pre-1.13 versions: fixed JVM arguments, plus logging if present.
            args.push(format!(
                "-Djava.library.path={}",
                options.natives_dir.display()
            ));
            args.push("-cp".to_string());
            args.push(placeholders.get("classpath").cloned().unwrap_or_default());
            append_logging(&mut args);
        }
    }

    args.extend(options.extra_jvm_args.iter().cloned());
    args
}

/// Builds the arguments that follow the main class.
pub fn build_game_args(version: &VersionJson, options: &LaunchOptions) -> Vec<String> {
    let ctx = options.rule_context();
    let mut placeholders = options.placeholders(&ctx);
    placeholders.insert("version_type".into(), version.version_type.clone());

    let mut args: Vec<String> = Vec::new();
    match &version.arguments {
        Some(arguments) => {
            for entry in &arguments.game {
                for raw in argument_values(entry, &ctx) {
                    args.push(substitute(&raw, &placeholders));
                }
            }
        }
        None => {
            if let Some(legacy) = &version.minecraft_arguments {
                for raw in legacy.split_whitespace() {
                    args.push(substitute(raw, &placeholders));
                }
            }
        }
    }

    // A few legacy templates use `${version_type}` or `${auth_session}` that
    // have no modern equivalent; substitute already ran, nothing else to do.
    args.extend(options.extra_game_args.iter().cloned());
    args
}

/// Convenience wrapper returning `(jvm_args, game_args)`.
pub fn build_arguments(
    version: &VersionJson,
    options: &LaunchOptions,
) -> (Vec<String>, Vec<String>) {
    (
        build_jvm_args(version, options),
        build_game_args(version, options),
    )
}

/// Replaces `${...}` in a single value. Exposed for callers that build extra
/// arguments (for example quick play) with the same rules.
pub fn substitute_one(template: &str, key: &str, value: &str) -> String {
    let mut map = HashMap::new();
    map.insert(key.to_string(), value.to_string());
    substitute(template, &map)
}

/// True when `path` is on the classpath list (helper for tests/tools).
pub fn classpath_contains(classpath: &[PathBuf], path: &Path) -> bool {
    classpath.iter().any(|entry| entry == path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::{AccountProvider, OfflineAccount};

    fn fixture(id: &str) -> VersionJson {
        let path = format!("{}/tests/fixtures/{}.json", env!("CARGO_MANIFEST_DIR"), id);
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    fn sample_options() -> LaunchOptions {
        let account = OfflineAccount::new("Israa").unwrap().account().unwrap();
        LaunchOptions {
            version_id: "1.21.11".to_string(),
            game_dir: PathBuf::from(r"D:\Clux\instances\1.21.11\game"),
            natives_dir: PathBuf::from(r"D:\Clux\natives\abc123"),
            assets_dir: PathBuf::from(r"D:\Clux\assets"),
            asset_index_id: "29".to_string(),
            classpath: vec![
                PathBuf::from(r"D:\Clux\versions\1.21.11\1.21.11.jar"),
                PathBuf::from(r"D:\Clux\libraries\org\lwjgl\lwjgl\3.3.3\lwjgl-3.3.3.jar"),
            ],
            logging: Some((
                "-Dlog4j.configurationFile=${path}".to_string(),
                PathBuf::from(r"D:\Clux\assets\logging\client-1.21.2.xml"),
            )),
            account,
            memory_min_mb: 512,
            memory_max_mb: 2048,
            resolution: None,
            extra_jvm_args: Vec::new(),
            extra_game_args: Vec::new(),
        }
    }

    fn value_after<'a>(args: &'a [String], flag: &str) -> &'a str {
        let index = args
            .iter()
            .position(|arg| arg == flag)
            .unwrap_or_else(|| panic!("flag {flag} tidak ada di {args:?}"));
        args.get(index + 1).map(String::as_str).unwrap_or("")
    }

    #[test]
    fn empty_view_works() {
        // `LaunchOptions` has no `Default` (paths/account required); this test
        // only documents the public constants used by the CLI and UI.
        assert_eq!(DEFAULT_MEMORY_MIN_MB, 512);
        assert_eq!(DEFAULT_MEMORY_MAX_MB, 2048);
        assert_eq!(LAUNCHER_NAME, "Clux Launcher");
    }

    #[test]
    fn builds_jvm_and_game_args_for_1_21_11() {
        let version = fixture("1.21.11");
        let options = sample_options();
        let (jvm, game) = build_arguments(&version, &options);

        assert_eq!(jvm[0], "-Xms512m");
        assert_eq!(jvm[1], "-Xmx2048m");
        assert!(jvm.contains(&format!(
            "-Djava.library.path={}",
            options.natives_dir.display()
        )));
        assert!(jvm.contains(&"-Dminecraft.launcher.brand=Clux Launcher".to_string()));
        assert!(jvm.contains(&format!("-Dminecraft.launcher.version={LAUNCHER_VERSION}")));
        assert!(jvm.contains(
            &"-Dlog4j.configurationFile=D:\\Clux\\assets\\logging\\client-1.21.2.xml".to_string()
        ));
        assert!(jvm.contains(&"-XX:HeapDumpPath=MojangTricksIntelDriversForPerformance_javaw.exe_minecraft.exe.heapdump".to_string()));
        // macOS / x86-only arguments must be filtered out on Windows x64.
        assert!(!jvm.iter().any(|arg| arg == "-XstartOnFirstThread"));
        assert!(!jvm.iter().any(|arg| arg == "-Xss1M"));
        let cp = value_after(&jvm, "-cp");
        assert_eq!(
            cp,
            r"D:\Clux\versions\1.21.11\1.21.11.jar;D:\Clux\libraries\org\lwjgl\lwjgl\3.3.3\lwjgl-3.3.3.jar"
        );
        assert_eq!(
            jvm.last().map(String::as_str),
            Some("-Dlog4j.configurationFile=D:\\Clux\\assets\\logging\\client-1.21.2.xml")
        );

        assert_eq!(value_after(&game, "--username"), "Israa");
        assert_eq!(value_after(&game, "--version"), "1.21.11");
        assert_eq!(
            value_after(&game, "--gameDir"),
            r"D:\Clux\instances\1.21.11\game"
        );
        assert_eq!(value_after(&game, "--assetsDir"), r"D:\Clux\assets");
        assert_eq!(value_after(&game, "--assetIndex"), "29");
        assert_eq!(value_after(&game, "--uuid"), options.account.uuid);
        assert_eq!(value_after(&game, "--accessToken"), "0");
        // 1.21.11's manifest no longer sends --userType; only what the version
        // JSON declares is passed through.
        assert!(!game.contains(&"--userType".to_string()));
        assert_eq!(value_after(&game, "--versionType"), "release");
        assert!(game.contains(&"--clientId".to_string()));
        assert!(!game.contains(&"--demo".to_string()));
        assert!(!game.contains(&"--width".to_string()));
        for arg in jvm.iter().chain(game.iter()) {
            assert!(!arg.contains("${"), "placeholder tersisa: {arg}");
        }
    }

    #[test]
    fn custom_resolution_enables_manifest_width_height_args() {
        let version = fixture("1.21.4");
        let mut options = sample_options();
        options.resolution = Some((1280, 720));
        let (_, game) = build_arguments(&version, &options);
        assert_eq!(value_after(&game, "--width"), "1280");
        assert_eq!(value_after(&game, "--height"), "720");
    }

    #[test]
    fn older_versions_use_the_same_pipeline() {
        for (id, java) in [
            ("1.20.4", 17u32),
            ("1.21.4", 21),
            ("26.1.2", 25),
            ("26.4.1", 25),
        ] {
            let version = fixture(id);
            assert_eq!(version.java_major(), java);
            let (jvm, game) = build_arguments(&version, &sample_options());
            assert!(jvm.contains(&"-cp".to_string()));
            assert!(value_after(&jvm, "-cp").contains("1.21.11.jar"));
            assert_eq!(value_after(&game, "--username"), "Israa");
            assert!(game.contains(&"--accessToken".to_string()));
            if id == "1.20.4" {
                assert_eq!(value_after(&game, "--userType"), "legacy");
            }
            for arg in jvm.iter().chain(game.iter()) {
                assert!(!arg.contains("${"), "{id}: placeholder tersisa: {arg}");
            }
        }
    }

    #[test]
    fn version_26_4_uses_native_subfolders_and_passes_modern_jvm_flags() {
        let version = fixture("26.4.1");
        let mut options = sample_options();
        options.extra_game_args = vec!["--graphicsBackend".to_string(), "opengl".to_string()];
        let (jvm, game) = build_arguments(&version, &options);
        let natives = options.natives_dir.display().to_string();
        assert!(jvm.contains(&format!("-Djava.library.path={natives}/java")));
        assert!(jvm.contains(&format!("-Djna.tmpdir={natives}/jna")));
        assert!(jvm.contains(&format!(
            "-Dorg.lwjgl.system.SharedLibraryExtractPath={natives}/lwjgl"
        )));
        assert!(jvm.contains(&format!("-Dio.netty.native.workdir={natives}/netty")));
        // Java 25 flag set from the 26.4 manifest arrives intact.
        assert!(jvm.contains(&"--enable-native-access=ALL-UNNAMED".to_string()));
        assert!(jvm.contains(&"-XX:StackShadowPages=32".to_string()));
        assert!(!jvm.iter().any(|arg| arg == "-XstartOnFirstThread"));
        assert_eq!(
            game[game.len() - 2..].to_vec(),
            vec!["--graphicsBackend".to_string(), "opengl".to_string()]
        );
        assert!(!game.contains(&"--quickPlaySingleplayer".to_string()));
        for arg in jvm.iter().chain(game.iter()) {
            assert!(!arg.contains("${"), "placeholder tersisa: {arg}");
        }

        // 26.1.2 (GLFW) keeps the flattened natives layout.
        let version = fixture("26.1.2");
        let (jvm, _) = build_arguments(&version, &options);
        assert!(jvm.contains(&format!("-Djava.library.path={natives}")));
        assert!(jvm.contains(&"--sun-misc-unsafe-memory-access=allow".to_string()));
    }

    #[test]
    fn legacy_version_without_arguments_block_still_builds() {
        let raw = r#"{
            "id": "1.8.9",
            "type": "release",
            "mainClass": "net.minecraft.client.main.Main",
            "minecraftArguments": "--username ${auth_player_name} --version ${version_name} --gameDir ${game_directory} --assetsDir ${assets_root} --assetIndex ${assets_index_name} --uuid ${auth_uuid} --accessToken ${auth_access_token} --userProperties {} --userType ${user_type} --versionType ${version_type}"
        }"#;
        let version: VersionJson = serde_json::from_str(raw).unwrap();
        let options = sample_options();
        let (jvm, game) = build_arguments(&version, &options);
        assert!(jvm.contains(&format!(
            "-Djava.library.path={}",
            options.natives_dir.display()
        )));
        assert!(
            jvm.windows(2)
                .any(|pair| pair[0] == "-cp" && pair[1] == value_after(&jvm, "-cp"))
        );
        assert_eq!(value_after(&game, "--username"), "Israa");
        assert_eq!(value_after(&game, "--userType"), "legacy");
        assert!(game.iter().any(|arg| arg == "{}"));
        assert!(!game.iter().any(|arg| arg.contains("${")));
        assert!(!jvm.iter().any(|arg| arg.contains("${")));
    }

    #[test]
    fn substitute_replaces_known_and_clears_unknown_placeholders() {
        let mut map = HashMap::new();
        map.insert("a".to_string(), "1".to_string());
        assert_eq!(substitute("${a}-${missing}-$a", &map), "1--$a");
    }

    #[test]
    fn classpath_helper_detects_membership() {
        let classpath = vec![PathBuf::from("a.jar"), PathBuf::from("b.jar")];
        assert!(classpath_contains(&classpath, Path::new("b.jar")));
        assert!(!classpath_contains(&classpath, Path::new("c.jar")));
    }
}
