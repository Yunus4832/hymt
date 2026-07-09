use std::collections::HashMap;
use std::env;
use std::fs;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::time::Duration;

const DEFAULT_BASE_URL: &str = "http://127.0.0.1:8000/v1";
const DEFAULT_API_KEY: &str = "local-hymt2";
const DEFAULT_MODEL: &str = "tencent/Hy-MT2-1.8B-GGUF";
const DEFAULT_FROM: &str = "English";
const DEFAULT_TO: &str = "中文";

#[derive(Debug, Clone)]
struct Config {
    base_url: String,
    api_key: String,
    model: String,
    from: String,
    to: String,
    temperature: f32,
    top_p: f32,
    top_k: u32,
    repeat_penalty: f32,
    max_tokens: u32,
    timeout_secs: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            base_url: DEFAULT_BASE_URL.to_string(),
            api_key: DEFAULT_API_KEY.to_string(),
            model: DEFAULT_MODEL.to_string(),
            from: DEFAULT_FROM.to_string(),
            to: DEFAULT_TO.to_string(),
            temperature: 0.3,
            top_p: 0.6,
            top_k: 20,
            repeat_penalty: 1.05,
            max_tokens: 1024,
            timeout_secs: 120,
        }
    }
}

#[derive(Debug)]
struct Args {
    config_path: Option<PathBuf>,
    from: Option<String>,
    to: Option<String>,
    model: Option<String>,
    base_url: Option<String>,
    api_key: Option<String>,
    max_tokens: Option<u32>,
    init: bool,
    help: bool,
    version: bool,
    text: Vec<String>,
}

impl Args {
    fn parse() -> Result<Self, String> {
        let mut args = Args {
            config_path: None,
            from: None,
            to: None,
            model: None,
            base_url: None,
            api_key: None,
            max_tokens: None,
            init: false,
            help: false,
            version: false,
            text: Vec::new(),
        };

        let mut it = env::args().skip(1).peekable();
        while let Some(arg) = it.next() {
            match arg.as_str() {
                "init" => args.init = true,
                "-h" | "--help" => args.help = true,
                "-V" | "--version" => args.version = true,
                "-c" | "--config" => args.config_path = Some(next_path(&mut it, &arg)?),
                "-f" | "--from" => args.from = Some(next_string(&mut it, &arg)?),
                "-t" | "--to" => args.to = Some(next_string(&mut it, &arg)?),
                "-m" | "--model" => args.model = Some(next_string(&mut it, &arg)?),
                "--base-url" => args.base_url = Some(next_string(&mut it, &arg)?),
                "--api-key" => args.api_key = Some(next_string(&mut it, &arg)?),
                "--max-tokens" => {
                    let value = next_string(&mut it, &arg)?;
                    args.max_tokens = Some(
                        value
                            .parse()
                            .map_err(|_| format!("invalid value for --max-tokens: {value}"))?,
                    );
                }
                "--" => {
                    args.text.extend(it);
                    break;
                }
                _ if arg.starts_with('-') => return Err(format!("unknown option: {arg}")),
                _ => args.text.push(arg),
            }
        }

        Ok(args)
    }
}

