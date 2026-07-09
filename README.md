# hymt

[中文文档](README.zh-CN.md) | [Local Hy-MT2 guide](docs/local-hymt2-llama-cpp.md)

`hymt` is a small Unix-style translation command for OpenAI-compatible
`/v1/chat/completions` APIs.

It reads text from arguments or stdin, writes only the translated text to stdout,
and keeps diagnostics on stderr.

## Why the name?

`hymt` is named after Hy-MT2, the local translation model this tool is designed
to work especially well with. The command is not tied to Hy-MT2, though: any
OpenAI-compatible chat/completions API can be configured.

## Usage

```bash
hymt "This is a test."
echo "This is a test." | hymt
hymt --to English "今天天气真好。"
hymt --from auto --to 中文 < article.txt
```

Defaults are English to Chinese.

## Config

The default config path is:

```text
~/.config/hymt/config.toml
```

Create one:

```bash
hymt init
```

Example:

```toml
base_url = "http://127.0.0.1:8000/v1"
api_key = "local-hymt2"
model = "tencent/Hy-MT2-1.8B-GGUF"

from = "English"
to = "中文"

temperature = 0.3
top_p = 0.6
top_k = 20
repeat_penalty = 1.05
max_tokens = 1024
timeout_secs = 120
```

Environment overrides:

```bash
HYMT_BASE_URL=http://127.0.0.1:8000/v1
HYMT_API_KEY=local-hymt2
HYMT_MODEL=tencent/Hy-MT2-1.8B-GGUF
HYMT_FROM=English
HYMT_TO=中文
HYMT_MAX_TOKENS=1024
```

## Install

From this project:

```bash
cargo install --path .
```

This zero-dependency build currently supports `http://` endpoints, which matches
local llama.cpp, vLLM, LocalAI, LM Studio, and similar servers when exposed
without TLS on localhost.

## Local Model

To run Tencent Hy-MT2 locally with llama.cpp and Podman Compose, see:

[docs/local-hymt2-llama-cpp.md](docs/local-hymt2-llama-cpp.md)

中文指南：[docs/local-hymt2-llama-cpp.zh-CN.md](docs/local-hymt2-llama-cpp.zh-CN.md)

A standalone Compose example is available at:

[https://github.com/Yunus4832/hymt2-podman](https://github.com/Yunus4832/hymt2-podman)
