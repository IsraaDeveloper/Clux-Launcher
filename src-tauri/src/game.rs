//! Game process log handling: turns log4j XML console output into readable
//! lines, writes them to the instance launch log and streams them as events.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader};
use tokio::sync::Mutex as AsyncMutex;

const LOG_BUFFER: usize = 600;
const MAX_SUMMARY_CHARS: usize = 240;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameLogPayload {
    pub instance_id: String,
    pub line: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cdata {
    Message,
    Throwable,
}

/// Incremental converter for log4j `LegacyXMLLayout` console output.
///
/// Minecraft's console appender prints XML events. The parser turns each
/// event into `[thread/LEVEL]: message` followed by optional stack lines, and
/// passes plain text through untouched.
#[derive(Debug, Default)]
pub struct LogFilter {
    in_event: bool,
    prefix: String,
    message: Vec<String>,
    throwable: Vec<String>,
    cdata: Option<(Cdata, String)>,
}

impl LogFilter {
    pub fn push_line(&mut self, raw: &str) -> Vec<String> {
        let line = raw.trim_end_matches(['\r', '\n']);

        if self.in_event {
            if let Some((target, buffered)) = self.cdata.take() {
                let mut buffer = buffered;
                if buffer.is_empty() {
                    buffer.push_str(line);
                } else {
                    buffer.push('\n');
                    buffer.push_str(line);
                }
                if let Some(end) = buffer.find("]]>") {
                    let content = buffer[..end].to_string();
                    self.finish_cdata(target, &content);
                } else {
                    self.cdata = Some((target, buffer));
                }
                return Vec::new();
            }

            let trimmed = line.trim();
            if trimmed.starts_with("</log4j:Event") {
                return self.finish_event();
            }
            let target = if trimmed.starts_with("<log4j:Message") {
                Some(Cdata::Message)
            } else if trimmed.starts_with("<log4j:Throwable") {
                Some(Cdata::Throwable)
            } else {
                None
            };
            if let Some(target) = target {
                if let Some(start) = trimmed.find("<![CDATA[") {
                    let content = &trimmed[start + "<![CDATA[".len()..];
                    self.begin_cdata(target, content);
                }
            }
            return Vec::new();
        }

        let trimmed = line.trim();
        if trimmed.is_empty() {
            return Vec::new();
        }
        if trimmed.starts_with("<log4j:Event") {
            self.start_event(trimmed);
            return Vec::new();
        }
        if trimmed.starts_with("</log4j:") || trimmed.starts_with("<log4j:") {
            // Stray layout tags outside an event are noise.
            return Vec::new();
        }
        vec![line.to_string()]
    }

    /// Flushes any incomplete trailing event at end of stream.
    pub fn finish(&mut self) -> Vec<String> {
        if self.in_event {
            self.finish_event()
        } else {
            Vec::new()
        }
    }

    fn start_event(&mut self, line: &str) {
        let thread = attribute(line, "thread").unwrap_or_else(|| "?".to_string());
        let level = attribute(line, "level").unwrap_or_else(|| "INFO".to_string());
        self.in_event = true;
        self.prefix = format!("[{thread}/{level}]: ");
        self.message.clear();
        self.throwable.clear();
        self.cdata = None;
    }

    fn begin_cdata(&mut self, target: Cdata, content: &str) {
        if let Some(end) = content.find("]]>") {
            self.finish_cdata(target, &content[..end]);
        } else {
            self.cdata = Some((target, content.trim_end().to_string()));
        }
    }

    fn finish_cdata(&mut self, target: Cdata, content: &str) {
        let lines: Vec<String> = content
            .split('\n')
            .map(|line| line.trim_end().to_string())
            .collect();
        // Drop leading/trailing empty lines (CDATA often starts on its own line).
        let start = lines
            .iter()
            .position(|line| !line.is_empty())
            .unwrap_or(lines.len());
        let end = lines
            .iter()
            .rposition(|line| !line.is_empty())
            .map(|index| index + 1)
            .unwrap_or(start);
        let cleaned = lines[start..end].to_vec();
        match target {
            Cdata::Message => self.message = cleaned,
            Cdata::Throwable => self.throwable = cleaned,
        }
    }

    fn finish_event(&mut self) -> Vec<String> {
        if let Some((target, buffered)) = self.cdata.take() {
            self.finish_cdata(target, &buffered);
        }
        self.in_event = false;
        let prefix = std::mem::take(&mut self.prefix);
        let message = std::mem::take(&mut self.message);
        let throwable = std::mem::take(&mut self.throwable);
        self.cdata = None;

        let mut out = Vec::new();
        if let Some(first) = message.first() {
            out.push(format!("{prefix}{first}"));
            out.extend(message.iter().skip(1).cloned());
        } else if throwable.is_empty() {
            out.push(format!("{prefix}(tanpa pesan)"));
        }
        out.extend(throwable);
        out
    }
}

fn attribute(line: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=\"");
    let start = line.find(&needle)? + needle.len();
    let rest = &line[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

/// Shared sink for one game session: log file + recent ring buffer.
pub struct LogSink {
    file: tokio::fs::File,
    buffer: VecDeque<String>,
}

impl LogSink {
    pub async fn create(path: &Path, header: &str) -> std::io::Result<Self> {
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let mut file = tokio::fs::File::create(path).await?;
        file.write_all(header.as_bytes()).await?;
        file.flush().await?;
        Ok(Self {
            file,
            buffer: VecDeque::with_capacity(LOG_BUFFER),
        })
    }

    pub async fn push(&mut self, line: &str) {
        let _ = self.file.write_all(line.as_bytes()).await;
        let _ = self.file.write_all(b"\n").await;
        let _ = self.file.flush().await;
        if self.buffer.len() >= LOG_BUFFER {
            self.buffer.pop_front();
        }
        self.buffer.push_back(line.to_string());
    }

    /// A short crash summary for non-zero exits: the last error-like line
    /// from the session, or a generic message when nothing stands out.
    pub fn crash_summary(&self, code: i32) -> Option<String> {
        if code == 0 {
            return None;
        }
        let mut best: Option<&str> = None;
        for line in &self.buffer {
            let lower = line.to_ascii_lowercase();
            let relevant = lower.contains("fatal")
                || lower.contains("error")
                || lower.contains("exception")
                || lower.contains("caused by")
                || lower.contains("failed");
            if relevant && !line.trim().is_empty() {
                best = Some(line.trim());
            }
        }
        Some(match best {
            Some(line) => truncate(line, MAX_SUMMARY_CHARS),
            None => format!("Minecraft keluar dengan kode {code}."),
        })
    }
}

fn truncate(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Reads a stream until EOF, filtering lines into the sink and emitting
/// `game-log` events.
pub async fn pump_reader<R: AsyncRead + Unpin>(
    reader: R,
    sink: Arc<AsyncMutex<LogSink>>,
    app: AppHandle,
    instance_id: String,
) {
    let mut lines = BufReader::new(reader).lines();
    let mut filter = LogFilter::default();
    loop {
        match lines.next_line().await {
            Ok(Some(raw)) => {
                for output in filter.push_line(&raw) {
                    emit_line(&sink, &app, &instance_id, output).await;
                }
            }
            _ => break,
        }
    }
    for output in filter.finish() {
        emit_line(&sink, &app, &instance_id, output).await;
    }
}

async fn emit_line(
    sink: &Arc<AsyncMutex<LogSink>>,
    app: &AppHandle,
    instance_id: &str,
    line: String,
) {
    sink.lock().await.push(&line).await;
    let _ = app.emit(
        "game-log",
        GameLogPayload {
            instance_id: instance_id.to_string(),
            line,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_info_events() {
        let mut filter = LogFilter::default();
        let input = [
            r#"  <log4j:Event logger="gfj" timestamp="1798184105264" level="INFO" thread="Render thread">"#,
            r#"    <log4j:Message><![CDATA[Setting user: Clux]]></log4j:Message>"#,
            r#"  </log4j:Event>"#,
        ];
        let mut out = Vec::new();
        for line in input {
            out.extend(filter.push_line(line));
        }
        assert_eq!(out, vec!["[Render thread/INFO]: Setting user: Clux"]);
    }

    #[test]
    fn keeps_multiline_throwable_after_message() {
        let mut filter = LogFilter::default();
        let input = [
            r#"  <log4j:Event logger="x" timestamp="1" level="ERROR" thread="Download-2">"#,
            r#"    <log4j:Message><![CDATA[Failed to fetch user properties]]></log4j:Message>"#,
            r#"    <log4j:Throwable><![CDATA["#,
            "com.mojang.authlib.exceptions.InvalidCredentialsException: Status: 401",
            "\tat com.mojang.authlib.Foo.bar(SourceFile:10)",
            "]]></log4j:Throwable>",
            r#"  </log4j:Event>"#,
        ];
        let mut out = Vec::new();
        for line in input {
            out.extend(filter.push_line(line));
        }
        assert_eq!(
            out,
            vec![
                "[Download-2/ERROR]: Failed to fetch user properties",
                "com.mojang.authlib.exceptions.InvalidCredentialsException: Status: 401",
                "\tat com.mojang.authlib.Foo.bar(SourceFile:10)",
            ]
        );
    }

    #[test]
    fn passes_plain_lines_through_and_flushes_partial_events() {
        let mut filter = LogFilter::default();
        assert_eq!(filter.push_line("plain line"), vec!["plain line"]);
        assert!(filter.push_line("").is_empty());

        filter.push_line(r#"  <log4j:Event logger="x" timestamp="1" level="WARN" thread="main">"#);
        filter.push_line(r#"    <log4j:Message><![CDATA[half written"#);
        let out = filter.finish();
        assert_eq!(out, vec!["[main/WARN]: half written"]);
    }

    #[test]
    fn crash_summary_picks_last_relevant_line() {
        let sink = LogSink {
            file: tokio::fs::File::from_std(
                std::fs::OpenOptions::new()
                    .write(true)
                    .create(true)
                    .truncate(true)
                    .open(std::env::temp_dir().join("clux-log-sink-test.tmp"))
                    .unwrap(),
            ),
            buffer: VecDeque::from(vec![
                "[main/INFO]: Booting".to_string(),
                "[main/ERROR]: Failed to start".to_string(),
                "Caused by: java.lang.UnsatisfiedLinkError: lwjgl".to_string(),
            ]),
        };
        assert!(sink.crash_summary(0).is_none());
        assert_eq!(
            sink.crash_summary(1).as_deref(),
            Some("Caused by: java.lang.UnsatisfiedLinkError: lwjgl")
        );
    }
}
