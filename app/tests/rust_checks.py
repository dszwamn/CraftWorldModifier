"""Build the Tauri tests once and run each WebView2 test in its own process.

Standalone UI replay scripts use the same compiler path. No game editing,
release build, installer or update command is called here.
"""
import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
from functools import lru_cache
from pathlib import Path

APP=Path(__file__).resolve().parents[1]
TAURI=APP/"src-tauri"
ROOT=APP.parent
BIN="CTW_RUST_TEST_EXE"
DESKTOP=(
    "update_rehearsal","feature_scope","pandora_saves","rule_saves",
    "saved_gate","retained_records","saved_layout","saved_arrivals","saved_health","saved_drops","saved_chronicle",
    "map_copy","template_copy","generation_copy","copy_digest","quick_copy","save_basics","save_project","secondary_project","slot_reopen","recipe_copy",
    "shop_copy","magic_copy","portal_copy","rate_copy","xml_bundle","retained_xml","saved_residents","save_quests","save_structures","room_survey","added_room_copy","snapshot_review","event_rehearsal","object_archive",
)
LIVE=(
    "object_layout",
    "creature_trial",
    "scene_review",
    "rule_trial",
    "live_read_only","live_quests","inventory_copy","dwarf_alias","resident_plan","arrival_roster","toolbox_v2",
    "object_review","room_review","room_generation","gold_session",
)
BROWSER=(
    "test_gold_session","test_mana_session","test_xp_session","test_clock_session","test_timer_session","test_vital_session","test_stock_session","test_visibility_session","test_resident_apply",
    "test_toolbox_v2","test_release_ui","test_live_data","test_rule_saves","test_pandora_session","test_saved_arrivals","test_saved_health","test_saved_drops","test_saved_chronicle","test_map_copy","test_template_copy",
    "replay_save_maps","test_save_structures","test_inventory_copy","test_resident_quests","test_saved_residents","test_room_generation",
    "test_recipe_copy","test_shop_copy","test_magic_copy","test_rate_copy","test_wave_copy","test_save_basics","test_save_project","test_project_slot","test_snapshot_events","test_event_rehearsal","test_object_archive",
)


@lru_cache(maxsize=1)
def executable():
    """Only opt in to a prebuilt binary for child scripts of this run."""
    cached=os.environ.get(BIN)
    if cached:
        binary=Path(cached).resolve(strict=True)
        if not binary.is_file() or not re.fullmatch(r"ctw_app-[0-9a-f]+(?:\.exe)?", binary.name):
            raise RuntimeError("需要 Cargo 生成的 ctw-app 测试程序")
        if binary.parent.name!="deps" or binary.parent.parent.name!="debug":
            raise RuntimeError("需要调试构建目录中的测试程序")
        return binary
    run=subprocess.run(["cargo","test","--offline","--locked","--manifest-path",
        str(TAURI/"Cargo.toml"),"--no-run","--bin","ctw-app","--message-format=json-render-diagnostics"],
        cwd=ROOT,env={"CARGO_BUILD_JOBS":"1",**os.environ},check=True,
        encoding="utf-8",stdout=subprocess.PIPE)
    candidates=set()
    for line in run.stdout.splitlines():
        row=json.loads(line)
        if (row.get("reason")=="compiler-artifact" and row.get("profile",{}).get("test")
                and row["target"]["name"]=="ctw-app" and row.get("executable")):
            candidates.add(Path(row["executable"]).resolve(strict=True))
    if len(candidates)!=1:
        raise RuntimeError("无法唯一确定桌面测试程序")
    return candidates.pop()


def run_sample(name, *, ignored=False, **env):
    """Return stdout only after validating that exactly one test passed."""
    args=[str(executable()),name,"--nocapture","--quiet"]
    if ignored:
        args.append("--ignored")
    p=subprocess.run(args,cwd=TAURI,env={**os.environ,**env},capture_output=True,
                     encoding="utf-8",errors="replace",timeout=300)
    if p.returncode or not re.search(r"test result: ok\. 1 passed; 0 failed;",p.stdout):
        raise RuntimeError(f"{name} 未得到唯一通过结果\n"+(p.stdout+p.stderr)[-1800:])
    return p.stdout