fn main() {
    if let Err(err) = run() {
        eprintln!("hymt: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args = Args::parse()?;
    if args.help {
        print_help();
        return Ok(());
    }
    if args.version {
        println!("hymt {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    let config_path = args.config_path.clone().unwrap_or_else(default_config_path);

    if args.init {
        write_default_config(&config_path)?;
        println!("{}", config_path.display());
        return Ok(());
    }

    let mut config = load_config(&config_path)?;
    apply_env(&mut config);
    apply_args(&mut config, &args);

    let input = if args.text.is_empty() {
        read_stdin()?
    } else {
        args.text.join(" ")
    };

    if input.trim().is_empty() {
        return Err("no text provided; pass text as arguments or pipe stdin".to_string());
    }

    let output = translate(&config, &input)?;
    println!("{}", output.trim());
    Ok(())
}

fn next_string(
    it: &mut std::iter::Peekable<impl Iterator<Item = String>>,
    option: &str,
) -> Result<String, String> {
    it.next()
        .ok_or_else(|| format!("missing value for {option}"))
}

fn next_path(
    it: &mut std::iter::Peekable<impl Iterator<Item = String>>,
    option: &str,
) -> Result<PathBuf, String> {
    Ok(PathBuf::from(next_string(it, option)?))
}

fn print_help() {
    println!(
        "\
hymt - translate text with an OpenAI-compatible chat/completions API

Usage:
  hymt [options] [text ...]
  echo \"text\" | hymt [options]
  hymt init

Options:
  -f, --from LANG        Source language. Default: English
  -t, --to LANG          Target language. Default: 中文
  -m, --model MODEL      Override model
      --base-url URL     Override OpenAI-compatible base URL
      --api-key KEY      Override API key
      --max-tokens N     Override max output tokens
  -c, --config PATH      Config file path
  -h, --help             Show help
  -V, --version          Show version

Config:
  ~/.config/hymt/config.toml

Environment overrides:
  HYMT_BASE_URL, HYMT_API_KEY, HYMT_MODEL, HYMT_FROM, HYMT_TO, HYMT_MAX_TOKENS
"
    );
}

fn default_config_path() -> PathBuf {
    if let Ok(dir) = env::var("XDG_CONFIG_HOME") {
        return PathBuf::from(dir).join("hymt").join("config.toml");
    }
    let home = env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home)
        .join(".config")
        .join("hymt")
        .join("config.toml")
}

fn write_default_config(path: &PathBuf) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create {}: {err}", parent.display()))?;
    }
    if path.exists() {
        return Err(format!("config already exists: {}", path.display()));
    }
    fs::write(path, default_config_text())
        .map_err(|err| format!("failed to write {}: {err}", path.display()))
}

fn default_config_text() -> &'static str {
    r#"# hymt configuration
# This endpoint should be OpenAI-compatible and expose /chat/completions below base_url.
base_url = "http://127.0.0.1:8000/v1"
api_key = "local-hymt2"
model = "tencent/Hy-MT2-1.8B-GGUF"

# Defaults make plain `hymt "text"` translate English to Chinese.
from = "English"
to = "中文"

temperature = 0.3
top_p = 0.6
top_k = 20
repeat_penalty = 1.05
max_tokens = 1024
timeout_secs = 120
"#
}

fn load_config(path: &PathBuf) -> Result<Config, String> {
    let mut config = Config::default();
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(config),
        Err(err) => return Err(format!("failed to read {}: {err}", path.display())),
    };

    let values = parse_simple_toml(&text)?;
    if let Some(value) = values.get("base_url") {
        config.base_url = value.clone();
    }
    if let Some(value) = values.get("api_key") {
        config.api_key = value.clone();
    }
    if let Some(value) = values.get("model") {
        config.model = value.clone();
    }
    if let Some(value) = values.get("from") {
        config.from = value.clone();
    }
    if let Some(value) = values.get("to") {
        config.to = value.clone();
    }
    if let Some(value) = values.get("temperature") {
        config.temperature = parse_num(value, "temperature")?;
    }
    if let Some(value) = values.get("top_p") {
        config.top_p = parse_num(value, "top_p")?;
    }
    if let Some(value) = values.get("top_k") {
        config.top_k = parse_num(value, "top_k")?;
    }
    if let Some(value) = values.get("repeat_penalty") {
        config.repeat_penalty = parse_num(value, "repeat_penalty")?;
    }
    if let Some(value) = values.get("max_tokens") {
        config.max_tokens = parse_num(value, "max_tokens")?;
    }
    if let Some(value) = values.get("timeout_secs") {
        config.timeout_secs = parse_num(value, "timeout_secs")?;
    }

    Ok(config)
}

fn parse_simple_toml(text: &str) -> Result<HashMap<String, String>, String> {
    let mut values = HashMap::new();
    for (index, raw_line) in text.lines().enumerate() {
        let line = strip_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(format!("invalid config line {}: {raw_line}", index + 1));
        };
        let key = key.trim();
        let value = value.trim();
        if key.is_empty() {
            return Err(format!("empty config key on line {}", index + 1));
        }
        values.insert(key.to_string(), parse_value(value)?);
    }
    Ok(values)
}

