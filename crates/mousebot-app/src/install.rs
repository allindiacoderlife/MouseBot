//! Per-user voice pack installer supporting both TinyASR (~38 MB) and GGUF/transcribe.cpp models.

use anyhow::{Context, Result, ensure};
use flate2::read::GzDecoder;
use mousebot_core::{
    SpeechModel, VoiceConfig,
    paths::{ONNX_LIB, TRANSCRIBE_LIB},
};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;

pub const TINYASR_MODEL_NAME: &str = "en-ru-uk.tzf";
const TINYASR_GZ_URL: &str =
    "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/en-ru-uk.tzf.gz";
const TINYASR_EST_BYTES: u64 = 38 * 1024 * 1024;

const SILERO_VAD_NAME: &str = "silero_vad.onnx";
const SILERO_VAD_URL: &str = "https://raw.githubusercontent.com/snakers4/silero-vad/v6.3/src/silero_vad/data/silero_vad.onnx";
const SILERO_VAD_SIZE: u64 = 2_204_103;
const SILERO_VAD_HASH: &str = "f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31";

type PinnedFile = (&'static str, &'static str, u64, &'static str);

#[cfg(windows)]
const SPEECH: PinnedFile = (
    "speech.whl",
    "https://files.pythonhosted.org/packages/c1/f5/ec28c26e2b922bf108620beff7526b222820f6ed9608ab3216de38f7cb8f/transcribe_cpp_native-0.6.0-py3-none-win_amd64.whl",
    18_283_895,
    "962831b15077339d2b2fbf3a70d8ade163e67941577f5ffbee3797e5a7d20d4f",
);
#[cfg(windows)]
const ONNX: PinnedFile = (
    "runtime.whl",
    "https://files.pythonhosted.org/packages/a9/3e/27039badc39a1b01628b6b40b1ff1bf4a886e6dfb2f311c483606b7c86f7/onnxruntime-1.32.0-cp312-cp312-win_amd64.whl",
    16_698_767,
    "efe7456952c243a05a53d5b8732953625144642c2f3989094277f6217f0c0c40",
);
#[cfg(target_os = "macos")]
const SPEECH: PinnedFile = (
    "speech.whl",
    "https://files.pythonhosted.org/packages/83/61/045b4540cae41707f09c71b584cf2dfcca9662b874f48fe8ce8a082fba6d/transcribe_cpp_native-0.6.0-py3-none-macosx_11_0_arm64.whl",
    2_838_179,
    "cd55e62b8f164acb44d2a097c1b45ae919d37d819f2b6d86150b08bef44595f8",
);
#[cfg(target_os = "macos")]
const ONNX: PinnedFile = (
    "runtime.whl",
    "https://files.pythonhosted.org/packages/6f/a4/480cd367bc135dd9951c89d461cc6af6be9302cd2ce91e231f6cb0e7ee1b/onnxruntime-1.32.0-cp312-cp312-macosx_14_0_arm64.whl",
    22_519_308,
    "d52510bbbcc880c13b826f7d75cdf33ac5cf0bb864d960000fc29ce73f0cb83e",
);

const RUNTIME: [PinnedFile; 3] = [
    SPEECH,
    ONNX,
    (
        SILERO_VAD_NAME,
        SILERO_VAD_URL,
        SILERO_VAD_SIZE,
        SILERO_VAD_HASH,
    ),
];

#[cfg(windows)]
const REQUIRED: [&str; 4] = [TRANSCRIBE_LIB, ONNX_LIB, "ggml.dll", "ggml-cpu-x64.dll"];
#[cfg(target_os = "macos")]
const REQUIRED: [&str; 6] = [
    TRANSCRIBE_LIB,
    ONNX_LIB,
    "libggml.dylib",
    "libggml-base.dylib",
    "libggml-cpu.dylib",
    "libggml-metal.dylib",
];

fn gguf_model_file(model: SpeechModel) -> PinnedFile {
    match model {
        SpeechModel::Cohere2Nano => (
            model.file_name(),
            "https://huggingface.co/handy-computer/cohere-transcribe-2.0-nano-gguf/resolve/e964315c3683c5c767418452ccce0819f455ac11/cohere-transcribe-2.0-nano-Q4_K_M.gguf",
            334_728_224,
            "96685bb54510d43e6cd7c729d02931a232466721cc4de3cec5d5d4f3438bcf81",
        ),
        SpeechModel::Moonshine => (
            model.file_name(),
            "https://huggingface.co/handy-computer/moonshine-streaming-medium-gguf/resolve/56302cde2ae162d1357a833d91775bcd06e91e1b/moonshine-streaming-medium-Q8_0.gguf",
            295_793_568,
            "f7c9564249b508f6012927ec4f9e536087da53a7047f858ca9975bea5f75299e",
        ),
        SpeechModel::GigaAm => (
            model.file_name(),
            "https://huggingface.co/handy-computer/gigaam-v4-e2e-rnnt-gguf/resolve/442d9ac7b0e71f6db48ad8021600a51bf48509c8/gigaam-v4-e2e-rnnt-Q8_0.gguf",
            255_076_352,
            "debd6179b9948beba5c60c0944285e577f732610dd50dee1233884e4b46e3e29",
        ),
        SpeechModel::TinyAsr => (TINYASR_MODEL_NAME, TINYASR_GZ_URL, TINYASR_EST_BYTES, ""),
    }
}

/// Download size in MiB for the chosen `SpeechModel`.
pub fn download_mb(model: SpeechModel, runtime_ready: bool) -> u64 {
    if model == SpeechModel::TinyAsr {
        let vad = if runtime_ready { 0 } else { SILERO_VAD_SIZE };
        return (TINYASR_EST_BYTES + vad) >> 20;
    }
    let runtime = if runtime_ready {
        0
    } else {
        RUNTIME.iter().map(|f| f.2).sum()
    };
    (gguf_model_file(model).2 + runtime) >> 20
}

pub fn folder() -> Result<PathBuf> {
    Ok(mousebot_core::paths::local_data_root()
        .context("Missing local application folder")?
        .join("MouseBot-Computer")
        .join("voice-0.6"))
}

pub fn tinyasr_folder() -> Result<PathBuf> {
    Ok(mousebot_core::paths::local_data_root()
        .context("Missing local application folder")?
        .join("MouseBot-Computer")
        .join("voice-tinyasr"))
}

pub fn models_folder() -> Result<PathBuf> {
    Ok(mousebot_core::paths::local_data_root()
        .context("Missing local application folder")?
        .join("MouseBot-Computer")
        .join("models"))
}

pub fn configure(cfg: &mut VoiceConfig, dir: &Path, model: SpeechModel) {
    cfg.enabled = true;
    if model == SpeechModel::TinyAsr {
        let tzf_dir = tinyasr_folder().unwrap_or_else(|_| dir.to_path_buf());
        cfg.transcribe_dll_path.clear();
        cfg.stt_model_path = tzf_dir
            .join(TINYASR_MODEL_NAME)
            .to_string_lossy()
            .into_owned();
        cfg.vad_model_path = tzf_dir.join(SILERO_VAD_NAME).to_string_lossy().into_owned();
    } else {
        cfg.transcribe_dll_path = dir.join(TRANSCRIBE_LIB).to_string_lossy().into_owned();
        cfg.stt_model_path = dir.join(model.file_name()).to_string_lossy().into_owned();
        cfg.vad_model_path = dir.join(SILERO_VAD_NAME).to_string_lossy().into_owned();
    }
}

/// Downloads just the selected speech model into `models_folder()`.
pub async fn download_model(model: SpeechModel, mut progress: impl FnMut(u8)) -> Result<PathBuf> {
    if model == SpeechModel::TinyAsr {
        let dir = tinyasr_folder()?;
        tokio::fs::create_dir_all(&dir).await?;
        return download_and_gunzip_tzf(&dir, progress).await;
    }

    let dir = models_folder()?;
    tokio::fs::create_dir_all(&dir).await?;
    let (name, url, size, hash) = gguf_model_file(model);
    let stage = dir.join(format!("{name}.part"));
    let dest = dir.join(name);

    let client = build_client()?;
    let mut response = client.get(url).send().await?.error_for_status()?;
    let mut file = tokio::fs::File::create(&stage).await?;
    let mut digest = Sha256::new();
    let mut count = 0u64;
    let mut percent = 0u8;
    while let Some(bytes) = response.chunk().await? {
        count += bytes.len() as u64;
        ensure!(count <= size, "Unexpected size for {name}");
        digest.update(&bytes);
        file.write_all(&bytes).await?;
        let current = ((count * 100) / size) as u8;
        if current != percent {
            progress(current);
            percent = current;
        }
    }
    file.flush().await?;
    drop(file);
    ensure!(
        count == size && format!("{:x}", digest.finalize()) == hash,
        "Could not verify {name}. Retry the download."
    );
    tokio::fs::rename(stage, &dest).await?;
    Ok(dest)
}

#[cfg(windows)]
fn library_name(name: &str) -> Option<&str> {
    (name == ONNX_LIB
        || name == TRANSCRIBE_LIB
        || (name.starts_with("ggml") && name.ends_with(".dll")))
    .then_some(name)
}

#[cfg(target_os = "macos")]
fn library_name(name: &str) -> Option<&str> {
    if name.starts_with("libonnxruntime.") && name.ends_with(".dylib") {
        return Some(ONNX_LIB);
    }
    (name == TRANSCRIBE_LIB || (name.starts_with("libggml") && name.ends_with(".dylib")))
        .then_some(name)
}

fn unpack(archive: &Path, root: &Path) -> Result<()> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(archive)?)?;
    for i in 0..zip.len() {
        let mut file = zip.by_index(i)?;
        let Some(path) = file.enclosed_name() else {
            continue;
        };
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if let Some(name) = library_name(name) {
            std::io::copy(&mut file, &mut std::fs::File::create(root.join(name))?)?;
        }
    }
    Ok(())
}

