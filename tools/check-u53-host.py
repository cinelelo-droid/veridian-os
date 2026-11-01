#!/usr/bin/env python3
"""Execute the actual metadata, provisioning, video-mode, renderer and keyboard code.

Device registers, capability syscalls and mapped handoff pages are H hooks.
No native rendering, IRQ or capability claim is credited by this host gate.
"""
import argparse
import hashlib
import importlib
import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]
item = importlib.import_module("check-u41-host").item
INPUTS = ['console/src/'+n+'.rs' for n in ['vector','compositor','shadow','vibrancy','motion','mission','aqua','file_index','saved_file_search','file_inventory','file_discovery','file_discovery_view','view_arrangement','arrangement_history','layout_exchange','arrangement_suite','arrangement_view','process_compare','process_journal','process_report','process_suite','process_suite_view','block_edit','delimiter_scan','note_marks','editing_suite','editing_view','terminal_memory','terminal_reader','terminal_suite','terminal_suite_view','desktop_style','style_exchange','personalization','personalization_view','recent_documents','file_jobs','file_workflows','file_workflows_view']] + ['console/src/'+n+'.rs' for n in ['wide_math','desktop_navigation','desktop_links','desktop_portal','desktop_portal_view','notice_centre']] + ['console/src/command_index.rs', 'console/src/desktop_hub.rs', 'console/src/desktop_hub_view.rs', 'console/src/context_help.rs'] + ['console/src/report_text.rs', 'console/src/graph_data.rs', 'console/src/pattern_query.rs', 'console/src/template_fill.rs', 'console/src/table_report.rs', 'console/src/document_metrics.rs', 'console/src/workflow_suite.rs', 'console/src/workflow_view.rs'] + ['console/src/pixel_studio.rs', 'console/src/contact_book.rs', 'console/src/worksheet.rs', 'console/src/text_pipeline.rs', 'console/src/data_digest.rs', 'console/src/creative_suite.rs', 'console/src/creative_view.rs'] + ['console/src/calendar.rs', 'console/src/snippets.rs', 'console/src/data_codec.rs', 'console/src/finance.rs', 'console/src/layout_library.rs', 'console/src/essentials.rs', 'console/src/essentials_view.rs'] + ['console/src/input_field.rs', 'console/src/note_guard.rs', 'console/src/task_board.rs', 'console/src/json_tree.rs', 'console/src/note_merge.rs', 'console/src/notebook_replace.rs', 'console/src/desktop_preset.rs', 'console/src/productivity.rs', 'console/src/productivity_view.rs'] + ['console/src/desktop_suite_view.rs'] + ['console/src/recovery.rs', 'console/src/visual_profiles.rs', 'console/src/csv_table.rs', 'console/src/file_compare.rs', 'console/src/desktop_suite.rs'] + ['console/src/clipboard.rs', 'console/src/text_batch.rs', 'console/src/notebook_query.rs', 'console/src/markup.rs', 'console/src/preview_tools.rs', 'console/src/integer_expr.rs', 'console/src/units.rs', 'console/src/workbench.rs'] + ["console/src/compact_text.rs","console/src/outline.rs","console/src/file_history.rs","console/src/console_log.rs","console/src/calculator.rs", "console/src/appearance.rs", "console/src/transcript.rs", "console/src/text_tools.rs", "console/src/file_places.rs", "console/src/file_read.rs", "Cargo.toml", "shared/src/boot_info.rs", "shared/src/ddenv.rs", "shared/src/inventory.rs",
          "shared/src/slot_layout.rs", "shared/src/syscall_abi.rs", "shared/src/spawn_contract.rs", "init/src/runtime.rs",
          "init/src/console_graphics.rs", "init/src/loader/claim_span.rs", "console/src/graphics.rs",
          "console/src/desktop.rs", "console/src/keyboard.rs", "console/src/main.rs",
          "kernel/src/font8x16.raw", "console/src/canvas.rs", "console/src/fonts.rs",
          "console/assets/ui-sans.bin", "console/assets/terminal-mono.bin",
          "console/src/terminal_search.rs", "console/src/text_navigation.rs", "console/src/file_inspect.rs", "console/src/accessibility.rs", "console/src/scrollback.rs", "console/src/text_replace.rs", "console/src/file_copy.rs", "console/src/pointer_events.rs", "console/src/pointer_capture.rs", "console/src/scrollbar.rs", "console/src/damage.rs", "console/src/repaint.rs", "console/src/activity.rs", "console/src/session.rs", "console/src/session_view.rs",
          "console/src/actions.rs", "console/src/layout.rs", "console/src/theme.rs", "console/src/components.rs",
          "console/src/mouse.rs", "console/src/pointer.rs",
          "console/src/files.rs", "console/src/file_exchange.rs", "console/src/desktop_events.rs",
          "console/src/file_preview.rs", "console/src/exchange.rs", "console/src/controls.rs", "console/src/monitor.rs",
          "console/src/preferences.rs", "console/src/help.rs", "console/src/workspace.rs", "userland_rt/src/process_snapshot.rs", "userland_rt/src/streams.rs", "shared/src/d3_contract.rs", "shared/src/console_contract.rs",
          "console/src/input_lease.rs", "console/src/launcher.rs", "console/src/ui_focus.rs", "console/src/edit_history.rs", "console/src/text_search.rs", "console/src/provider.rs", "console/src/buffer.rs", "console/src/document.rs", "console/src/document_ops.rs", "console/src/notebook.rs", "console/src/notes.rs", "console/src/dialogs.rs",
          "userland_rt/src/writer.rs", "userland_rt/src/removal.rs",
          "kernel/tests/r01a-host/fixtures/u53_graphics.rs.in",
          "tools/check-u53-host.py"]


