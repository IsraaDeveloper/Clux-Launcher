//! Launching Minecraft as a child process and streaming its output.

use std::path::{Path, PathBuf};
use std::process::Stdio;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use crate::args::{LaunchOptions, build_game_args, build_jvm_args};
use crate::error::{CluxError, IoResultExt, Result};
use crate::version::VersionJson;

/// Fully built command line for one launch.
#[derive(Debug, Clone)]
pub struct LaunchSpec {
    pub java_exe: PathBuf,
    pub jvm_args: Vec<String>,
    pub main_class: String,
    pub game_args: Vec<String>,
    pub game_dir: PathBuf,
}

impl LaunchSpec {
    /// Builds the command line from a version JSON and launch options.
    pub fn new(
        java_exe: impl Into<PathBuf>,
        version: &VersionJson,
        options: &LaunchOptions,
    ) -> Self {
        Self {
            java_exe: java_exe.into(),
            jvm_args: build_jvm_args(version, options),
            main_class: version.main_class.clone(),
            game_args: build_game_args(version, options),
            game_dir: options.game_dir.clone(),
        }
    }

    /// A ready-to-spawn `std::process::Command`. The working directory is the
    /// instance's game directory, so Minecraft writes saves/logs there.
    pub fn command(&self) -> std::process::Command {
        let mut command = std::process::Command::new(&self.java_exe);
        command
            .args(&self.jvm_args)
            .arg(&self.main_class)
            .args(&self.game_args)
            .current_dir(&self.game_dir);
        #[cfg(windows)]
        {
            // Do not flash a console window when the GUI launcher spawns Java.
            // CLI output is piped, so this only affects console ownership.
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        command
    }

    /// Human readable command line with whitespace arguments quoted.
    pub fn describe(&self) -> String {
        let mut parts = vec![quote(&self.java_exe.display().to_string())];
        parts.extend(self.jvm_args.iter().map(|arg| quote(arg)));
        parts.push(self.main_class.clone());
        parts.extend(self.game_args.iter().map(|arg| quote(arg)));
        parts.join(" ")
    }
}

fn quote(value: &str) -> String {
    if value.is_empty() {
        "\"\"".to_string()
    } else if value.contains(' ') || value.contains('\t') {
        format!("\"{}\"", value.replace('"', "\\\""))
    } else {
        value.to_string()
    }
}

/// Spawns Minecraft, streams stdout/stderr to the console and a log file, and
/// waits for it to exit. Returns the process exit code.
pub async fn run_and_wait(spec: &LaunchSpec, log_file: Option<&Path>) -> Result<i32> {
    let mut command = tokio::process::Command::from(spec.command());
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = command.spawn().map_err(|err| {
        CluxError::Launch(format!(
            "tidak bisa menjalankan {}: {err}",
            spec.java_exe.display()
        ))
    })?;

    let mut log = match log_file {
        Some(path) => {
            if let Some(parent) = path.parent() {
                tokio::fs::create_dir_all(parent).await.at(parent)?;
            }
            let mut file = tokio::fs::File::create(path).await.at(path)?;
            let header = format!("$ {}\n\n", spec.describe());
            file.write_all(header.as_bytes()).await.at(path)?;
            file.flush().await.at(path)?;
            Some(file)
        }
        None => None,
    };

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| CluxError::Launch("stdout Minecraft tidak tersedia".to_string()))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| CluxError::Launch("stderr Minecraft tidak tersedia".to_string()))?;

    let mut out_lines = BufReader::new(stdout).lines();
    let mut err_lines = BufReader::new(stderr).lines();
    let mut out_open = true;
    let mut err_open = true;

    while out_open || err_open {
        tokio::select! {
            line = out_lines.next_line(), if out_open => {
                match line {
                    Ok(Some(text)) => {
                        println!("{text}");
                        if let Some(file) = log.as_mut() {
                            file.write_all(text.as_bytes()).await.ok();
                            file.write_all(b"\n").await.ok();
                            file.flush().await.ok();
                        }
                    }
                    _ => out_open = false,
                }
            }
            line = err_lines.next_line(), if err_open => {
                match line {
                    Ok(Some(text)) => {
                        eprintln!("{text}");
                        if let Some(file) = log.as_mut() {
                            file.write_all(text.as_bytes()).await.ok();
                            file.write_all(b"\n").await.ok();
                            file.flush().await.ok();
                        }
                    }
                    _ => err_open = false,
                }
            }
        }
    }

    let status = child
        .wait()
        .await
        .map_err(|err| CluxError::Launch(format!("gagal menunggu Minecraft: {err}")))?;
    Ok(status.code().unwrap_or(-1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::{AccountProvider, OfflineAccount};

    #[test]
    fn describe_quotes_paths_with_spaces() {
        let version: VersionJson = serde_json::from_str(
            r#"{
                "id": "1.20.4", "type": "release", "mainClass": "net.minecraft.client.main.Main",
                "arguments": {"jvm": ["-Djava.library.path=${natives_directory}", "-Dminecraft.launcher.brand=${launcher_name}", "-cp", "${classpath}"], "game": ["--username", "${auth_player_name}", "--gameDir", "${game_directory}"]}
            }"#,
        )
        .unwrap();
        let account = OfflineAccount::new("Israa").unwrap().account().unwrap();
        let options = LaunchOptions {
            version_id: "1.20.4".into(),
            game_dir: PathBuf::from(r"D:\My Games\clux\game"),
            natives_dir: PathBuf::from(r"D:\My Games\clux\natives"),
            assets_dir: PathBuf::from(r"D:\My Games\clux\assets"),
            asset_index_id: "12".into(),
            classpath: vec![PathBuf::from(r"D:\My Games\clux\a.jar")],
            logging: None,
            account,
            memory_min_mb: 256,
            memory_max_mb: 1024,
            resolution: None,
            extra_jvm_args: Vec::new(),
            extra_game_args: Vec::new(),
        };
        let spec = LaunchSpec::new(r"C:\Program Files\Java\bin\java.exe", &version, &options);
        assert_eq!(spec.main_class, "net.minecraft.client.main.Main");
        assert_eq!(spec.jvm_args[0], "-Xms256m");
        assert_eq!(spec.jvm_args[1], "-Xmx1024m");
        assert_eq!(spec.game_dir, PathBuf::from(r"D:\My Games\clux\game"));
        let described = spec.describe();
        assert!(described.starts_with("\"C:\\Program Files\\Java\\bin\\java.exe\""));
        assert!(described.contains("\"-Djava.library.path=D:\\My Games\\clux\\natives\""));
        assert!(described.contains("\"-Dminecraft.launcher.brand=Clux Launcher\""));
        assert!(described.contains("--gameDir \"D:\\My Games\\clux\\game\""));
        assert!(spec.game_args.contains(&"Israa".to_string()));
    }
}
