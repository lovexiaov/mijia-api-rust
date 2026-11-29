#!/usr/bin/env node
// Node binding demo over the same C ABI (koffi FFI).

const path = require("path");
const os = require("os");
const koffi = require("koffi");

const name =
  process.platform === "darwin"
    ? "libmijia.dylib"
    : process.platform === "win32"
      ? "mijia.dll"
      : "libmijia.so";

const libPath =
  process.env.MIJIA_LIB || path.join(__dirname, "..", "..", "target", "release", name);
const authPath =
  process.env.MIJIA_AUTH ||
  path.join(os.homedir(), ".config", "mijia-api", "auth.json");

const lib = koffi.load(libPath);
const abiVersion = lib.func("uint32_t mijia_abi_version()");
const newCtx = lib.func("void *mijia_new(const char *auth_path, _Out_ void **err)");
const call = lib.func(
  "void *mijia_call(void *ctx, const char *method, const char *params, _Out_ void **err)",
);
const freeString = lib.func("void mijia_free_string(void *s)");
const freeCtx = lib.func("void mijia_free(void *ctx)");

function decode(ptr) {
  return ptr ? koffi.decode(ptr, "char", -1) : null;
}

const err = [null];
const ctx = newCtx(authPath, err);
if (!ctx) {
  throw new Error(decode(err[0]) || "mijia_new failed");
}

function invoke(method, params = {}) {
  const out = [null];
  const res = call(ctx, method, JSON.stringify(params), out);
  if (!res) {
    throw new Error(decode(out[0]) || `${method} failed`);
  }
  try {
    return JSON.parse(decode(res));
  } finally {
    freeString(res);
  }
}

try {
  console.log(`ABI v${abiVersion()}`);

  const devices = invoke("list_devices");
  console.log(`设备数量: ${devices.length}`);
  for (const d of devices.slice(0, 5)) {
    console.log(`- ${d.name} [${d.online ? "online" : d.isOnline ? "online" : "offline"}] ${d.model}`);
  }

  const sensor = devices.find((d) => d.model === "miaomiaoce.sensor_ht.t2") || devices[0];
  const temp = invoke("get_prop", { device: sensor.did, prop: "temperature" });
  console.log(`${sensor.name} temperature = ${temp.value}`);

  const consumables = invoke("list_consumables");
  console.log(`耗材: ${consumables.length} 项`);
} finally {
  freeCtx(ctx);
}
