# hymt

简体中文 | [English](README.EN.md) | [本地 Hy-MT2 指南](docs/local-hymt2-llama-cpp.zh-CN.md)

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
system_prompt = "保留 Markdown 格式和代码标识符。只输出译文。"

from = "English"
to = "中文"

temperature = 0.3
top_p = 0.6
top_k = 20
repeat_penalty = 1.05
max_tokens = 1024
timeout_secs = 120
```

### 系统提示词

使用 `--system-prompt` 为单次命令指定系统提示词：

```bash
hymt --system-prompt '保留 XML 标签。只输出译文。' "Hello world."
```

优先级从高到低为命令行参数、环境变量、配置文件、内置提示词。
传入 `--system-prompt ''` 会省略系统消息。

按上面的示例，把 `system_prompt` 加到 `~/.config/hymt/config.toml`。
自定义值会替换内置的系统消息。CLI 仍会单独生成用户消息，传入翻译方向和原文。

- 省略 `system_prompt` 时，使用内置提示词，要求忠实、自然地翻译、保留格式并只输出译文。
- 设置 `system_prompt = ""` 时，省略系统消息。

也可以用 `HYMT_SYSTEM_PROMPT` 为单次命令覆盖配置：

```bash
HYMT_SYSTEM_PROMPT='使用正式措辞。只输出译文。' hymt "Hello world."
```

### 环境变量覆盖

```bash
HYMT_BASE_URL=http://127.0.0.1:8000/v1
HYMT_API_KEY=local-hymt2
HYMT_MODEL=tencent/Hy-MT2-1.8B-GGUF
HYMT_FROM=English
HYMT_TO=中文
HYMT_MAX_TOKENS=1024
HYMT_SYSTEM_PROMPT='使用正式措辞。只输出译文。'
```

## 安装

在项目目录内执行：

```bash
cargo install --path .
```

使用前请配置 `base_url` 和 `model`。CLI 支持 HTTP 和 HTTPS 的 OpenAI 兼容服务，按服务要求填写 `api_key`。上文是本地部署示例。

## 编辑器集成

两种集成都调用 `hymt` CLI。请先安装 CLI、配置翻译后端，并确保编辑器能找到
`hymt` 可执行文件。

- [hymt.vim](https://github.com/Yunus4832/hymt.vim) 是独立的 Vim 插件，
  支持预览、复制译文和原地替换。
- Emacs 用户可以参考
  [翻译模块](https://github.com/Yunus4832/.emacs.d/blob/main/lisp/hymt-translation.el)
  和 [Evil 键位配置](https://github.com/Yunus4832/.emacs.d/blob/main/key-mapping.el)，
  通过 `SPC h` 键位组使用气泡预览、复制译文和原地替换。

## 本地模型

如果要用 llama.cpp 和 Podman Compose 在本地运行 Tencent Hy-MT2，请看：

[docs/local-hymt2-llama-cpp.zh-CN.md](docs/local-hymt2-llama-cpp.zh-CN.md)

英文指南：

[docs/local-hymt2-llama-cpp.md](docs/local-hymt2-llama-cpp.md)

独立的 Podman Compose 示例项目：

[https://github.com/Yunus4832/hymt2-podman](https://github.com/Yunus4832/hymt2-podman)
