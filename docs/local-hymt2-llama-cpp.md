# Run Hy-MT2 Locally With llama.cpp and Podman Compose

This guide shows one way to run Tencent Hy-MT2 locally as an OpenAI-compatible
API for `hymt`.

It keeps responsibilities separate:

- `hymt`: terminal translator CLI.
- Podman Compose: starts and stops the local llama.cpp API server.
- Hugging Face: hosts the GGUF model file.

中文版本：[local-hymt2-llama-cpp.zh-CN.md](local-hymt2-llama-cpp.zh-CN.md)

Standalone Compose example:

[https://github.com/Yunus4832/hymt2-podman](https://github.com/Yunus4832/hymt2-podman)

## Recommended Model

Use:

```text
tencent/Hy-MT2-1.8B-GGUF
Hy-MT2-1.8B-Q4_K_M.gguf
```

The Hugging Face model card lists Q4_K_M for llama.cpp usage:

```text
https://huggingface.co/tencent/Hy-MT2-1.8B-GGUF
```

Avoid the 2-bit GGUF with the stock llama.cpp server image. Hy-MT2's 2-bit GGUF
depends on Tencent's STQ llama.cpp kernel support, and in this setup it does not
start correctly. Use Q4_K_M unless you are building a compatible llama.cpp with
the required STQ support yourself.

## Directory

Create a small runtime directory anywhere you like:

```bash
mkdir -p ~/local/hymt2/models
cd ~/local/hymt2
```

## Download the Model

With `huggingface-cli`:

```bash
huggingface-cli download \
  tencent/Hy-MT2-1.8B-GGUF \
  Hy-MT2-1.8B-Q4_K_M.gguf \
  --local-dir models \
  --local-dir-use-symlinks False
```

Or with `curl`:

```bash
curl -L \
  -o models/Hy-MT2-1.8B-Q4_K_M.gguf \
  https://huggingface.co/tencent/Hy-MT2-1.8B-GGUF/resolve/main/Hy-MT2-1.8B-Q4_K_M.gguf
```

## Compose Files

Create `.env`:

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

Create `compose.yaml`:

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

`pull_policy: never` prevents startup from trying to pull the image over a bad
network. Pull manually when needed:

```bash
podman pull ghcr.io/ggml-org/llama.cpp:server
```

## Start and Stop

```bash
podman compose up -d
podman compose logs -f
podman compose down
```

When ready, logs should include:

```text
llama_server: model loaded
llama_server: listening on http://0.0.0.0:8080
```

The host endpoint is:

```text
http://127.0.0.1:8000/v1
```

## Configure hymt

Create or edit:

```text
~/.config/hymt/config.toml
```

Use:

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

Then:

```bash
hymt "This is a local translation test."
echo "Pipe input should work." | hymt
hymt --to English "今天天气真好。"
```

## Podman Rootless Networking

On this machine, rootless Podman with the default bridge network failed with:

```text
netavark: create bridge: Netlink error: Operation not supported (os error 95)
```

`network_mode: pasta` with `ports` works:

```yaml
network_mode: pasta
ports:
  - "127.0.0.1:${PORT:-8000}:8080"
```

llama.cpp still listens on `8080` inside the container. Podman publishes the host
port (default `8000`) on `127.0.0.1` only, so other devices cannot connect directly.
