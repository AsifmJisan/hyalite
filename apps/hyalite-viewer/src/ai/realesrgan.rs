use std::{
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
};

const MODEL_NAME: &str = "realesrgan-x4plus";

pub struct RealEsrgan {
    engine_dir: PathBuf,
    model_dir: PathBuf,
}

impl RealEsrgan {
    pub fn new() -> Result<Self, String> {
        let engine_dir = if let Some(path) =
            std::env::var_os("HYALITE_AI_DIR")
        {
            PathBuf::from(path)
        } else {
            let exe = std::env::current_exe()
                .map_err(|e| format!("Could not locate viewer: {e}"))?;

            exe.parent()
                .ok_or("Could not locate viewer directory")?
                .join("ai")
                .join("realesrgan")
        };

        let executable =
            engine_dir.join("realesrgan-ncnn-vulkan.exe");

        if !executable.is_file() {
            return Err(format!(
                "Real-ESRGAN executable not found: {}",
                executable.display()
            ));
        }

        let data_dir = dirs::data_local_dir()
            .ok_or("Could not locate the local application data directory")?;

        let model_dir = data_dir
            .join("Hyalite")
            .join("models")
            .join(MODEL_NAME);

        Ok(Self {
            engine_dir,
            model_dir,
        })
    }

    pub fn model_dir(&self) -> &Path {
        &self.model_dir
    }

    pub fn is_model_installed(&self) -> bool {
        self.model_dir.join(format!("{MODEL_NAME}.bin")).is_file()
            && self.model_dir.join(format!("{MODEL_NAME}.param")).is_file()
    }

    pub fn enhance_with_progress<F>(
        &self,
        input: &Path,
        output: &Path,
        mut on_progress: F,
    ) -> Result<(), String>
    where
        F: FnMut(f32),
    {
        if !self.is_model_installed() {
            return Err(format!(
                "AI model is not installed. Expected model files in: {}",
                self.model_dir.display()
            ));
        }

        let executable =
            self.engine_dir.join("realesrgan-ncnn-vulkan.exe");

        let mut child = Command::new(executable)
            .current_dir(&self.engine_dir)
            .arg("-i")
            .arg(input)
            .arg("-o")
            .arg(output)
            .arg("-m")
            .arg(&self.model_dir)
            .args([
                "-n", MODEL_NAME,
                "-s", "4",
                "-t", "128",
                "-g", "0",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Could not launch Real-ESRGAN: {e}"))?;

        let stdout = child.stdout.take()
            .ok_or("Could not capture Real-ESRGAN stdout")?;

        let stderr = child.stderr.take()
            .ok_or("Could not capture Real-ESRGAN stderr")?;

        let (tx, rx) = mpsc::channel::<(bool, String)>();

        let stdout_tx = tx.clone();

        let stdout_thread = thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                if let Ok(line) = line {
                    let _ = stdout_tx.send((false, line));
                } else {
                    break;
                }
            }
        });

        let stderr_tx = tx.clone();

        let stderr_thread = thread::spawn(move || {
            for line in BufReader::new(stderr).lines() {
                if let Ok(line) = line {
                    let _ = stderr_tx.send((true, line));
                } else {
                    break;
                }
            }
        });

        drop(tx);

        let mut error_output = String::new();

        while let Ok((is_stderr, line)) = rx.recv() {
            if is_stderr {
                error_output.push_str(&line);
                error_output.push('\n');
            }

            if let Some(value) = line.trim().strip_suffix('%') {
                if let Ok(percentage) = value.trim().parse::<f32>() {
                    on_progress(percentage.clamp(0.0, 100.0));
                }
            }
        }

        let _ = stdout_thread.join();
        let _ = stderr_thread.join();

        let status = child.wait()
            .map_err(|e| format!("Could not wait for Real-ESRGAN: {e}"))?;

        if !status.success() {
            return Err(format!(
                "Real-ESRGAN failed:\n{}",
                error_output
            ));
        }

        if !output.is_file() {
            return Err("Real-ESRGAN produced no output.".into());
        }

        Ok(())
    }
}