def main(extra_fixture=None, extra_inputs=(), rustc_args=()):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output-dir", required=True)
    parser.add_argument("--test-filter", help="optional development filter; omit for delivery verification")
    args = parser.parse_args()
    out = Path(args.output_dir).resolve()
    out.mkdir(parents=True, exist_ok=True)
    source = "extern crate self as veridian_shared;\nextern crate self as libveridian;\nextern crate self as userland_rt;\n"
    source += "#[allow(dead_code)] const CONSOLE_REPO_ROOT:&str=" + json.dumps(str(ROOT)) + ";\n"
    for module in ["boot_info", "ddenv", "inventory", "slot_layout", "syscall_abi", "spawn_contract", "d3_contract", "console_contract"]:
        source += f'#[path={json.dumps(str(ROOT / "shared/src" / (module + ".rs")))}] pub mod {module};\n'
    for name in ["streams", "process_snapshot", "writer", "removal"]:
        source += f'#[path={json.dumps(str(ROOT / "userland_rt/src" / (name + ".rs")))}] pub mod {name};\n'
    fixture = (ROOT / INPUTS[-2]).read_text()
    prefix, desktop_tests, tests = fixture.split("// SECTION_BOUNDARY\n")
    source += prefix
    for name in ['vector','compositor','shadow','vibrancy','motion','mission','aqua','file_index','saved_file_search','file_inventory','file_discovery','file_discovery_view','view_arrangement','arrangement_history','layout_exchange','arrangement_suite','arrangement_view','process_compare','process_journal','process_report','process_suite','process_suite_view','block_edit','delimiter_scan','note_marks','editing_suite','editing_view','terminal_memory','terminal_reader','terminal_suite','terminal_suite_view','desktop_style','style_exchange','personalization','personalization_view','recent_documents','file_jobs','file_workflows','file_workflows_view'] + ['wide_math','desktop_navigation','desktop_links','desktop_portal','desktop_portal_view','notice_centre'] + ['command_index', 'desktop_hub', 'desktop_hub_view', 'context_help'] + ['report_text', 'graph_data', 'pattern_query', 'template_fill', 'table_report', 'document_metrics', 'workflow_suite', 'workflow_view'] + ['pixel_studio', 'contact_book', 'worksheet', 'text_pipeline', 'data_digest', 'creative_suite', 'creative_view'] + ['calendar', 'snippets', 'data_codec', 'finance', 'layout_library', 'essentials', 'essentials_view'] + ['input_field', 'note_guard', 'task_board', 'json_tree', 'note_merge', 'notebook_replace', 'desktop_preset', 'productivity', 'productivity_view'] + ['desktop_suite_view', 'recovery', 'visual_profiles', 'csv_table', 'file_compare', 'desktop_suite'] + ['clipboard', 'text_batch', 'notebook_query', 'markup', 'preview_tools', 'integer_expr', 'units', 'workbench'] + ["compact_text", "outline", "file_history", "console_log", "calculator", "appearance", "transcript", "text_tools", "file_places", "terminal_search", "text_navigation", "file_inspect", "accessibility", "scrollback", "text_replace", "file_copy", "pointer_events", "pointer_capture", "scrollbar", "damage", "repaint", "notebook", "activity", "session", "session_view", "input_lease", "launcher", "ui_focus", "edit_history", "text_search", "provider", "buffer", "document", "document_ops", "notes", "dialogs", "fonts", "ttf", "text_raster", "text", "icon_raster", "icons", "app_icons", "canvas", "actions", "layout", "theme", "components", "keyboard", "mouse", "pointer", "files", "file_preview", "file_exchange", "desktop_events", "exchange", "controls", "monitor", "preferences", "help", "workspace", "graphics"]:
        source += f'#[path={json.dumps(str(ROOT / "console/src" / (name + ".rs")))}] mod {name};\n'
    desktop = (ROOT / "console/src/desktop.rs").read_text().replace("//!", "//")
    desktop = desktop.replace('include_bytes!("../../kernel/src/font8x16.raw")',
                              f'include_bytes!({json.dumps(str(ROOT / "kernel/src/font8x16.raw"))})')
    source += "mod desktop {\n" + desktop + "\n" + desktop_tests + "\n}\n"
    source += f'mod loader {{\n#[path={json.dumps(str(ROOT / "init/src/loader/claim_span.rs"))}] pub mod claim_span;\n'
    source += "pub struct DriverDomainSpec { pub requests: &'static [u8], pub cnode_slot:u64, pub anchor_base:u64, pub untyped_source:u64, pub claim_span:crate::slot_layout::SlotSpan, pub service:Option<()>, pub reserved_slot:Option<u64> }\n}\n"
    runtime = (ROOT / "init/src/runtime.rs").read_text()
    source += "mod runtime {\nuse crate::syscalls::syscall;\nuse crate::syscall_abi::*;\n"
    for name in ["print", "cnode_mint", "retype_frame_4k_from_into", "frame_map", "frame_unmap", "vspace_map_frame"]:
        source += item(runtime, "pub(crate) fn " + name + "(") + "\n"
    source += "}\n"
    source += f'#[path={json.dumps(str(ROOT / "init/src/console_graphics.rs"))}] mod console_graphics;\n'
    console = (ROOT / "console/src/main.rs").read_text()
    source += "mod ring { use super::*; const RX_CAP:usize=256; static mut RX_BUF:[u8;RX_CAP]=[0;RX_CAP]; static RX_HEAD:AtomicUsize=AtomicUsize::new(0); static RX_TAIL:AtomicUsize=AtomicUsize::new(0);\n"
    for name in ["rx_push_batch", "rx_pop"]:
        source += item(console, "fn " + name + "(") + "\n"
    source += item(console, "pub(crate) fn terminal_available(").replace("pub(crate) fn terminal_available(","pub fn space(")+"\n"
    source += "static TOOLBAR_ACTION:core::sync::atomic::AtomicU8=core::sync::atomic::AtomicU8::new(0);fn rx_echo(_:u8){}\n"
    source += item(console,"pub(crate) fn terminal_stage(").replace("pub(crate) fn terminal_stage(","pub fn terminal_stage(")+"\n"
    source += "pub fn reset() {RX_HEAD.store(0,Ordering::Relaxed);RX_TAIL.store(0,Ordering::Relaxed);unsafe{RX_BUF=[0;RX_CAP]}}\n"
    source += "pub fn packet(bytes:&[u8])->bool {rx_push_batch(bytes)} pub fn pop()->Option<u8>{rx_pop()}\n}\n"
    source += "pub fn terminal_stage(b:&[u8])->bool{ring::terminal_stage(b)}\n"
    source += "static INPUT_DRAIN:core::sync::atomic::AtomicBool=core::sync::atomic::AtomicBool::new(false);\n"+item(console, "pub(crate) fn lease_input(")+"\n"
    source += "pub fn terminal_available()->bool{ring::space()} pub fn terminal_input(b:u8)->bool{ring::packet(&[b])}\n"
    source += tests
    if extra_fixture is not None:
        fixtures = [extra_fixture] if isinstance(extra_fixture, str) else extra_fixture
        for extra in fixtures:
            source += (ROOT / extra).read_text()
    driver = out / "graphics.rs"
    driver.write_text(source)
    (out / "source-sha256.json").write_text(json.dumps({p: hashlib.sha256((ROOT / p).read_bytes()).hexdigest()
                                                       for p in INPUTS + list(extra_inputs)}, indent=2) + "\n")
    subprocess.run(["rustc", "--edition=2024", "--test", *rustc_args, str(driver), "-o", str(out / "graphics-tests")], check=True)
    subprocess.run([str(out / "graphics-tests")] + ([args.test_filter] if args.test_filter else []) + ["--test-threads=1"], check=True)


if __name__ == "__main__":
    main()