fn strip_comment(line: &str) -> &str {
    let mut in_string = false;
    let mut escaped = false;
    for (index, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_string => escaped = true,
            '"' => in_string = !in_string,
            '#' if !in_string => return &line[..index],
            _ => {}
        }
    }
    line
}

fn parse_value(value: &str) -> Result<String, String> {
    if value.starts_with('"') {
        parse_quoted(value)
    } else {
        Ok(value.to_string())
    }
}

fn parse_quoted(value: &str) -> Result<String, String> {
    let mut chars = value.chars();
    if chars.next() != Some('"') {
        return Err(format!("invalid quoted value: {value}"));
    }
    let mut out = String::new();
    let mut escaped = false;
    for ch in chars {
        if escaped {
            match ch {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                _ => {
                    out.push('\\');
                    out.push(ch);
                }
            }
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return Ok(out);
        } else {
            out.push(ch);
        }
    }
    Err(format!("unterminated quoted value: {value}"))
}

fn parse_num<T: std::str::FromStr>(value: &str, key: &str) -> Result<T, String> {
    value
        .parse()
        .map_err(|_| format!("invalid numeric value for {key}: {value}"))
}

fn apply_env(config: &mut Config) {
    set_from_env(&mut config.base_url, "HYMT_BASE_URL");
    set_from_env(&mut config.api_key, "HYMT_API_KEY");
    set_from_env(&mut config.model, "HYMT_MODEL");
    set_from_env(&mut config.from, "HYMT_FROM");
    set_from_env(&mut config.to, "HYMT_TO");
    if let Ok(value) = env::var("HYMT_MAX_TOKENS") {
        if let Ok(value) = value.parse() {
            config.max_tokens = value;
        }
    }
}

fn set_from_env(target: &mut String, key: &str) {
    if let Ok(value) = env::var(key) {
        *target = value;
    }
}

fn apply_args(config: &mut Config, args: &Args) {
    if let Some(value) = &args.base_url {
        config.base_url = value.clone();
    }
    if let Some(value) = &args.api_key {
        config.api_key = value.clone();
    }
    if let Some(value) = &args.model {
        config.model = value.clone();
    }
    if let Some(value) = &args.from {
        config.from = value.clone();
    }
    if let Some(value) = &args.to {
        config.to = value.clone();
    }
    if let Some(value) = args.max_tokens {
        config.max_tokens = value;
    }
}

fn read_stdin() -> Result<String, String> {
    let mut input = String::new();
    io::stdin()
        .read_to_string(&mut input)
        .map_err(|err| format!("failed to read stdin: {err}"))?;
    Ok(input)
}

fn translate(config: &Config, input: &str) -> Result<String, String> {
    let endpoint = join_url(&config.base_url, "chat/completions");
    let request_body = build_request_body(config, input);
    let response_body = post_json(
        &endpoint,
        &config.api_key,
        &request_body,
        Duration::from_secs(config.timeout_secs),
    )?;

    if let Some(error) = extract_error_message(&response_body) {
        return Err(format!("api error: {error}"));
    }

    extract_first_content(&response_body).ok_or_else(|| {
        format!("could not find choices[0].message.content in response: {response_body}")
    })
}

fn join_url(base: &str, path: &str) -> String {
    format!(
        "{}/{}",
        base.trim_end_matches('/'),
        path.trim_start_matches('/')
    )
}

fn build_request_body(config: &Config, input: &str) -> String {
    let instruction = format!(
        "请将以下文本从{}翻译为{}。只输出翻译后的结果，不要解释，不要添加注释，不要保留原文。",
        config.from, config.to
    );
    format!(
        "{{\"model\":\"{}\",\"messages\":[{{\"role\":\"system\",\"content\":\"{}\"}},{{\"role\":\"user\",\"content\":\"{}\\n\\n{}\"}}],\"temperature\":{},\"top_p\":{},\"top_k\":{},\"repeat_penalty\":{},\"max_tokens\":{}}}",
        json_escape(&config.model),
        json_escape("你是一个专注、准确、自然的翻译引擎。"),
        json_escape(&instruction),
        json_escape(input),
        config.temperature,
        config.top_p,
        config.top_k,
        config.repeat_penalty,
        config.max_tokens
    )
}

