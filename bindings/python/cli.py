#!/usr/bin/env python3
"""CLI over the Rust core through ctypes — proves the C ABI works from Python."""

import argparse
import json
import os
import re
import sys
import time
from pathlib import Path

from mijia import Mijia, MijiaError


def default_auth() -> str:
    """MIJIA_AUTH > ./auth.json > ~/.config/mijia-api/auth.json"""
    env = os.environ.get("MIJIA_AUTH")
    if env:
        return env
    local = Path.cwd() / "auth.json"
    if local.exists():
        return str(local)
    return str(Path.home() / ".config" / "mijia-api" / "auth.json")


def dump(value):
    print(json.dumps(value, ensure_ascii=False, indent=2))


def cmd_login(args, client):
    started = client.call("login_begin")
    if started.get("refreshed"):
        print("凭证有效，无需登录")
        return
    print(f"二维码图片: {started.get('qr_url')}")
    print(f"登录链接:   {started.get('login_url')}")
    print("等待扫码...")
    print(client.call("login_poll", timeout=120))


def cmd_list(args, client):
    devices = client.call("list_devices")
    if args.json:
        dump(devices)
        return
    rows = [
        (
            "在线" if d.get("isOnline") else "离线",
            d.get("name", ""),
            d.get("model", ""),
            f"{d.get('home')}/{d.get('room')}",
            d.get("did", ""),
        )
        for d in devices
    ]
    headers = ("状态", "名称", "型号", "位置", "did")
    widths = [max(len(str(r[i])) for r in rows + [headers]) for i in range(len(headers))]
    print("  ".join(h.ljust(w) for h, w in zip(headers, widths)))
    print("-" * 80)
    for row in rows:
        print("  ".join(str(v).ljust(w) for v, w in zip(row, widths)))
    print(f"\n共 {len(rows)} 个设备")


def cmd_homes(args, client):
    dump(client.call("list_homes"))


def cmd_get(args, client):
    result = client.call("get_prop", device=args.device, prop=args.prop)
    print(f"{args.device} 的 {args.prop} = {result['value']}")


def cmd_set(args, client):
    try:
        value = json.loads(args.value)
    except json.JSONDecodeError:
        value = args.value
    result = client.call("set_prop", device=args.device, prop=args.prop, value=value)
    readback = client.call("get_prop", device=args.device, prop=args.prop)
    print(f"{args.device} 的 {args.prop} 已设置为 {value} (code={result['code']})")
    print(f"回读: {readback['value']}")


def cmd_info(args, client):
    info = client.call("device_info", device=args.device)
    if args.json:
        dump(info)
        return
    print(f"{info['name']} ({info['model']} {info['spec_type']})")
    print("\n属性:")
    for p in info["properties"]:
        print(f"  {p['name']:<28} {p['rw']:<3} {p['type']:<6} {p['description']}")
    print("\n动作:")
    for a in info["actions"]:
        print(f"  {a['name']:<28} {a['description']}")


def cmd_scenes(args, client):
    dump(client.call("list_scenes"))


def cmd_consumables(args, client):
    params = {"home_id": args.home_id} if args.home_id else {}
    items = client.call("list_consumables", **params)
    if args.json:
        dump(items)
        return
    if not items:
        print("没有耗材信息")
        return
    for item in items:
        details = item.get("details")
        if isinstance(details, dict):
            desc = details.get("description", "")
            value = details.get("value", "")
            print(f"{item.get('name', '')} / {desc}: {value}")
        else:
            print(f"{item.get('name', '')}: {json.dumps(details, ensure_ascii=False)}")
    print(f"\n共 {len(items)} 项")


def cmd_stats(args, client):
    info = client.call("device_info", device=args.device)

    key = args.key
    if not re.fullmatch(r"(?:prop\.)?\d+\.\d+", key):
        # 允许直接传属性名，自动从规格里取 siid.piid。
        prop = next((p for p in info["properties"] if p["name"] == key), None)
        if prop is None:
            raise MijiaError(f"设备 {args.device} 没有属性 {key}")
        key = f"prop.{prop['method']['siid']}.{prop['method']['piid']}"

    now = int(time.time())
    query = {
        "did": info["did"],
        "key": key,
        "data_type": args.type,
        "limit": args.limit,
        "time_start": now - args.days * 86400,
        "time_end": now,
    }
    dump(client.call("statistics", params=query))


def cmd_history(args, client):
    info = client.call("device_info", device=args.device)

    key = args.key
    if not re.fullmatch(r"(?:prop\.)?\d+\.\d+", key):
        prop = next((p for p in info["properties"] if p["name"] == key), None)
        if prop is None:
            raise MijiaError(f"设备 {args.device} 没有属性 {key}")
        key = f"{prop['method']['siid']}.{prop['method']['piid']}"
    key = key.removeprefix("prop.")

    now = int(time.time())
    query = {
        "did": info["did"],
        "key": key,
        "type": "prop",
        "limit": args.limit,
        "time_start": now - args.days * 86400,
        "time_end": now + 60,
    }
    dump(client.call("device_data", params=query))


def cmd_scene(args, client):
    print(client.call("run_scene", scene=args.scene))


def cmd_raw(args, client):
    params = json.loads(args.params) if args.params else {}
    dump(client.call(args.method, **params))


def build_parser():
    parser = argparse.ArgumentParser(description="mijia Rust core via C ABI")
    parser.add_argument("-p", "--auth", default=default_auth())
    parser.add_argument("--json", action="store_true")
    sub = parser.add_subparsers(dest="command", required=True)

    sub.add_parser("login").set_defaults(func=cmd_login)
    sub.add_parser("list").set_defaults(func=cmd_list)
    sub.add_parser("homes").set_defaults(func=cmd_homes)
    sub.add_parser("scenes").set_defaults(func=cmd_scenes)

    p = sub.add_parser("get")
    p.add_argument("device")
    p.add_argument("prop")
    p.set_defaults(func=cmd_get)

    p = sub.add_parser("set")
    p.add_argument("device")
    p.add_argument("prop")
    p.add_argument("value")
    p.set_defaults(func=cmd_set)

    p = sub.add_parser("info")
    p.add_argument("device")
    p.set_defaults(func=cmd_info)

    p = sub.add_parser("scene")
    p.add_argument("scene")
    p.set_defaults(func=cmd_scene)

    p = sub.add_parser("consumables")
    p.add_argument("home_id", nargs="?")
    p.set_defaults(func=cmd_consumables)

    p = sub.add_parser("stats")
    p.add_argument("device")
    p.add_argument("key", help="属性名（如 power-consumption）或 siid.piid / prop.siid.piid")
    p.add_argument("--type", default="stat_day_v3", help="stat_hour_v3 / stat_day_v3 / ...")
    p.add_argument("--limit", type=int, default=7)
    p.add_argument("--days", type=int, default=7)
    p.set_defaults(func=cmd_stats)

    p = sub.add_parser("history")
    p.add_argument("device")
    p.add_argument("key", help="属性名（如 temperature）或 siid.piid / prop.siid.piid")
    p.add_argument("--limit", type=int, default=1000)
    p.add_argument("--days", type=int, default=7)
    p.set_defaults(func=cmd_history)

    p = sub.add_parser("raw")
    p.add_argument("method")
    p.add_argument("params", nargs="?", default="{}")
    p.set_defaults(func=cmd_raw)

    return parser


def main(argv):
    args = build_parser().parse_args(argv)
    try:
        with Mijia(args.auth) as client:
            args.func(args, client)
    except MijiaError as e:
        print(f"[error] {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