def suite(data,output,live,desktop,browser):
    if output is None:
        # Two browser replays produce mandatory reports even when their
        # caller doesn't want to keep them. Do not write into the project.
        with tempfile.TemporaryDirectory(prefix="ctw-rust-checks-") as scratch:
            return suite(data,Path(scratch),live,desktop,browser)
    # Always ask Cargo for the current artifact at the top of a full run.
    os.environ.pop(BIN,None)
    executable.cache_clear()
    binary=executable()
    env={**os.environ,BIN:str(binary),"PYTHONDONTWRITEBYTECODE":"1",
         "CTW_RECIPE_TEST_DATA":str(data),"CTW_EQUIPMENT_ROOT":str(data.parent),
         "CTW_STEAM_READ_BASELINE":str(data.parent)}
    if live:
        env["CTW_PANDORA_LIVE_READ"]="1"
    output.mkdir(parents=True,exist_ok=True)
    failures=[]
    results=[]
    def invoke(name,args,cwd,is_desktop=False):
        print("检查",name,flush=True)
        try:
            done=subprocess.run(args,cwd=cwd,env=env,timeout=300,capture_output=True,
                                encoding="utf-8",errors="replace")
        except subprocess.TimeoutExpired as e:
            def partial(s):
                return s.decode("utf-8",errors="replace") if isinstance(s,bytes) else s or ""
            log=partial(e.stdout)+partial(e.stderr)+"\n超时 "+name
            ok=False
        else:
            log=done.stdout+done.stderr
            ok=done.returncode==0
        count=None
        if is_desktop and ok:
            markers=[s.split("desktop test: ",1)[1] for s in log.splitlines() if "desktop test: " in s]
            try:
                reports=[json.loads(marker) for marker in markers]
                counts=[report.get("checks",report.get("passed")) for report in reports]
                count=sum(value for value in counts if type(value) is int and value>0)
                ok=(bool(reports) and all(report.get("ok") is True for report in reports)
                    and len(counts)==len(reports) and all(type(value) is int and value>0 for value in counts) and
                    "test result: ok. 1 passed; 0 failed;" in log)
            except (json.JSONDecodeError,AttributeError):
                ok=False
            if not ok:
                log+="\n桌面检查缺少唯一、有效的通过结果"
        (output/(name+".log")).write_text(log,encoding="utf-8")
        results.append(dict(name=name,ok=ok,checks=count if ok else None))
        if not ok:
            failures.append(name)
            print(log[-1500:],flush=True)
        else:
            print("通过",count if is_desktop else name,flush=True)
    if desktop:
        for kind in DESKTOP+(LIVE if live else ()):
            name="desktop_"+kind
            invoke(name,[str(binary),"desktop_read_test::"+name,"--exact","--ignored",
                         "--nocapture","--test-threads=1"],TAURI,True)
    if browser:
        for name in BROWSER:
            args=[sys.executable,"-X","utf8",str(APP/"tests"/(name+".py"))]
            if name not in ("test_toolbox_v2","test_release_ui","test_pandora_session"):
                args+=["--output",str(output)]
            invoke(name,args,ROOT)
    total=sum(r["checks"] or 0 for r in results)
    summary=dict(live=live,passed=len(results)-len(failures),failed=len(failures),
                 desktop_checks=total,results=results)
    (output/"rust-checks.json").write_text(json.dumps(summary,ensure_ascii=False,indent=2)+"\n",encoding="utf-8")
    print(f"共 {len(results)} 组，通过 {summary['passed']} 组，桌面检查 {total} 项",flush=True)
    if failures:
        raise SystemExit("未通过 "+"、".join(failures))


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--data",type=Path,required=True,help="已安装游戏的 data 目录")
    p.add_argument("--output",type=Path,help="可选的日志和截图目录")
    p.add_argument("--live",action="store_true",help="增加只读实机测试，需加载存档世界")
    p.add_argument("--suite",choices=("desktop","browser","all"),default="all")
    a=p.parse_args()
    if not a.data.is_dir():
        p.error("找不到游戏的 data 目录")
    suite(a.data.resolve(),a.output.resolve() if a.output else None,a.live,a.suite!="browser",a.suite!="desktop")
