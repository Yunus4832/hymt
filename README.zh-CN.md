# hymt

[English](README.md) | [本地 Hy-MT2 指南](docs/local-hymt2-llama-cpp.zh-CN.md)

`hymt` 是一个小型 Unix 风格终端翻译命令，使用 OpenAI-compatible
`/v1/chat/completions` API。

它从命令行参数或 stdin 读取文本，只把译文写到 stdout，把错误和诊断写到
stderr，方便放进 pipe 里使用。

## 为什么叫 hymt？

`hymt` 这个名字来自 Hy-MT2。这个工具最初就是为了配合本地运行的 Tencent
Hy-MT2 翻译模型使用，所以取了一个短命令名：`hy` + `mt`。

不过 `hymt` 本身并不绑定 Hy-MT2。只要服务提供 OpenAI-compatible
`/v1/chat/completions` API，就可以通过配置文件接入。

## 使用

```bash
hymt "This is a test."
echo "This is a test." | hymt
hymt --to English "今天天气真好。"
hymt --from auto --to 中文 < article.txt
```

默认方向是英文翻译为中文。

## 配置

默认配置文件路径：

```text
~/.config/hymt/config.toml
```

创建默认配置：

```bash
hymt init
```

示例：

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

环境变量覆盖：

可在配置文件中设置 `system_prompt`，也可用 `HYMT_SYSTEM_PROMPT` 覆盖。
留空时省略 system 消息，翻译方向和原文仍通过 user 消息传入。

```bash
HYMT_BASE_URL=http://127.0.0.1:8000/v1
HYMT_API_KEY=local-hymt2
HYMT_MODEL=tencent/Hy-MT2-1.8B-GGUF
HYMT_FROM=English
HYMT_TO=中文
HYMT_MAX_TOKENS=1024
```

## 安装

在项目目录内执行：

```bash
cargo install --path .
```

使用前请配置 `base_url` 和 `model`。CLI 支持 HTTP 和 HTTPS 的 OpenAI 兼容服务，按服务要求填写 `api_key`。上文是本地部署示例。

## 本地模型

如果要用 llama.cpp 和 Podman Compose 在本地运行 Tencent Hy-MT2，请看：

[docs/local-hymt2-llama-cpp.zh-CN.md](docs/local-hymt2-llama-cpp.zh-CN.md)

英文指南：

[docs/local-hymt2-llama-cpp.md](docs/local-hymt2-llama-cpp.md)

独立的 Podman Compose 示例项目：

[https://github.com/Yunus4832/hymt2-podman](https://github.com/Yunus4832/hymt2-podman)
