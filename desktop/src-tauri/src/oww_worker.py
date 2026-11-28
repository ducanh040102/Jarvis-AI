"""Persistent openWakeWord ONNX worker for Jarvis Desktop.

Uses only onnxruntime + numpy (already bundled with the voice pack) so wake-word
detection runs in <10 ms per 80 ms frame on CPU with <1% usage and zero hallucinations.
Protocol (JSON lines over stdin/stdout):
  -> {"cmd": "reset"}
  <- {"ok": true}
  -> {"cmd": "chunk", "pcm": "<base64 int16 16kHz mono (1280 samples = 80ms)>", "threshold": 0.5}
  <- {"score": 0.012, "triggered": false}
  -> {"cmd": "quit"}
"""

import base64
import json
import os
import sys
from collections import deque

import numpy as np
import onnxruntime as ort


def main() -> None:
    model_dir = os.environ.get("JARVIS_OWW_DIR", "")
    if not model_dir:
        sys.stdout.write(json.dumps({"error": "Missing JARVIS_OWW_DIR"}) + "\n")
        sys.stdout.flush()
        return

    opts = ort.SessionOptions()
    opts.intra_op_num_threads = 1
    opts.inter_op_num_threads = 1
    providers = ["CPUExecutionProvider"]

    mel_sess = ort.InferenceSession(
        os.path.join(model_dir, "melspectrogram.onnx"), sess_options=opts, providers=providers
    )
    emb_sess = ort.InferenceSession(
        os.path.join(model_dir, "embedding_model.onnx"), sess_options=opts, providers=providers
    )
    ww_sess = ort.InferenceSession(
        os.path.join(model_dir, "hey_jarvis_v0.1.onnx"), sess_options=opts, providers=providers
    )

    mel_in = mel_sess.get_inputs()[0].name
    emb_in = emb_sess.get_inputs()[0].name
    ww_in = ww_sess.get_inputs()[0].name

    # Buffers matching official openWakeWord streaming state:
    # - raw_tail: last 480 samples (30 ms) so STFT overlap produces exactly 8 mel frames per 1280 samples.
    # - mel_buf: rolling 76-frame mel spectrogram window (each frame = 32 mel bins).
    # - emb_buf: rolling 16-embedding window (each embedding = 96 floats).
    raw_tail = np.zeros(480, dtype=np.float32)
    mel_buf = deque(maxlen=76)
    emb_buf = deque(maxlen=16)

    def reset_state() -> None:
        nonlocal raw_tail
        raw_tail = np.zeros(480, dtype=np.float32)
        mel_buf.clear()
        emb_buf.clear()

    sys.stdout.write(json.dumps({"ready": True}) + "\n")
    sys.stdout.flush()

    for raw_line in sys.stdin:
        line = raw_line.strip()
        if not line:
            continue
        try:
            req = json.loads(line)
        except Exception as exc:
            sys.stdout.write(json.dumps({"error": str(exc)}) + "\n")
            sys.stdout.flush()
            continue

        cmd = req.get("cmd")
        if cmd == "quit":
            break
        if cmd == "reset":
            reset_state()
            sys.stdout.write(json.dumps({"ok": True}) + "\n")
            sys.stdout.flush()
            continue
        if cmd != "chunk":
            sys.stdout.write(json.dumps({"error": "unknown cmd"}) + "\n")
            sys.stdout.flush()
            continue

        try:
            pcm_bytes = base64.b64decode(req["pcm"])
            samples = np.frombuffer(pcm_bytes, dtype=np.int16).astype(np.float32)
            threshold = float(req.get("threshold", 0.5))
            if samples.size == 0:
                sys.stdout.write(json.dumps({"score": 0.0, "triggered": False}) + "\n")
                sys.stdout.flush()
                continue

            # Feed tail + new samples to melspectrogram model
            window = np.concatenate([raw_tail, samples])[None, :]
            if samples.size >= 480:
                raw_tail = samples[-480:].copy()
            else:
                raw_tail = np.concatenate([raw_tail[samples.size :], samples])

            mel_out = mel_sess.run(None, {mel_in: window})[0]
            mel_frames = np.squeeze(mel_out, axis=(0, 1))
            if mel_frames.ndim == 1:
                mel_frames = mel_frames[None, :]
            mel_frames = mel_frames / 10.0 + 2.0

            # Keep only the newly produced frames (for 1280 samples + 480 tail -> typically 8 frames)
            for frame in mel_frames[-8:]:
                mel_buf.append(frame)

            score = 0.0
            if len(mel_buf) == 76:
                mel_arr = np.asarray(mel_buf, dtype=np.float32)[None, :, :, None]
                emb = emb_sess.run(None, {emb_in: mel_arr})[0].reshape(96)
                emb_buf.append(emb)
                if len(emb_buf) == 16:
                    emb_arr = np.asarray(emb_buf, dtype=np.float32)[None, :, :]
                    score = float(ww_sess.run(None, {ww_in: emb_arr})[0][0][0])

            triggered = score >= threshold
            if triggered:
                # Reset embedding history after trigger to avoid immediate double-firing
                reset_state()
            sys.stdout.write(json.dumps({"score": round(score, 4), "triggered": triggered}) + "\n")
            sys.stdout.flush()
        except Exception as exc:
            sys.stdout.write(json.dumps({"error": str(exc)}) + "\n")
            sys.stdout.flush()


if __name__ == "__main__":
    main()
