use std::{
    fs::{self, File},
    io::{Read, Write},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

use sha2::{Digest, Sha256};
use zip::ZipArchive;

use crate::dev_console::{DevLogger, LogLevel};

const MODEL_NAME: &str = "realesrgan-x4plus";

const DOWNLOAD_URL: &str =
    "https://github.com/xinntao/Real-ESRGAN/releases/download/v0.2.5.0/realesrgan-ncnn-vulkan-20220424-windows.zip";

const BIN_SHA256: &str =
    "713EE713B0353AFAA27976F0563A64A5043BD70B9BD8936C2E26E25EBCDBCDDF";

const PARAM_SHA256: &str =
    "35330ECECCEA33B6C397A72548E788D5D53BECEE4734C50B7FADA36E89F10A86";

static INSTALL_COUNTER: AtomicU64 = AtomicU64::new(0);

pub struct ModelManager {
    model_dir: PathBuf,
    logger: DevLogger,
}

impl ModelManager {
    pub fn new(logger: DevLogger) -> Result<Self, String> {
        let data_dir = dirs::data_local_dir()
            .ok_or("Could not locate local application data directory")?;

        let model_dir = data_dir
            .join("Hyalite")
            .join("models")
            .join(MODEL_NAME);

        Ok(Self { model_dir, logger })
    }

    pub fn model_dir(&self) -> &std::path::Path {
        &self.model_dir
    }

    pub fn is_installed(&self) -> bool {
        let bin_path = self.model_dir.join(format!("{MODEL_NAME}.bin"));
        let param_path = self.model_dir.join(format!("{MODEL_NAME}.param"));

        verify_file_hash(&bin_path, BIN_SHA256)
            && verify_file_hash(&param_path, PARAM_SHA256)
    }

    pub fn install<F>(&self, mut on_progress: F) -> Result<(), String>
    where
        F: FnMut(u64, u64),
    {
        if self.is_installed() {
            self.logger.log(
                LogLevel::Info,
                "Model Manager",
                "Real-ESRGAN model is already installed",
            );
            return Ok(());
        }

        let id = INSTALL_COUNTER.fetch_add(1, Ordering::Relaxed);

        let work_dir = std::env::temp_dir().join(format!(
            "hyalite-model-{}-{id}",
            std::process::id()
        ));

        let parent = self.model_dir
            .parent()
            .ok_or("Could not determine model installation directory")?;

        let staging_dir = parent.join(format!(".{MODEL_NAME}-staging-{id}"));
        let backup_dir = parent.join(format!(".{MODEL_NAME}-backup-{id}"));

        let result = (|| -> Result<(), String> {
            fs::create_dir_all(&work_dir)
                .map_err(|e| format!("Could not create temporary directory: {e}"))?;

            fs::create_dir_all(parent)
                .map_err(|e| format!("Could not create model directory: {e}"))?;

            let archive_path = work_dir.join("download.zip");

            self.logger.log(
                LogLevel::Info,
                "Model Manager",
                "Downloading official Real-ESRGAN release",
            );

            let client = reqwest::blocking::Client::builder()
                .timeout(Duration::from_secs(600))
                .build()
                .map_err(|e| format!("Could not create download client: {e}"))?;

            let mut response = client
                .get(DOWNLOAD_URL)
                .header("User-Agent", "Hyalite")
                .send()
                .and_then(reqwest::blocking::Response::error_for_status)
                .map_err(|e| format!("Model download failed: {e}"))?;

            let total = response.content_length().unwrap_or(0);

            let mut archive_file = File::create(&archive_path)
                .map_err(|e| format!("Could not create download file: {e}"))?;

            let mut downloaded = 0_u64;
            let mut buffer = [0_u8; 64 * 1024];

            loop {
                let count = response.read(&mut buffer)
                    .map_err(|e| format!("Download interrupted: {e}"))?;

                if count == 0 {
                    break;
                }

                downloaded += count as u64;

                if downloaded > 100 * 1024 * 1024 {
                    return Err("Downloaded archive exceeds 100 MB limit".into());
                }

                archive_file.write_all(&buffer[..count])
                    .map_err(|e| format!("Could not save download: {e}"))?;

                on_progress(downloaded, total);
            }

            archive_file.sync_all()
                .map_err(|e| format!("Could not finalize download: {e}"))?;

            self.logger.log(
                LogLevel::Info,
                "Model Manager",
                format!("Download completed: {downloaded} bytes"),
            );

            self.logger.log(
                LogLevel::Debug,
                "Model Manager",
                "Opening downloaded archive",
            );

            let archive_file = File::open(&archive_path)
                .map_err(|e| format!("Could not open downloaded archive: {e}"))?;

            let mut archive = ZipArchive::new(archive_file)
                .map_err(|e| format!("Invalid model archive: {e}"))?;

            let bin = read_verified_entry(
                &mut archive,
                "models/realesrgan-x4plus.bin",
                BIN_SHA256,
                40 * 1024 * 1024,
            )?;

            let param = read_verified_entry(
                &mut archive,
                "models/realesrgan-x4plus.param",
                PARAM_SHA256,
                1024 * 1024,
            )?;

            self.logger.log(
                LogLevel::Info,
                "Model Manager",
                "Both model files passed SHA-256 verification",
            );

            if staging_dir.exists() {
                fs::remove_dir_all(&staging_dir)
                    .map_err(|e| format!("Could not clean staging directory: {e}"))?;
            }

            fs::create_dir(&staging_dir)
                .map_err(|e| format!("Could not create staging directory: {e}"))?;

            fs::write(
                staging_dir.join(format!("{MODEL_NAME}.bin")),
                &bin,
            )
            .map_err(|e| format!("Could not write model weights: {e}"))?;

            fs::write(
                staging_dir.join(format!("{MODEL_NAME}.param")),
                &param,
            )
            .map_err(|e| format!("Could not write model parameters: {e}"))?;

            self.logger.log(
                LogLevel::Info,
                "Model Manager",
                "Prepared verified model files for installation",
            );

            let had_previous_install = self.model_dir.exists();

            if backup_dir.exists() {
                fs::remove_dir_all(&backup_dir)
                    .map_err(|e| format!("Could not clean old backup: {e}"))?;
            }

            if had_previous_install {
                fs::rename(&self.model_dir, &backup_dir)
                    .map_err(|e| format!("Could not preserve existing model: {e}"))?;
            }

            if let Err(error) = fs::rename(&staging_dir, &self.model_dir) {
                if had_previous_install {
                    if let Err(restore_error) =
                        fs::rename(&backup_dir, &self.model_dir)
                    {
                        return Err(format!(
                            "Installation failed: {error}. \
                             Restoring previous model also failed: {restore_error}"
                        ));
                    }
                }

                return Err(format!("Could not install model files: {error}"));
            }

            if !self.is_installed() {
                let _ = fs::remove_dir_all(&self.model_dir);

                if had_previous_install {
                    if let Err(restore_error) =
                        fs::rename(&backup_dir, &self.model_dir)
                    {
                        return Err(format!(
                            "New model verification failed. \
                             Restoring previous model also failed: {restore_error}"
                        ));
                    }
                }

                return Err("Installation completed, but model files are missing".into());
            }

            if had_previous_install {
                if let Err(error) = fs::remove_dir_all(&backup_dir) {
                    self.logger.log(
                        LogLevel::Warn,
                        "Model Manager",
                        format!("Could not remove old model backup: {error}"),
                    );
                }
            }

            self.logger.log(
                LogLevel::Info,
                "Model Manager",
                "Real-ESRGAN model installed successfully",
            );

            Ok(())

        })();

        let _ = fs::remove_dir_all(&work_dir);

        if result.is_err() {
            let _ = fs::remove_dir_all(&staging_dir);

            self.logger.log(
                LogLevel::Error,
                "Model Manager",
                format!(
                    "Model installation failed: {}",
                    result.as_ref().unwrap_err()
                ),
            );
        }

        result
    }
}

fn read_verified_entry(
    archive: &mut ZipArchive<File>,
    expected_path: &str,
    expected_hash: &str,
    max_size: u64,
) -> Result<Vec<u8>, String> {
    let matching: Vec<usize> = archive
        .file_names()
        .enumerate()
        .filter(|(_, name)| {
            name.replace('\\', "/") == expected_path
        })
        .map(|(index, _)| index)
        .collect();

    if matching.len() != 1 {
        return Err(format!(
            "Expected exactly one archive entry for {expected_path}, found {}",
            matching.len()
        ));
    }

    let mut entry = archive
        .by_index(matching[0])
        .map_err(|e| format!("Could not read {expected_path}: {e}"))?;

    if entry.size() > max_size {
        return Err(format!("{expected_path} exceeds size limit"));
    }

    let mut data = Vec::with_capacity(entry.size() as usize);

    entry
        .take(max_size + 1)
        .read_to_end(&mut data)
        .map_err(|e| format!("Could not extract {expected_path}: {e}"))?;

    if data.len() as u64 > max_size {
        return Err(format!("{expected_path} exceeds size limit"));
    }

    let actual_hash = format!("{:X}", Sha256::digest(&data));

    if actual_hash != expected_hash {
        return Err(format!(
            "SHA-256 verification failed for {expected_path}"
        ));
    }

    Ok(data)
}

fn verify_file_hash(path: &std::path::Path, expected_hash: &str) -> bool {
    let Ok(data) = fs::read(path) else {
        return false;
    };

    let actual_hash = format!("{:X}", Sha256::digest(&data));

    actual_hash == expected_hash
}