/// Downloads the full voice pack (runtime + VAD + model) for the chosen `SpeechModel`.
pub async fn download(dir: &Path, model: SpeechModel, mut progress: impl FnMut(u8)) -> Result<()> {
    if model == SpeechModel::TinyAsr {
        let tzf_dir = tinyasr_folder()?;
        return download_tinyasr_pack(&tzf_dir, progress).await;
    }

    let client = build_client()?;
    tokio::fs::create_dir_all(dir).await?;
    let files: Vec<PinnedFile> = RUNTIME
        .into_iter()
        .chain([gguf_model_file(model)])
        .collect();
    let total = files.iter().map(|f| f.2).sum::<u64>();
    let mut received = 0;
    let mut percent = 0;
    for (name, url, size, hash) in files {
        let stage = dir.join(format!("{name}.part"));
        let dest = dir.join(name);
        let mut response = client.get(url).send().await?.error_for_status()?;
        let mut file = tokio::fs::File::create(&stage).await?;
        let mut digest = Sha256::new();
        let mut count = 0;
        while let Some(bytes) = response.chunk().await? {
            count += bytes.len() as u64;
            ensure!(count <= size, "Unexpected size for {name}");
            digest.update(&bytes);
            file.write_all(&bytes).await?;
            let current = ((received + count) * 100 / total) as u8;
            if current != percent {
                progress(current);
                percent = current;
            }
        }
        file.flush().await?;
        drop(file);
        ensure!(
            count == size && format!("{:x}", digest.finalize()) == hash,
            "Could not verify {name}. Retry the download."
        );
        if name.ends_with(".whl") {
            let (source, root) = (stage.clone(), dir.to_owned());
            tokio::task::spawn_blocking(move || unpack(&source, &root)).await??;
            tokio::fs::remove_file(stage).await?;
        } else {
            tokio::fs::rename(stage, dest).await?;
        }
        received += size;
    }
    for name in REQUIRED {
        ensure!(dir.join(name).is_file(), "Missing {name} in voice pack");
    }
    Ok(())
}

