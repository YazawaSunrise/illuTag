"""Probe or bootstrap illuTag's isolated Windows CUDA runtime without pip."""
import contextlib
import ctypes
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import sysconfig
import tempfile
import urllib.error
import urllib.request
import zipfile


GPU_PROBE_SCRIPT = Path(__file__).resolve()
DLL_DIRECTORIES = []
CHUNK_BYTES = 1024 * 1024


def emit(**fields):
    print(json.dumps(fields, ensure_ascii=False), flush=True)


def cuda_dll_paths():
    paths = list(sorted((Path(sysconfig.get_path("platlib")) / "nvidia").glob("*/bin")))
    paths += [Path(item) for item in os.environ.get("ILLUTAG_CUDA_DLL_DIRS", "").split(os.pathsep) if item]
    if os.environ.get("CUDA_PATH"):
        paths.append(Path(os.environ["CUDA_PATH"]) / "bin")
    paths += [Path(item) for item in os.environ.get("PATH", "").split(os.pathsep) if item]
    return list(dict.fromkeys(str(p) for p in paths if p.is_absolute() and p.is_dir()))


def configure_cuda_dlls(ort=None):
    if os.name == "nt":
        paths = cuda_dll_paths()
        for path in paths:
            try:
                DLL_DIRECTORIES.append(os.add_dll_directory(path))
            except OSError:
                pass
        os.environ["PATH"] = os.pathsep.join(paths)
    if ort is not None and hasattr(ort, "preload_dlls"):
        ort._illutag_dll_directories = DLL_DIRECTORIES
        ort.preload_dlls()


def driver_info():
    if os.name != "nt":
        raise RuntimeError("自动安装仅支持 Windows x64")
    try:
        driver = ctypes.WinDLL("nvcuda.dll", winmode=0x800)
    except OSError as error:
        raise RuntimeError("未检测到 NVIDIA CUDA 驱动，请确认显卡支持 CUDA 且已安装驱动") from error
    code = driver.cuInit(0)
    count = ctypes.c_int()
    if code != 0 or driver.cuDeviceGetCount(ctypes.byref(count)) != 0:
        if code == 100:
            raise RuntimeError("未检测到可用的 NVIDIA GPU")
        raise RuntimeError(f"NVIDIA 驱动无法初始化（CUDA 错误 {code}），请检查显卡驱动")
    if not count.value:
        raise RuntimeError("未检测到可用的 NVIDIA GPU")
    version = ctypes.c_int()
    major, minor = ctypes.c_int(), ctypes.c_int()
    # ONNX Runtime and both encoders use CUDA device 0 by default.
    if (driver.cuDriverGetVersion(ctypes.byref(version)) != 0
            or driver.cuDeviceGetAttribute(ctypes.byref(major), 75, 0) != 0
            or driver.cuDeviceGetAttribute(ctypes.byref(minor), 76, 0) != 0):
        raise RuntimeError("无法读取 NVIDIA 驱动或设备信息")
    return version.value, major.value * 10 + minor.value


def probe():
    try:
        driver_info()
    except RuntimeError as error:
        return {"kind": "driver", "message": str(error)}
    try:
        import numpy as np
        import onnxruntime as ort
        from PIL import Image
        Image.new("RGB", (1, 1)).resize((2, 2))
    except (ImportError, OSError) as error:
        return {"kind": "ort", "message": f"Python 缺少可用的推理依赖：{error}"}
    if "CUDAExecutionProvider" not in ort.get_available_providers():
        return {"kind": "ort", "message": "当前 Python 未安装 GPU 版 ONNX Runtime"}
    try:
        with contextlib.redirect_stdout(sys.stderr):
            configure_cuda_dlls(ort)
            options = ort.SessionOptions()
            options.add_session_config_entry("session.disable_cpu_ep_fallback", "1")
            # Conv(X[1,1,4,4], W[1,1,1,1]) -> Y, ONNX IR 8 / opset 13.
            model = bytes.fromhex("08083a7b0a0f0a01580a01571201592204436f6e761211696c6c757461675f6770755f70726f62655a1b0a015812160a14080112100a0208010a0208010a0208040a0208045a1b0a015712160a14080112100a0208010a0208010a0208010a020801621b0a015912160a14080112100a0208010a0208010a0208040a0208044202100d")
            session = ort.InferenceSession(model, sess_options=options, providers=[
                ("CUDAExecutionProvider", {"cudnn_conv_algo_search": "HEURISTIC"}),
            ])
            session.disable_fallback()
            if session.get_providers()[0] != "CUDAExecutionProvider":
                raise RuntimeError("CUDA provider 未能载入")
            x = np.arange(16, dtype=np.float32).reshape(1, 1, 4, 4)
            y = session.run(None, {"X": x, "W": np.full((1, 1, 1, 1), 2, np.float32)})[0]
            if not np.array_equal(y, x * 2):
                raise RuntimeError("CUDA 卷积结果校验失败")
    except Exception as error:
        detail = str(error).splitlines()[0][:320]
        return {"kind": "cuda", "message": f"CUDA/cuDNN 运行库不可用，或 GPU 推理失败：{detail}"}
    return {"kind": "ready", "message": f"已通过 CUDA 推理验证（ONNX Runtime {ort.__version__}）"}


