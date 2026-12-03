use super::{
    apply_hidden_child_window, resolve_chinese_clip_image_service_script_path,
    resolve_python_executable_path, AppState,
};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Default, Deserialize, Serialize)]
struct RuntimeSelection {
    python: Option<PathBuf>,
    managed: Option<String>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GpuRuntimeStatus {
    pub busy: bool,
    kind: String,
    message: String,
    source: Option<String>,
    python: Option<PathBuf>,
    packages: Vec<String>,
    download_bytes: u64,
    downloaded_bytes: u64,
    disk_bytes: u64,
    installed_bytes: u64,
}

fn cancel_file(data_dir: &Path) -> PathBuf {
    root(data_dir).join(format!(".cancel-{}", std::process::id()))
}

fn root(data_dir: &Path) -> PathBuf {
    data_dir.join("gpu-runtime")
}

fn selection(data_dir: &Path) -> RuntimeSelection {
    fs::read(root(data_dir).join("selected.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn managed_python(data_dir: &Path, config: &RuntimeSelection) -> Option<PathBuf> {
    let folder = config.managed.as_ref()?;
    if folder.strip_prefix("runtime-").is_some_and(|id| {
        !id.is_empty()
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    }) {
        return Some(root(data_dir).join(folder).join("python.exe"));
    }
    None
}

fn env_path(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

pub(super) fn python_for(data_dir: &Path, clip: bool) -> Option<PathBuf> {
    let config = selection(data_dir);
    config
        .python
        .as_ref()
        .filter(|path| path.is_file())
        .cloned()
        .or_else(|| managed_python(data_dir, &config).filter(|path| path.is_file()))
        .or_else(|| {
            if clip {
                env_path("ILLUTAG_CLIP_CUDA_PYTHON").or_else(|| env_path("ILLUTAG_WD_CUDA_PYTHON"))
            } else {
                env_path("ILLUTAG_WD_CUDA_PYTHON")
            }
        })
}

fn candidates(data_dir: &Path) -> Vec<(&'static str, PathBuf)> {
    let config = selection(data_dir);
    let managed = managed_python(data_dir, &config);
    let mut result = Vec::new();
    for (label, path) in [
        ("已配置的 Python", config.python),
        ("CLIP 环境变量", env_path("ILLUTAG_CLIP_CUDA_PYTHON")),
        ("WD 环境变量", env_path("ILLUTAG_WD_CUDA_PYTHON")),
        ("illuTag GPU 运行时", managed),
        (
            "已有 illuTag WD CUDA 环境",
            env_path("LOCALAPPDATA").map(|path| {
                path.join("illuTag-wd-cuda-venv")
                    .join("Scripts")
                    .join("python.exe")
            }),
        ),
    ] {
        if let Some(path) =
            path.filter(|p| p.is_file() && !result.iter().any(|(_, other)| other == p))
        {
            result.push((label, path));
        }
    }
    result
}

fn error(message: impl Into<String>) -> GpuRuntimeStatus {
    GpuRuntimeStatus {
        kind: "error".into(),
        message: message.into(),
        ..Default::default()
    }
}

pub fn status(state: &AppState) -> Result<GpuRuntimeStatus, String> {
    let result = state
        .gpu_runtime_status
        .lock()
        .map_err(|e| e.to_string())?
        .clone();
    if !result.kind.is_empty() {
        return Ok(result);
    }
    let config = selection(&state.data_dir);
    let (source, python) = if let Some(python) = config.python.as_ref().filter(|p| p.is_file()) {
        ("已配置的 Python", Some(python.clone()))
    } else {
        (
            "illuTag GPU 运行时",
            managed_python(&state.data_dir, &config).filter(|p| p.is_file()),
        )
    };
    Ok(GpuRuntimeStatus {
        source: python.is_some().then(|| source.into()),
        python,
        ..Default::default()
    })
}

fn script() -> Result<PathBuf, String> {
    let path = resolve_chinese_clip_image_service_script_path()?.with_file_name("gpu_runtime.py");
    if path.is_file() {
        Ok(path)
    } else {
        Err("缺少 GPU 探测脚本，请更新便携包的 scripts 目录".into())
    }
}

fn helper(python: &Path, script: &Path, action: &str) -> Command {
    let mut command = Command::new(python);
    apply_hidden_child_window(&mut command);
    command
        .args(["-I", "-X", "utf8"])
        .arg(script)
        .arg(action)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .env("PYTHONIOENCODING", "utf-8");
    command
}

fn run_probe(python: &Path, script: &Path, action: &str) -> Result<GpuRuntimeStatus, String> {
    let mut child = helper(python, script, action)
        .spawn()
        .map_err(|err| format!("无法启动 Python：{err}"))?;
    let mut stdout = child.stdout.take().expect("piped probe stdout");
    let output = thread::spawn(move || {
        let mut lines = String::new();
        stdout.read_to_string(&mut lines).ok().map(|_| lines)
    });
    let start = Instant::now();
    loop {
        if let Some(exit) = child.try_wait().map_err(|e| e.to_string())? {
            let output = output.join().ok().flatten().unwrap_or_default();
            return output
                .lines()
                .rev()
                .find_map(|line| serde_json::from_str(line).ok())
                .ok_or_else(|| format!("Python 未返回 GPU 探测结果（{exit}）"));
        }
        if start.elapsed() >= Duration::from_secs(45) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("GPU 探测超时".into());
        }
        thread::sleep(Duration::from_millis(30));
    }
}

fn write_selection(data_dir: &Path, config: &RuntimeSelection) -> Result<(), String> {
    let dir = root(data_dir);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let temp = dir.join(".selected.json.tmp");
    let bytes = serde_json::to_vec(config).map_err(|e| e.to_string())?;
    fs::write(&temp, bytes).map_err(|e| e.to_string())?;
    fs::rename(&temp, dir.join("selected.json")).map_err(|e| e.to_string())
}

fn probe(
    state: &AppState,
    script: &Path,
    manual: Option<PathBuf>,
) -> Result<GpuRuntimeStatus, String> {
    let explicit = manual.is_some();
    let paths = if let Some(path) = manual {
        if !path.is_absolute()
            || !path.is_file()
            || !path
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("python.exe"))
        {
            return Err("请选择有效的 python.exe".into());
        }
        vec![("手动选择的 Python", path)]
    } else {
        candidates(&state.data_dir)
    };

    let mut failure = None;
    for (label, path) in paths {
        let result = run_probe(&path, script, "probe");
        match result {
            Ok(mut response) if response.kind == "ready" => {
                let mut config = selection(&state.data_dir);
                let is_managed = managed_python(&state.data_dir, &config).as_ref() == Some(&path);
                config.python = (!is_managed).then(|| path.clone());
                write_selection(&state.data_dir, &config)?;
                response.source = Some(label.into());
                response.python = Some(path);
                return Ok(response);
            }
            Ok(response) if response.kind == "driver" => return Ok(response),
            Ok(response) => failure = Some(response.message),
            Err(reason) => failure = Some(reason),
        }
    }
    if explicit {
        return Err(failure.unwrap_or_else(|| "所选 Python 无法使用 CUDA".into()));
    }
    let mut plan = run_probe(&resolve_python_executable_path(), script, "plan")?;
    if plan.kind == "download" {
        if let Some(reason) = failure {
            plan.message = format!("{reason}。可安装独立 GPU 运行时。");
        }
    }
    Ok(plan)
}

fn install(
    state: &AppState,
    script: &Path,
    packages: &[String],
) -> Result<GpuRuntimeStatus, String> {
    let root = root(&state.data_dir);
    let mut child = helper(&resolve_python_executable_path(), script, "install")
        .arg(&root)
        .arg(packages.join(","))
        .arg(cancel_file(&state.data_dir))
        .arg(std::process::id().to_string())
        .spawn()
        .map_err(|err| format!("无法启动 GPU 安装：{err}"))?;
    let reader = BufReader::new(child.stdout.take().expect("piped install stdout"));
    let mut final_status = None;
    for line in reader.lines().map_while(Result::ok) {
        let Ok(mut update) = serde_json::from_str::<GpuRuntimeStatus>(&line) else {
            continue;
        };
        if matches!(
            update.kind.as_str(),
            "preparing" | "downloading" | "extracting" | "verifying"
        ) {
            update.busy = true;
            if let Ok(mut current) = state.gpu_runtime_status.lock() {
                *current = update;
            }
        } else {
            final_status = Some(update);
        }
    }
    let exit = child.wait().map_err(|err| err.to_string())?;
    let mut result = final_status.ok_or_else(|| format!("GPU 安装未返回结果（{exit}）"))?;
    if result.kind == "ready" {
        result.source = Some("illuTag GPU 运行时".into());
        result.python = managed_python(&state.data_dir, &selection(&state.data_dir));
    }
    Ok(result)
}

pub fn start(state: &AppState, action: &str, python: Option<PathBuf>) -> Result<(), String> {
    if !cfg!(all(windows, target_arch = "x86_64")) {
        return Err("GPU 安装仅支持 Windows x64".into());
    }
    let script = script()?;
    let mut current = state.gpu_runtime_status.lock().map_err(|e| e.to_string())?;
    if current.busy {
        return Err("GPU 任务仍在运行".into());
    }
    let install_requested = action == "install";
    let packages = if install_requested {
        if current.kind != "download" || current.packages.is_empty() {
            return Err("请先检测 GPU 环境并确认下载".into());
        }
        fs::create_dir_all(root(&state.data_dir)).map_err(|e| e.to_string())?;
        let _ = fs::remove_file(cancel_file(&state.data_dir));
        current.packages.clone()
    } else if action == "probe" {
        Vec::new()
    } else {
        return Err("未知的 GPU 操作".into());
    };
    *current = GpuRuntimeStatus {
        busy: true,
        kind: if install_requested {
            "preparing"
        } else {
            "probing"
        }
        .into(),
        message: if install_requested {
            "正在准备安装"
        } else {
            "正在检测 NVIDIA GPU 环境"
        }
        .into(),
        ..Default::default()
    };
    let state = state.clone();
    thread::spawn(move || {
        let result = if install_requested {
            let result = install(&state, &script, &packages);
            let _ = fs::remove_file(cancel_file(&state.data_dir));
            result
        } else {
            probe(&state, &script, python)
        };
        if let Ok(mut current) = state.gpu_runtime_status.lock() {
            *current = result.unwrap_or_else(error);
        }
    });
    Ok(())
}

pub fn cancel(state: &AppState) -> Result<(), String> {
    let current = state.gpu_runtime_status.lock().map_err(|e| e.to_string())?;
    if current.busy && current.kind != "probing" {
        fs::write(cancel_file(&state.data_dir), []).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires a local GPU and ILLUTAG_GPU_TEST_PYTHON"]
    fn reuses_a_valid_runtime_without_download_and_persists_the_selection() {
        let python = env_path("ILLUTAG_GPU_TEST_PYTHON").unwrap();
        let data_dir =
            env::temp_dir().join(format!("illutag-gpu-selection-{}", std::process::id()));
        fs::create_dir(&data_dir).unwrap();
        let state = AppState {
            data_dir: data_dir.clone(),
            ..AppState::default()
        };
        let wait_for_status = |state: &AppState| {
            let start = Instant::now();
            loop {
                let progress = status(state).unwrap();
                if !progress.busy {
                    return progress;
                }
                assert!(start.elapsed() < Duration::from_secs(50));
                thread::sleep(Duration::from_millis(20));
            }
        };
        start(&state, "probe", Some(python.clone())).unwrap();
        assert!(start(&state, "probe", Some(python.clone())).is_err());
        let chosen = wait_for_status(&state);
        assert_eq!(chosen.kind, "ready", "{}", chosen.message);
        assert_eq!(chosen.downloaded_bytes, 0);
        assert_eq!(chosen.python.as_ref(), Some(&python));

        let reopened = AppState {
            data_dir: data_dir.clone(),
            ..AppState::default()
        };
        assert_eq!(python_for(&data_dir, false).as_ref(), Some(&python));
        assert_eq!(python_for(&data_dir, true).as_ref(), Some(&python));
        assert_eq!(status(&reopened).unwrap().python.as_ref(), Some(&python));
        start(&reopened, "probe", None).unwrap();
        let reused = wait_for_status(&reopened);
        assert_eq!(reused.kind, "ready", "{}", reused.message);
        assert_eq!(reused.downloaded_bytes, 0);
        assert_eq!(reused.python, chosen.python);

        fs::remove_file(root(&data_dir).join("selected.json")).unwrap();
        fs::remove_dir(root(&data_dir)).unwrap();
        fs::remove_dir(data_dir).unwrap();
    }
}