fn post_json(url: &str, api_key: &str, body: &str, timeout: Duration) -> Result<String, String> {
    let parsed = parse_http_url(url)?;
    let mut stream = TcpStream::connect((parsed.host.as_str(), parsed.port)).map_err(|err| {
        format!(
            "failed to connect to {}:{}: {err}",
            parsed.host, parsed.port
        )
    })?;
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|err| format!("failed to set read timeout: {err}"))?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(|err| format!("failed to set write timeout: {err}"))?;

    let request = format!(
        "POST {} HTTP/1.1\r\nHost: {}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nAccept: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        parsed.path,
        parsed.host_header(),
        api_key,
        body.len(),
        body
    );
    stream
        .write_all(request.as_bytes())
        .map_err(|err| format!("failed to send request: {err}"))?;

    let mut response = Vec::new();
    stream
        .read_to_end(&mut response)
        .map_err(|err| format!("failed to read response: {err}"))?;

    parse_http_response(&response)
}

#[derive(Debug)]
struct HttpUrl {
    host: String,
    port: u16,
    path: String,
}

impl HttpUrl {
    fn host_header(&self) -> String {
        if self.port == 80 {
            self.host.clone()
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }
}

fn parse_http_url(url: &str) -> Result<HttpUrl, String> {
    let rest = url.strip_prefix("http://").ok_or_else(|| {
        "only http:// base URLs are supported by this zero-dependency build".to_string()
    })?;
    let (host_port, path) = match rest.split_once('/') {
        Some((host_port, path)) => (host_port, format!("/{path}")),
        None => (rest, "/".to_string()),
    };
    if host_port.is_empty() {
        return Err(format!("invalid URL: {url}"));
    }
    let (host, port) = match host_port.rsplit_once(':') {
        Some((host, port)) => {
            let port = port
                .parse()
                .map_err(|_| format!("invalid port in URL: {url}"))?;
            (host.to_string(), port)
        }
        None => (host_port.to_string(), 80),
    };
    Ok(HttpUrl { host, port, path })
}

fn parse_http_response(response: &[u8]) -> Result<String, String> {
    let text = String::from_utf8_lossy(response);
    let Some((headers, body)) = text.split_once("\r\n\r\n") else {
        return Err("invalid HTTP response".to_string());
    };
    let status_line = headers.lines().next().unwrap_or_default();
    let status = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|value| value.parse::<u16>().ok())
        .ok_or_else(|| format!("invalid HTTP status line: {status_line}"))?;
    if !(200..300).contains(&status) {
        return Err(format!("HTTP {status}: {body}"));
    }
    Ok(body.to_string())
}

fn extract_error_message(json: &str) -> Option<String> {
    let index = json.find("\"error\"")?;
    let tail = &json[index..];
    extract_string_field(tail, "message").or_else(|| Some(tail.to_string()))
}

fn extract_first_content(json: &str) -> Option<String> {
    let choices = json.find("\"choices\"")?;
    let tail = &json[choices..];
    extract_string_field(tail, "content")
}

fn extract_string_field(json: &str, field: &str) -> Option<String> {
    let needle = format!("\"{}\"", json_escape(field));
    let start = json.find(&needle)? + needle.len();
    let rest = json[start..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    parse_json_string(rest)
}

fn parse_json_string(input: &str) -> Option<String> {
    let mut chars = input.chars();
    if chars.next()? != '"' {
        return None;
    }
    let mut out = String::new();
    let mut escaped = false;
    while let Some(ch) = chars.next() {
        if escaped {
            match ch {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '/' => out.push('/'),
                'b' => out.push('\u{0008}'),
                'f' => out.push('\u{000c}'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'u' => {
                    let code = chars.by_ref().take(4).collect::<String>();
                    if let Ok(value) = u16::from_str_radix(&code, 16) {
                        if let Some(ch) = char::from_u32(value as u32) {
                            out.push(ch);
                        }
                    }
                }
                _ => out.push(ch),
            }
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return Some(out);
        } else {
            out.push(ch);
        }
    }
    None
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch.is_control() => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out
}