def wheels():
    return json.loads(GPU_PROBE_SCRIPT.with_name("gpu_wheels_win311.json").read_text(encoding="utf-8"))


def dlls_loadable(names):
    paths = cuda_dll_paths()
    for name in names:
        for candidate in [str(Path(path) / name) for path in paths] + [name]:
            try:
                ctypes.WinDLL(candidate)
                break
            except OSError:
                continue
        else:
            return False
    return True


def install_plan():
    try:
        version, capability = driver_info()
        if version < 12090:
            raise RuntimeError("自动安装的 CUDA 12.9 组合需要更新的 NVIDIA 驱动")
        if capability < 75:
            raise RuntimeError("此 GPU 不在自动安装的 cuDNN 版本支持范围内")
    except RuntimeError as error:
        return {"kind": "driver", "message": str(error)}
    configure_cuda_dlls()
    items = [wheel for i, wheel in enumerate(wheels()) if i == 0 or not dlls_loadable(wheel["dlls"])]
    total = sum(wheel["bytes"] for wheel in items)
    return {
        "kind": "download", "message": "需要安装 GPU 版 ONNX Runtime 或补齐 CUDA/cuDNN 运行库",
        "packages": [wheel["package"] for wheel in items],
        "downloadBytes": total, "diskBytes": total * 3 + 256 * 1024 * 1024,
    }


class Cancelled(Exception):
    pass


def save_config(root, config):
    with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=root, delete=False) as file:
        try:
            json.dump(config, file, ensure_ascii=False)
            file.close()
            os.replace(file.name, root / "selected.json")
        finally:
            Path(file.name).unlink(missing_ok=True)


def install(root, approved_names, cancel_file, owner=0):
    import msvcrt

    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.OpenProcess.restype = ctypes.c_void_p
    kernel.WaitForSingleObject.argtypes = [ctypes.c_void_p, ctypes.c_uint32]
    kernel.CloseHandle.argtypes = [ctypes.c_void_p]
    parent = kernel.OpenProcess(0x00100000, 0, owner) if owner else None
    if owner and not parent:
        raise Cancelled()

    def check_cancel():
        if cancel_file.exists() or (parent and kernel.WaitForSingleObject(parent, 0) == 0):
            raise Cancelled()

    try:
        check_cancel()
        root.mkdir(parents=True, exist_ok=True)
        with (root / ".install.lock").open("a+b") as lock:
            try:
                msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
            except OSError as error:
                raise RuntimeError("另一个 illuTag 实例正在安装 GPU 运行时") from error
            return install_runtime(root, approved_names, check_cancel)
    finally:
        if parent:
            kernel.CloseHandle(parent)


