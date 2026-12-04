//! The SYS_CALL reply-clobber contract, swept tree-wide instead of
//! carrier-by-carrier.
//!
//! Background: `SYS_CALL` may overwrite RDI/RSI on delivery, so a
//! wrapper that declares either as `in(...)` lets LLVM cache a stale
//! caller value across the syscall. aeb16f170 fixed
//! `libveridian::syscalls::ipc_call`; 6498afb8b and 3ccab05b9 fixed the
//! rest of what the lane inventory could see — which is why
//! `ipc_copyout::call_ep` survived: the crate is an evidence component,
//! not a `manifest/userland.toml` member, so a manifest-scoped sweep
//! could never name it.
//!
//! This pin scans every production directory for `asm!` blocks that
//! issue `SYS_CALL` and requires `inout("rdi")` / `inout("rsi")` in each
//! one. A new CALL wrapper anywhere in the tree fails here, whether or
//! not it is a manifest member.

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    /// Production trees that may carry a CALL wrapper. `kernel/tests`
    /// is deliberately absent: those files embed `asm!` snippets inside
    /// string literals as fixture data.
    const ROOTS: &[&str] = &[
        "pm/src",
        "shell/src",
        "libveridian/src",
        "userland_rt/src",
        "init/src",
        "bootcheck/src",
        "vfs_server/src",
        "tmpfs/src",
        "console/src",
        "registry/src",
        "assistant/src",
        "ipc_copyout/src",
        "ipc_timeout/src",
        "roottask/src",
        "roottask_exit/src",
        "provider_svc/src",
        "crates",
        "user",
    ];

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../..")
            .canonicalize()
            .expect("repo root")
    }

    fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                rs_files(&p, out);
            } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                out.push(p);
            }
        }
    }

    /// Every `asm!` argument list in `src`, brace/quote aware — the
    /// r40_3 `call_body` shape, applied to the whole file.
    fn asm_blocks(src: &str) -> Vec<String> {
        let mut blocks = Vec::new();
        let bytes = src.as_bytes();
        let mut from = 0usize;
        while let Some(pos) = src[from..].find("asm!(") {
            let start = from + pos + "asm!(".len();
            let mut depth = 1i32;
            let mut quoted = false;
            let mut escaped = false;
            let mut i = start;
            while i < bytes.len() {
                let c = bytes[i] as char;
                if quoted {
                    if escaped {
                        escaped = false;
                    } else if c == '\\' {
                        escaped = true;
                    } else if c == '"' {
                        quoted = false;
                    }
                } else {
                    match c {
                        '"' => quoted = true,
                        '(' => depth += 1,
                        ')' => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                i += 1;
            }
            blocks.push(src[start..i.min(bytes.len())].to_string());
            from = i.min(bytes.len());
        }
        blocks
    }

    fn is_call_block(block: &str) -> bool {
        block.contains("SYS_CALL") || block.contains("33u64")
    }

    #[test]
    fn every_sys_call_wrapper_declares_rdi_rsi_clobbers() {
        let root = repo_root();
        let mut files = Vec::new();
        for r in ROOTS {
            rs_files(&root.join(r), &mut files);
        }
        assert!(files.len() > 50, "source walk found no files");

        let mut wrappers = 0usize;
        let mut offenders = Vec::new();
        for f in &files {
            let Ok(src) = std::fs::read_to_string(f) else {
                continue;
            };
            if !src.contains("SYS_CALL") && !src.contains("33u64") {
                continue;
            }
            for block in asm_blocks(&src) {
                if !is_call_block(&block) {
                    continue;
                }
                wrappers += 1;
                let rel = f.strip_prefix(&root).unwrap_or(f).display().to_string();
                for reg in ["rdi", "rsi"] {
                    let input_only = format!("in(\"{reg}\")");
                    let declared = format!("inout(\"{reg}\")");
                    if block.contains(&input_only) && !block.contains(&declared) {
                        offenders.push(format!("{rel}: {input_only}"));
                    }
                }
            }
        }

        // Floor: the inventory the closed finding names (libveridian,
        // userland_rt, vfs_server, virtio-blk, bootcheck x2, init,
        // pm x2, ipc_copyout) — a scanner regression must not silently
        // turn this pin green.
        assert!(
            wrappers >= 10,
            "found only {wrappers} SYS_CALL asm blocks — scanner regressed"
        );
        assert!(
            offenders.is_empty(),
            "SYS_CALL wrappers with input-only RDI/RSI (reply-clobber class): {offenders:#?}"
        );
    }

    /// The specific carrier this lane closed, named so the fix cannot
    /// be reverted by a later rewrite of the evidence component.
    #[test]
    fn ipc_copyout_call_ep_is_the_declared_shape() {
        let src = std::fs::read_to_string(repo_root().join("ipc_copyout/src/main.rs"))
            .expect("ipc_copyout/src/main.rs");
        let start = src.find("fn call_ep(").expect("call_ep gone");
        let block = asm_blocks(&src[start..])
            .into_iter()
            .next()
            .expect("call_ep has no asm block");
        for needle in [
            "inlateout(\"rax\") SYS_CALL => ret,",
            "inout(\"rdi\") ep => _,",
            "inout(\"rsi\") word0 => _,",
            "out(\"rcx\") _,",
            "out(\"r11\") _,",
        ] {
            assert!(block.contains(needle), "call_ep missing `{needle}`");
        }
        assert!(!block.contains("in(\"rdi\")"));
        assert!(!block.contains("in(\"rsi\")"));
    }
}
