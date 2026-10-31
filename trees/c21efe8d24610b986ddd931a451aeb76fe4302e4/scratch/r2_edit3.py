P = 'init/src/main.rs'
data = open(P, 'rb').read().decode('utf-8')
data = data.replace('\r\n', '\n')
orig = data

# ---------- 5a. prologue: old esc machine -> shared-table resolution ----------
a_start = data.find("            // Escape-sequence handling runs ahead of everything else.")
a_end_marker = "            match key {\n                b'\\n' | b'\\r' => {"
a_end = data.find(a_end_marker)
assert a_start != -1 and a_end != -1 and a_start < a_end, (a_start, a_end)
a_end += len(a_end_marker)

new_a = """            // Escape-sequence handling runs ahead of everything else,
            // now via the shared machine in shellkeys.rs (esc_feed):
            // CSI/SS3 sequences resolve to editor actions — Up/Down to
            // the history slot, Left/Right and Home/End to the
            // insertion cursor, '3~' to forward-delete — while every
            // other sequence is swallowed whole so a pasted escape
            // can't garbage the line. esc_param is the first CSI param
            // digit (0xFF once a second digit invalidates it). C0
            // bytes mid-sequence pass through as bare controls
            // (ECMA-48); a stray ESC restarts the sequence. The host
            // crate runs this same parse byte-for-byte.
            let mut act = shellkeys::bare_key(key);
            // True when `act` came out of the escape machine rather
            // than the bare-key table: escape actions must NOT reset
            // last_eol — an arrow between '\\r' and '\\n' must not break
            // the complementary-pair swallow or the '\\n' would submit
            // the just-recalled line immediately.
            let mut from_esc = false;
            if esc_state != 0 || key == 0x1B {
                match shellkeys::esc_feed(&mut esc_state, &mut esc_param, key) {
                    shellkeys::EscEvent::Consume => continue,
                    shellkeys::EscEvent::NotEscape => {
                        // Guarded out by `esc_state != 0 || key == 0x1B`
                        // — unreachable; a stray one degrades to a
                        // dropped byte, never a misparse.
                    }
                    shellkeys::EscEvent::Action(a) => {
                        act = a;
                        from_esc = true;
                    }
                    shellkeys::EscEvent::BareCtl(a) => {
                        // C0 executed mid-sequence; the sequence stays
                        // pending in esc_state.
                        act = a;
                    }
                }
            }

            match act {
                shellkeys::ShellEdit::Submit => {"""
data = data[:a_start] + new_a + data[a_end:]

# ---------- 5b. arms: old 0x15.._ arms -> ShellEdit dispatch ----------
b_start = data.find("                0x15 => {")
b_end_marker = """                    shell_insert_byte(
                        shell_shmem,
                        cmd_buf_ptr,
                        &mut cmd_len,
                        &mut cmd_cur,
                        key,
                    );
                }
            }
        }
    }
}
"""
b_end = data.find(b_end_marker)
assert b_start != -1 and b_end != -1 and b_start < b_end, (b_start, b_end)
b_end += len("""                    shell_insert_byte(
                        shell_shmem,
                        cmd_buf_ptr,
                        &mut cmd_len,
                        &mut cmd_cur,
                        key,
                    );
                }
            }""")

