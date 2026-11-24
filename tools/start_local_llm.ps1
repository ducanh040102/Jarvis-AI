$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$server = Join-Path $root '.local/llm/llama-server.exe'
$model = Join-Path $root '.local/models/Qwen3.5-4B-Q4_K_M.gguf'

foreach ($path in @($server, $model)) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw "Missing file: $path"
    }
}

& $server --model $model --alias qwen3.5-4b --host 127.0.0.1 --port 8080 `
    --device Vulkan0 --gpu-layers 99 --ctx-size 8192 --parallel 1 --reasoning off --offline `
    --cors-origins http://127.0.0.1:8080 --no-ui --no-agent `
    --api-key-file (Join-Path $root '.local/llm/api-key')
exit $LASTEXITCODE
