# 使用 llama.cpp 和 Podman Compose 本地运行 Hy-MT2

这份文档说明如何把 Tencent Hy-MT2 作为本地 OpenAI-compatible API 运行，
供 `hymt` 调用。

职责边界：

- `hymt`：终端翻译 CLI。
- Podman Compose：启动、停止、查看本地 llama.cpp API 服务。
- Hugging Face：提供 GGUF 模型文件。

English version: [local-hymt2-llama-cpp.md](local-hymt2-llama-cpp.md)

独立的 Compose 示例项目：

[https://github.com/Yunus4832/hymt2-podman](https://github.com/Yunus4832/hymt2-podman)

## 推荐模型

推荐使用：

```text
tencent/Hy-MT2-1.8B-GGUF
Hy-MT2-1.8B-Q4_K_M.gguf
```

Hugging Face 模型页：

```text
https://huggingface.co/tencent/Hy-MT2-1.8B-GGUF
```

不要在 stock `ghcr.io/ggml-org/llama.cpp:server` 镜像里使用 2-bit GGUF。
Hy-MT2 的 2-bit GGUF 依赖 Tencent 的 STQ llama.cpp kernel 支持，在这个
Compose 方案里无法正常启动。除非你自己构建了带 STQ 支持的 llama.cpp，
否则请使用 Q4_K_M。

## 运行目录

可以在任意位置创建一个小的运行目录：

```bash
mkdir -p ~/local/hymt2/models
cd ~/local/hymt2
```

## 下载模型

使用 `huggingface-cli`：

```bash
huggingface-cli download \
  tencent/Hy-MT2-1.8B-GGUF \
  Hy-MT2-1.8B-Q4_K_M.gguf \
  --local-dir models \
  --local-dir-use-symlinks False
```

或使用 `curl`：

```bash
curl -L \
  -o models/Hy-MT2-1.8B-Q4_K_M.gguf \
  https://huggingface.co/tencent/Hy-MT2-1.8B-GGUF/resolve/main/Hy-MT2-1.8B-Q4_K_M.gguf
```

## Compose 文件

创建 `.env`：

```bash
cat > .env <<'EOF'
MODEL_REPO=tencent/Hy-MT2-1.8B-GGUF
MODEL_FILE=Hy-MT2-1.8B-Q4_K_M.gguf
CONTAINER_NAME=hymt2-llama-cpp
IMAGE=ghcr.io/ggml-org/llama.cpp:server
PORT=8000
API_KEY=local-hymt2
MODEL_CACHE=/home/yunus/.cache/llama.cpp
MODEL_DIR=./models

THREADS=8
CTX_SIZE=4096
N_GPU_LAYERS=0
LLAMA_EXTRA_ARGS=
EOF
```

创建 `compose.yaml`：

```yaml
services:
  hymt2:
    image: ${IMAGE:-ghcr.io/ggml-org/llama.cpp:server}
    pull_policy: never
    container_name: ${CONTAINER_NAME:-hymt2-llama-cpp}
    network_mode: pasta
    ports:
      - "127.0.0.1:${PORT:-8000}:8080"
    volumes:
      - "${MODEL_CACHE:-${HOME}/.cache/llama.cpp}:/root/.cache/llama.cpp:Z"
      - "${MODEL_DIR:-./models}:/models:Z"
    environment:
      HF_TOKEN: ${HF_TOKEN:-}
    entrypoint:
      - /bin/sh
      - -lc
    command:
      - >
        exec /app/llama-server
        --host 0.0.0.0
        --port 8080
        --api-key "$${API_KEY}"
        --model "/models/$${MODEL_FILE}"
        --alias "$${MODEL_REPO}"
        --ctx-size "$${CTX_SIZE}"
        --threads "$${THREADS}"
        --n-gpu-layers "$${N_GPU_LAYERS}"
        --jinja
        $${LLAMA_EXTRA_ARGS}
    env_file:
      - .env
    restart: unless-stopped
```

`pull_policy: never` 可以避免启动时因为网络差而自动拉取镜像。需要更新镜像时，
手动执行：

```bash
podman pull ghcr.io/ggml-org/llama.cpp:server
```

## 启动和停止

```bash
podman compose up -d
podman compose logs -f
podman compose down
```

服务准备好后，日志里应该能看到：

```text
llama_server: model loaded
llama_server: listening on http://0.0.0.0:8080
```

宿主机访问地址：

```text
http://127.0.0.1:8000/v1
```

## 配置 hymt

创建或编辑：

```text
~/.config/hymt/config.toml
```

内容示例：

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

然后使用：

```bash
hymt "This is a local translation test."
echo "Pipe input should work." | hymt
hymt --to English "今天天气真好。"
```

## Podman Rootless 网络说明

在当前机器上，rootless Podman 默认 bridge 网络失败，错误是：

```text
netavark: create bridge: Netlink error: Operation not supported (os error 95)
```

`network_mode: pasta` 搭配 `ports` 可以正常工作：

```yaml
network_mode: pasta
ports:
  - "127.0.0.1:${PORT:-8000}:8080"
```

llama.cpp 在容器内仍监听 `8080`；Podman 只在宿主机的 `127.0.0.1` 上发布端口（默认 `8000`），局域网中的其他设备无法直接连接。
