import gzip
import hashlib
import json
import os
import shutil
import urllib.request


def main() -> None:
    commit = os.environ["TINYASR_COMMIT"]
    files = [
        ("en-ru-uk.tzf.gz", "en-ru-uk.tzf", os.environ["MODEL_EN_RU_UK_SHA256"]),
        ("silero_vad.onnx.gz", "silero_vad.onnx", os.environ["MODEL_VAD_SHA256"]),
    ]
    os.makedirs(os.path.join("vendor", "models"), exist_ok=True)
    blob_shas: dict[str, str] = {}

    for gz_name, out_name, expected_sha256 in files:
        url = f"https://github.com/dkaraush/tinyasr/raw/{commit}/models/{gz_name}"
        gz_path = os.path.join("vendor", "models", gz_name)
        out_path = os.path.join("vendor", "models", out_name)
        print(f"Downloading {url}...")
        urllib.request.urlretrieve(url, gz_path)
        with open(gz_path, "rb") as f:
            data = f.read()
        actual_sha256 = hashlib.sha256(data).hexdigest()
        if actual_sha256 != expected_sha256:
            raise RuntimeError(
                f"SHA-256 mismatch for {gz_name}: {actual_sha256} != {expected_sha256}"
            )
        blob_sha1 = hashlib.sha1(f"blob {len(data)}\0".encode() + data).hexdigest()
        blob_shas[out_name] = blob_sha1
        with gzip.open(gz_path, "rb") as f_in, open(out_path, "wb") as f_out:
            shutil.copyfileobj(f_in, f_out)
        print(f"Verified & unpacked {out_name} (git blob sha1: {blob_sha1})")

    info = {
        "tinyasrCommit": commit,
        "tinyasrDate": os.environ.get("TINYASR_DATE", ""),
        "bundledModelSha": blob_shas["en-ru-uk.tzf"],
        "bundledVadSha": blob_shas["silero_vad.onnx"],
    }
    info_path = os.path.join("vendor", "models", "TinyASRBuildInfo.json")
    with open(info_path, "w", encoding="utf-8") as f:
        json.dump(info, f, indent=2)
    print(f"Wrote {info_path}")


if __name__ == "__main__":
    main()