new_b = """                shellkeys::ShellEdit::None => {
                    // Unmapped control byte, non-ASCII input, or a
                    // swallowed unknown sequence — silently dropped so
                    // a pasted escape or stray byte can't garbage the
                    // line or inject terminal escapes into the output
                    // mirror. last_eol resets only for bare bytes: an
                    // escape swallow between '\\r' and '\\n' leaves the
                    // complementary-pair dedup armed.
                    if !from_esc {
                        last_eol = 0;
                    }
                }
                _ => {
                    // Every remaining action consumes the byte; the
                    // last_eol rule mirrors None above.
                    if !from_esc {
                        last_eol = 0;
                    }
                    match act {
                        shellkeys::ShellEdit::Insert => {
                            shell_insert_byte(
                                shell_shmem,
                                cmd_buf_ptr,
                                &mut cmd_len,
                                &mut cmd_cur,
                                key,
                            );
                        }
                        shellkeys::ShellEdit::DeleteBack => {
                            // Backspace (0x08): erase the byte BEFORE
                            // the cursor — end of line keeps the BS SP
                            // BS wire erase; mid-line redraws the
                            // shifted tail.
                            shell_backspace(
                                shell_shmem,
                                cmd_buf_ptr,
                                &mut cmd_len,
                                &mut cmd_cur,
                            );
                        }
                        shellkeys::ShellEdit::DeleteAt => {
                            // DEL byte / Ctrl-D / Delete key (CSI 3~):
                            // erase the byte AT the cursor — the
                            // forward-delete half of the pair. No-op at
                            // end of line (no covered cell).
                            shell_delete_at(
                                shell_shmem,
                                cmd_buf_ptr,
                                &mut cmd_len,
                                &mut cmd_cur,
                            );
                        }
                        shellkeys::ShellEdit::TabComplete => {
                            // TAB: complete the name argument of
                            // run/cat/hexdump against the spawn
                            // service's initramfs listing. Unique
                            // prefix only; anything else no-ops.
                            // Completion only appends at end of line —
                            // walk a mid-line cursor there first so the
                            // echoed suffix lands after the tail.
                            shell_cursor_to_end(
                                shell_shmem,
                                cmd_buf_ptr,
                                cmd_len,
                                &mut cmd_cur,
                            );
                            shell_tab_complete(
                                shell_shmem,
                                cmd_buf_ptr,
                                &mut cmd_len,
                            );
                            cmd_cur = cmd_len;
                        }
                        shellkeys::ShellEdit::KillLine => {
                            // Ctrl-U: kill the whole line in place —
                            // same BS SP BS erase per buffered char so
                            // the killed text actually leaves the
                            // screen, not just the buffer. The killed
                            // text is saved to the kill buffer first —
                            // ^Y yanks it back. A mid-line cursor walks
                            // to end first or the head glyphs would
                            // survive the erase.
                            shell_kill_save(
                                kill_buf_ptr,
                                &mut kill_len,
                                cmd_buf_ptr,
                                cmd_len,
                            );
                            shell_cursor_to_end(
                                shell_shmem,
                                cmd_buf_ptr,
                                cmd_len,
                                &mut cmd_cur,
                            );
                            while cmd_len > 0 {
                                cmd_len -= 1;
                                shell_erase_char(shell_shmem);
                            }
                            cmd_cur = 0;
                            hist_active = false;
                        }
                        shellkeys::ShellEdit::KillToEnd => {
                            shell_kill_to_end(
                                shell_shmem,
                                cmd_buf_ptr,
                                &mut cmd_len,
                                &mut cmd_cur,
                                kill_buf_ptr,
                                &mut kill_len,
                            );
                        }
                        shellkeys::ShellEdit::KillWordBack => {
                            shell_kill_word_back(
                                shell_shmem,
                                cmd_buf_ptr,
                                &mut cmd_len,
                                &mut cmd_cur,
                                kill_buf_ptr,
                                &mut kill_len,
                            );
                        }
                        shellkeys::ShellEdit::Yank => {
                            shell_yank(
                                shell_shmem,
                                cmd_buf_ptr,
                                &mut cmd_len,
                                &mut cmd_cur,
                                kill_buf_ptr,
                                kill_len,
                            );
                        }
                        shellkeys::ShellEdit::Redraw => {
                            shell_line_redraw(
                                shell_shmem,
                                cmd_buf_ptr,
                                cmd_len,
                                &mut cmd_cur,
                            );
                        }
                        shellkeys::ShellEdit::CursorHome => {
                            shell_cursor_home(shell_shmem, &mut cmd_cur);
                        }
                        shellkeys::ShellEdit::CursorLeft => {
                            shell_cursor_left(shell_shmem, &mut cmd_cur);
                        }
                        shellkeys::ShellEdit::CursorRight => {
                            shell_cursor_right(
                                shell_shmem,
                                cmd_buf_ptr,
                                cmd_len,
                                &mut cmd_cur,
                            );
                        }
                        shellkeys::ShellEdit::CursorEnd => {
                            shell_cursor_to_end(
                                shell_shmem,
                                cmd_buf_ptr,
                                cmd_len,
                                &mut cmd_cur,
                            );
                        }
                        shellkeys::ShellEdit::HistoryUp => {
                            shell_history_up(
                                shell_shmem,
                                cmd_buf_ptr,
                                &mut cmd_len,
                                &mut cmd_cur,
                                hist_buf_ptr,
                                hist_len,
                                &mut hist_active,
                            );
                        }
                        shellkeys::ShellEdit::HistoryDown => {
                            shell_history_down(
                                shell_shmem,
                                cmd_buf_ptr,
                                &mut cmd_len,
                                &mut cmd_cur,
                                &mut hist_active,
                            );
                        }
                        shellkeys::ShellEdit::Cancel => {
                            // Table-level marker: the 0x03 preempt
                            // ahead of the escape machine catches real
                            // Ctrl-C, so this arm is defense in depth —
                            // if a Cancel ever lands here it behaves
                            // exactly like the preempt.
                            esc_state = 0;
                            shell_cursor_to_end(
                                shell_shmem,
                                cmd_buf_ptr,
                                cmd_len,
                                &mut cmd_cur,
                            );
                            cmd_len = 0;
                            cmd_cur = 0;
                            hist_active = false;
                            shell_write_str(
                                shell_shmem,
                                &raw const *b"^C\\r\\n" as *const u8,
                                4,
                            );
                            shell_write_str(
                                shell_shmem,
                                &raw const *b"veridian> " as *const u8,
                                10,
                            );
                        }
                        _ => {
                            // Submit/None are the outer arms; nothing
                            // else reaches here.
                        }
                    }
                }
            }"""
data = data[:b_start] + new_b + data[b_end:]

open(P, 'wb').write(data.replace('\n', '\r\n').encode('utf-8'))
print("step 5 ok, changed:", data != orig)
