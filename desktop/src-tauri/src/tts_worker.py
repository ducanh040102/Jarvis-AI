"""Keep-warm local TTS worker for Jarvis Desktop (VieNeu-TTS v3 Turbo ONNX + Piper + SAPI fallback)."""
from __future__ import annotations

import base64
import io
import json
import os
import sys
import wave
from pathlib import Path

# Keep stdout strictly reserved for JSONL IPC responses.
_IPC_OUT = sys.stdout
sys.stdout = sys.stderr


def _emit(payload: dict) -> None:
    _IPC_OUT.write(json.dumps(payload, ensure_ascii=False) + "\n")
    _IPC_OUT.flush()


def _float_to_pcm16(samples) -> bytes:
    import numpy as np

    arr = np.asarray(samples, dtype=np.float32).reshape(-1)
    if arr.size == 0:
        return b""
    clipped = np.clip(arr, -1.0, 1.0)
    return (clipped * 32767.0).astype("<i2").tobytes()


class EnginePool:
    def __init__(self, config: dict) -> None:
        self.config = config
        self._vieneu = None
        self._piper: dict[str, object] = {}

    def vieneu(self):
        if self._vieneu is None:
            onnx_dir = self.config.get("vieneu_onnx_dir") or None
            codec_dir = self.config.get("vieneu_codec_dir") or None
            from vieneu._v3_turbo_engine.onnx_runtime_lite import OnnxV3LiteEngine
            from vieneu.v3turbo import V3TurboVieNeuTTS

            local_onnx = onnx_dir and Path(onnx_dir).is_dir()
            local_codec = codec_dir and Path(codec_dir).is_dir()
            if local_onnx or local_codec:
                orig_fetch = OnnxV3LiteEngine._fetch

                @staticmethod
                def _local_fetch(repo: str, files: list, subfolder=None):
                    if local_codec and ("MOSS-Audio-Tokenizer" in repo or "moss_audio_tokenizer" in " ".join(files)):
                        return Path(codec_dir)
                    if local_onnx and ("VieNeu" in repo or "vieneu_prefill.onnx" in files):
                        return Path(onnx_dir)
                    return orig_fetch(repo, files, subfolder)

                OnnxV3LiteEngine._fetch = _local_fetch

            kwargs = {
                "device": "cpu",
                "backend": "onnx",
                "precision": "int8",
                "threads": 4,
            }
            if local_onnx:
                kwargs["onnx_dir"] = onnx_dir
                kwargs["backbone_repo"] = str(Path(onnx_dir).parent)
            self._vieneu = V3TurboVieNeuTTS(**kwargs)
            if local_codec and hasattr(self._vieneu.engine, "codec_dir"):
                self._vieneu.engine.codec_dir = Path(codec_dir)
        return self._vieneu

    def piper(self, model_path: str):
        if model_path not in self._piper:
            from piper.voice import PiperVoice

            self._piper[model_path] = PiperVoice.load(model_path)
        return self._piper[model_path]

    def synthesize_piper(self, req_id: int, model_path: str, text: str) -> None:
        voice = self.piper(model_path)
        sr = int(getattr(voice.config, "sample_rate", 22050))
        emitted = False
        if hasattr(voice, "synthesize_stream_raw"):
            for raw in voice.synthesize_stream_raw(text):
                if raw:
                    emitted = True
                    _emit({"id": req_id, "sr": sr, "pcm": base64.b64encode(raw).decode("ascii")})
        if not emitted:
            buf = io.BytesIO()
            with wave.open(buf, "wb") as wav_file:
                voice.synthesize(text, wav_file)
            buf.seek(0)
            with wave.open(buf, "rb") as reader:
                sr = reader.getframerate()
                raw = reader.readframes(reader.getnframes())
                if raw:
                    _emit({"id": req_id, "sr": sr, "pcm": base64.b64encode(raw).decode("ascii")})

    def synthesize_sapi(self, req_id: int, text: str, lang: str) -> None:
        import subprocess

        # Safe offline Windows SAPI5 synthesis via PowerShell System.Speech (no shell interpolation of text).
        script = (
            "[Console]::InputEncoding = [System.Text.Encoding]::UTF8; "
            "$text = [Console]::In.ReadToEnd(); "
            "Add-Type -AssemblyName System.Speech; "
            "$synth = New-Object System.Speech.Synthesis.SpeechSynthesizer; "
            "$culture = if ($env:JARVIS_TTS_LANG -eq 'vi') { 'vi-VN' } else { 'en-US' }; "
            "$match = $synth.GetInstalledVoices() | Where-Object { $_.Enabled -and $_.VoiceInfo.Culture.Name -like \"$($culture.Substring(0,2))*\" } | Select-Object -First 1; "
            "if ($match) { $synth.SelectVoice($match.VoiceInfo.Name) }; "
            "$ms = New-Object System.IO.MemoryStream; "
            "$fmt = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(22050, [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen, [System.Speech.AudioFormat.AudioChannel]::Mono); "
            "$synth.SetOutputToAudioStream($ms, $fmt); "
            "$synth.Speak($text); "
            "[Console]::OpenStandardOutput().Write($ms.ToArray(), 0, [int]$ms.Length)"
        )
        env = os.environ.copy()
        env["JARVIS_TTS_LANG"] = lang
        proc = subprocess.run(
            ["powershell.exe", "-NoProfile", "-NonInteractive", "-Command", script],
            input=text.encode("utf-8"),
            capture_output=True,
            env=env,
            timeout=20,
            creationflags=0x08000000,
        )
        if proc.returncode != 0 or not proc.stdout:
            raise RuntimeError("Windows Speech không tạo được âm thanh.")
        _emit({"id": req_id, "sr": 22050, "pcm": base64.b64encode(proc.stdout).decode("ascii")})

    def handle(self, req: dict) -> None:
        req_id = int(req.get("id", 0))
        cmd = req.get("cmd", "speak")
        if cmd == "warmup":
            if self.config.get("has_vieneu"):
                self.vieneu()
            _emit({"id": req_id, "done": True})
            return

        text = str(req.get("text", "")).strip()
        if not text:
            _emit({"id": req_id, "done": True})
            return

        lang = str(req.get("lang", "vi"))
        voice = str(req.get("voice", "Hải Đăng"))
        piper_vi = self.config.get("piper_vi") or ""
        piper_en = self.config.get("piper_en") or ""

        if lang == "en":
            if voice == "Piper English" and piper_en and Path(piper_en).is_file():
                self.synthesize_piper(req_id, piper_en, text)
            else:
                self.synthesize_sapi(req_id, text, "en")
            _emit({"id": req_id, "done": True})
            return

        if voice == "Piper (Nhẹ)" and piper_vi and Path(piper_vi).is_file():
            self.synthesize_piper(req_id, piper_vi, text)
            _emit({"id": req_id, "done": True})
            return

        if self.config.get("has_vieneu"):
            tts = self.vieneu()
            sr = int(getattr(tts, "sample_rate", 48000))
            resolved = tts.resolve_voice_name(voice) or "Hải Đăng"
            for chunk in tts.infer_stream(text, voice=resolved, apply_watermark=False):
                pcm = _float_to_pcm16(chunk)
                if pcm:
                    _emit({"id": req_id, "sr": sr, "pcm": base64.b64encode(pcm).decode("ascii")})
            _emit({"id": req_id, "done": True})
            return

        if piper_vi and Path(piper_vi).is_file():
            self.synthesize_piper(req_id, piper_vi, text)
            _emit({"id": req_id, "done": True})
            return

        self.synthesize_sapi(req_id, text, "vi")
        _emit({"id": req_id, "done": True})


def main() -> None:
    cfg_raw = os.environ.get("JARVIS_TTS_CONFIG", "{}")
    pool = EnginePool(json.loads(cfg_raw))
    _emit({"id": 0, "ready": True})
    for line in sys.stdin:
        line = line.lstrip("\ufeff").strip()
        if not line:
            continue
        req_id = 0
        try:
            req = json.loads(line)
            req_id = int(req.get("id", 0))
            if req.get("cmd") == "quit":
                _emit({"id": req_id, "done": True})
                return
            pool.handle(req)
        except Exception as exc:  # noqa: BLE001
            _emit({"id": req_id, "error": str(exc)})


if __name__ == "__main__":
    main()
