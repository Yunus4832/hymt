use std::collections::HashMap;
use std::env;
use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;
use std::time::Duration;

const DEFAULT_FROM: &str = "English";
const DEFAULT_SYSTEM_PROMPT: &str =
    "Translate faithfully and naturally. Preserve formatting. Output only the translation.";
const DEFAULT_TO: &str = "中文";

#[derive(Debug, Clone)]
struct Config {
    base_url: String,
    api_key: String,
    model: String,
    system_prompt: String,
    from: String,
    to: String,
    temperature: f32,
    top_p: f32,
    top_k: Option<u32>,
    repeat_penalty: Option<f32>,
    max_tokens: u32,
    timeout_secs: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            base_url: String::new(),
            api_key: String::new(),
            model: String::new(),
            system_prompt: DEFAULT_SYSTEM_PROMPT.into(),
            from: DEFAULT_FROM.to_string(),
            to: DEFAULT_TO.to_string(),
            temperature: 0.3,
            top_p: 0.6,
            top_k: None,
            repeat_penalty: None,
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
    system_prompt: Option<String>,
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
            system_prompt: None,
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
                "--system-prompt" => args.system_prompt = Some(next_string(&mut it, &arg)?),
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
      --system-prompt TEXT
                         Override the system prompt; pass an empty string to omit it
      --max-tokens N     Override max output tokens
  -c, --config PATH      Config file path
  -h, --help             Show help
  -V, --version          Show version

Config:
  ~/.config/hymt/config.toml

Environment overrides:
  HYMT_BASE_URL, HYMT_API_KEY, HYMT_MODEL, HYMT_FROM, HYMT_TO, HYMT_MAX_TOKENS
  HYMT_SYSTEM_PROMPT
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
base_url = ""
api_key = ""
model = ""
system_prompt = "Translate faithfully and naturally. Preserve formatting. Output only the translation."

# Default translation direction.
from = "English"
to = "中文"

temperature = 0.3
top_p = 0.6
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
    if let Some(value) = values.get("system_prompt") {
        config.system_prompt = value.clone();
    }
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
        config.top_k = Some(parse_num(value, "top_k")?);
    }
    if let Some(value) = values.get("repeat_penalty") {
        config.repeat_penalty = Some(parse_num(value, "repeat_penalty")?);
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
    set_from_env(&mut config.system_prompt, "HYMT_SYSTEM_PROMPT");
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
    if let Some(value) = &args.system_prompt {
        config.system_prompt = value.clone();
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
    if config.base_url.trim().is_empty() || config.model.trim().is_empty() {
        return Err("configure base_url and model (or set HYMT_BASE_URL and HYMT_MODEL)".into());
    }
    let mut url = reqwest::Url::parse(&config.base_url).map_err(|_| "invalid base_url")?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(
            "base_url must be an HTTP(S) API base URL without credentials, query or fragment"
                .into(),
        );
    }
    url.path_segments_mut()
        .map_err(|_| "invalid base_url")?
        .pop_if_empty()
        .extend(["chat", "completions"]);
    let instruction = format!(
        "请将以下文本从{}翻译为{}。只输出译文。\n\n{input}",
        config.from, config.to
    );
    let mut messages = Vec::new();
    if !config.system_prompt.trim().is_empty() {
        messages.push(serde_json::json!({"role": "system", "content": config.system_prompt}));
    }
    messages.push(serde_json::json!({"role": "user", "content": instruction}));
    let mut body = serde_json::json!({
        "model": config.model,
        "messages": messages,
        "temperature": config.temperature,
        "top_p": config.top_p,
        "max_tokens": config.max_tokens
    });
    if let Some(value) = config.top_k {
        body["top_k"] = value.into();
    }
    if let Some(value) = config.repeat_penalty {
        body["repeat_penalty"] = value.into();
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(config.timeout_secs))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|err| format!("failed to initialize HTTP client: {err}"))?;
    let mut request = client.post(url).json(&body);
    if !config.api_key.is_empty() {
        request = request.bearer_auth(&config.api_key);
    }
    let response = request
        .send()
        .map_err(|err| format!("translation request failed: {err}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("translation service returned HTTP {status}"));
    }
    let data: serde_json::Value = response
        .json()
        .map_err(|err| format!("invalid translation response: {err}"))?;
    data.pointer("/choices/0/message/content")
        .and_then(serde_json::Value::as_str)
        .filter(|text| !text.trim().is_empty())
        .map(str::to_owned)
        .ok_or_else(|| "service did not return choices[0].message.content".into())
}