async fn download_tinyasr_pack(dir: &Path, mut progress: impl FnMut(u8)) -> Result<()> {
    tokio::fs::create_dir_all(dir).await?;
    let client = build_client()?;

    let vad_dest = dir.join(SILERO_VAD_NAME);
    if !vad_dest.is_file() {
        let vad_part = dir.join("silero_vad.onnx.part");
        let mut resp = client
            .get(SILERO_VAD_URL)
            .send()
            .await?
            .error_for_status()?;
        let mut file = tokio::fs::File::create(&vad_part).await?;
        let mut digest = Sha256::new();
        let mut count = 0u64;
        while let Some(bytes) = resp.chunk().await? {
            count += bytes.len() as u64;
            ensure!(
                count <= SILERO_VAD_SIZE,
                "Unexpected size for silero_vad.onnx"
            );
            digest.update(&bytes);
            file.write_all(&bytes).await?;
            progress(((count * 10) / SILERO_VAD_SIZE) as u8);
        }
        file.flush().await?;
        drop(file);
        ensure!(
            count == SILERO_VAD_SIZE && format!("{:x}", digest.finalize()) == SILERO_VAD_HASH,
            "Could not verify silero_vad.onnx. Retry the download."
        );
        tokio::fs::rename(vad_part, &vad_dest).await?;
    }
    progress(10);

    download_and_gunzip_tzf(dir, |p| {
        let scaled = 10 + ((p as u16 * 90) / 100) as u8;
        progress(scaled);
    })
    .await?;

    ensure!(
        dir.join(TINYASR_MODEL_NAME).is_file() && vad_dest.is_file(),
        "Missing TinyASR or Silero VAD files after install"
    );
    Ok(())
}

