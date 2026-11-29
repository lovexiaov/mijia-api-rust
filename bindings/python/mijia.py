"""ctypes binding for the Rust mijia core (C ABI)."""

import ctypes
import json
import os
import sys
from pathlib import Path


def default_library_path() -> str:
    root = Path(__file__).resolve().parents[2]
    if sys.platform == "darwin":
        name = "libmijia.dylib"
    elif sys.platform == "win32":
        name = "mijia.dll"
    else:
        name = "libmijia.so"
    return str(root / "target" / "release" / name)


class MijiaError(RuntimeError):
    pass


class Mijia:
    def __init__(self, auth_path: str | os.PathLike | None = None, lib_path: str | None = None):
        self._lib = ctypes.CDLL(lib_path or os.environ.get("MIJIA_LIB") or default_library_path())
        lib = self._lib

        lib.mijia_abi_version.restype = ctypes.c_uint32
        lib.mijia_new.argtypes = [ctypes.c_char_p, ctypes.POINTER(ctypes.c_char_p)]
        lib.mijia_new.restype = ctypes.c_void_p
        lib.mijia_call.argtypes = [
            ctypes.c_void_p,
            ctypes.c_char_p,
            ctypes.c_char_p,
            ctypes.POINTER(ctypes.c_char_p),
        ]
        lib.mijia_call.restype = ctypes.c_void_p
        lib.mijia_free.argtypes = [ctypes.c_void_p]
        lib.mijia_free_string.argtypes = [ctypes.c_void_p]

        err = ctypes.c_char_p()
        path = "" if auth_path is None else str(auth_path)
        self._ctx = lib.mijia_new(path.encode("utf-8"), ctypes.byref(err))
        if not self._ctx:
            raise MijiaError(self._take_error(err))

    @property
    def abi_version(self) -> int:
        return self._lib.mijia_abi_version()

    def _take_error(self, err: ctypes.c_char_p) -> str:
        if not err.value:
            return "unknown error"
        message = err.value.decode("utf-8", "replace")
        self._lib.mijia_free_string(ctypes.cast(err, ctypes.c_void_p))
        return message

    def call(self, method: str, **params):
        err = ctypes.c_char_p()
        payload = json.dumps(params, ensure_ascii=False).encode("utf-8")
        raw = self._lib.mijia_call(
            self._ctx, method.encode("utf-8"), payload, ctypes.byref(err)
        )
        if not raw:
            raise MijiaError(self._take_error(err))
        try:
            return json.loads(ctypes.string_at(raw).decode("utf-8"))
        finally:
            self._lib.mijia_free_string(raw)

    def close(self) -> None:
        if getattr(self, "_ctx", None):
            self._lib.mijia_free(self._ctx)
            self._ctx = None

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()

    def __del__(self):
        try:
            self.close()
        except Exception:
            pass