def install_runtime(root, approved_names, check_cancel):
    plan = install_plan()
    if plan["kind"] != "download":
        return plan
    if plan["packages"] != approved_names:
        return plan
    if sys.version_info[:2] != (3, 11) or sys.maxsize <= 2**32:
        raise RuntimeError("自动安装需要主包内置的 64 位 Python 3.11")
    items = {item["package"]: item for item in wheels()}
    root.mkdir(parents=True, exist_ok=True)
    if shutil.disk_usage(root).free < plan["diskBytes"]:
        raise RuntimeError("数据目录所在磁盘空间不足")
    stage = Path(tempfile.mkdtemp(prefix=".install-", dir=root))
    downloaded = 0
    installed = None
    try:
        emit(kind="preparing", message="正在准备独立 Python 运行时")
        source = Path(sys.executable).parent
        packages = Path(sysconfig.get_path("platlib"))
        if not (source / "python311._pth").is_file() or not packages.is_relative_to(source):
            raise RuntimeError("无法找到内置 Python 3.11 运行时")
        target = stage / "python"

        def copy_file(src, dst):
            check_cancel()
            return shutil.copy2(src, dst)

        def ignore(folder, names):
            if Path(folder) == source:
                return set(names) - {
                    "LICENSE.txt", "python311.zip", "python.exe",
                    *(name for name in names if name.endswith((".dll", ".pyd"))),
                }
            return [name for name in names if name == "__pycache__" or name.startswith(
                ("onnxruntime", "nvidia", "pip", "setuptools", "wheel", "_distutils_hack", "distutils-precedence")
            )]

        shutil.copytree(source, target, ignore=ignore, copy_function=copy_file)
        libs = target / "Lib" / "site-packages"
        libs.parent.mkdir(exist_ok=True)
        shutil.copytree(packages, libs, ignore=ignore, copy_function=copy_file)
        (target / "python311._pth").write_text("python311.zip\n.\nLib\\site-packages\nimport site\n", encoding="ascii")
        archive = stage / "download.whl"
        for name in approved_names:
            check_cancel()
            wheel = items[name]
            expected_size = wheel["bytes"]
            digest = hashlib.sha256()
            received = 0
            try:
                with urllib.request.urlopen(wheel["url"], timeout=15) as response, archive.open("wb") as output:
                    while block := response.read(CHUNK_BYTES):
                        check_cancel()
                        received += len(block)
                        if received > expected_size:
                            raise RuntimeError(f"{name} 下载大小校验失败")
                        output.write(block)
                        digest.update(block)
                        emit(kind="downloading", message=f"正在下载 {name}",
                             downloadedBytes=downloaded + received, downloadBytes=plan["downloadBytes"])
            except (urllib.error.URLError, TimeoutError) as error:
                raise RuntimeError(f"下载 {name} 失败，请检查网络后重试") from error
            if received != expected_size or digest.hexdigest() != wheel["sha256"]:
                raise RuntimeError(f"{name} 未通过 SHA-256 校验，请重试")
            downloaded += received
            emit(kind="extracting", message=f"正在解压 {name}",
                 downloadedBytes=downloaded, downloadBytes=plan["downloadBytes"])
            with zipfile.ZipFile(archive) as zip_file:
                if shutil.disk_usage(root).free < sum(item.file_size for item in zip_file.infolist()):
                    raise RuntimeError("磁盘空间不足，无法解压 GPU 运行库")
                for item in zip_file.infolist():
                    relative = Path(item.filename)
                    if relative.anchor or ".." in relative.parts or ":" in item.filename or "\\" in item.filename:
                        raise RuntimeError("GPU 依赖包含无效的文件路径")
                    if item.is_dir():
                        continue
                    destination = libs / relative
                    destination.parent.mkdir(parents=True, exist_ok=True)
                    with zip_file.open(item) as zipped, destination.open("wb") as output:
                        while block := zipped.read(CHUNK_BYTES):
                            check_cancel()
                            output.write(block)
            archive.unlink()
        check_cancel()
        emit(kind="verifying", message="正在验证 GPU 推理")
        process = subprocess.run(
            [str(target / "python.exe"), "-X", "utf8", str(GPU_PROBE_SCRIPT), "probe"],
            capture_output=True, encoding="utf-8", errors="replace", timeout=45,
            creationflags=subprocess.CREATE_NO_WINDOW,
        )
        check_cancel()
        if not process.stdout.strip():
            raise RuntimeError(f"GPU 运行时未返回探测结果（{process.returncode}）")
        status = json.loads(process.stdout.splitlines()[-1])
        if status["kind"] != "ready":
            raise RuntimeError(status["message"])
        installed = root / stage.name.replace(".install-", "runtime-", 1)
        target.rename(installed)
        size = sum(path.stat().st_size for path in installed.rglob("*") if path.is_file())
        check_cancel()
        save_config(root, {"managed": installed.name})
        installed = None
        return dict(status, downloadedBytes=downloaded, installedBytes=size)
    finally:
        shutil.rmtree(stage, ignore_errors=True)
        if installed is not None:
            shutil.rmtree(installed, ignore_errors=True)


if __name__ == "__main__":
    try:
        mode = sys.argv[1]
        if mode == "probe":
            emit(**probe())
        elif mode == "plan":
            emit(**install_plan())
        elif mode == "install":
            root, package_names, cancel_file, *owner = sys.argv[2:]
            emit(**install(Path(root), package_names.split(","), Path(cancel_file), int(owner[0]) if owner else 0))
    except Cancelled:
        emit(kind="cancelled", message="已取消 GPU 安装")
    except Exception as error:
        emit(kind="error", message=str(error))