fn build_client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .https_only(true)
        .connect_timeout(std::time::Duration::from_secs(15))
        .read_timeout(std::time::Duration::from_secs(60))
        .build()?)
}

async fn download_and_gunzip_tzf(dir: &Path, mut progress: impl FnMut(u8)) -> Result<PathBuf> {
    let dest = dir.join(TINYASR_MODEL_NAME);
    if dest.is_file() {
        progress(100);
        return Ok(dest);
    }

    let client = build_client()?;
    let gz_part = dir.join("en-ru-uk.tzf.gz.part");
    let tzf_part = dir.join("en-ru-uk.tzf.part");

    let mut resp = client
        .get(TINYASR_GZ_URL)
        .send()
        .await?
        .error_for_status()?;
    let total = resp.content_length().unwrap_or(TINYASR_EST_BYTES).max(1);
    let mut file = tokio::fs::File::create(&gz_part).await?;
    let mut count = 0u64;
    let mut last_pct = 0u8;
    while let Some(bytes) = resp.chunk().await? {
        count += bytes.len() as u64;
        file.write_all(&bytes).await?;
        let pct = ((count * 90) / total).min(90) as u8;
        if pct != last_pct {
            progress(pct);
            last_pct = pct;
        }
    }
    file.flush().await?;
    drop(file);

    let gz_clone = gz_part.clone();
    let tzf_clone = tzf_part.clone();
    tokio::task::spawn_blocking(move || -> Result<()> {
        let src = std::fs::File::open(&gz_clone)?;
        let mut decoder = GzDecoder::new(src);
        let mut out = std::fs::File::create(&tzf_clone)?;
        std::io::copy(&mut decoder, &mut out)?;
        Ok(())
    })
    .await??;

    let _ = tokio::fs::remove_file(&gz_part).await;
    tokio::fs::rename(tzf_part, &dest).await?;
    progress(100);
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_sizes_match_each_model() {
        assert!(download_mb(SpeechModel::TinyAsr, false) < 50);
        assert_eq!(download_mb(SpeechModel::Moonshine, true), 282);
        assert_eq!(download_mb(SpeechModel::GigaAm, true), 243);
        assert_eq!(download_mb(SpeechModel::Cohere2Nano, true), 319);
    }
}
