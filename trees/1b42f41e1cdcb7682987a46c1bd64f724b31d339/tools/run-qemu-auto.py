import subprocess
import sys
import time

def run_qemu():
    print("Starting QEMU...")
    proc = subprocess.Popen(
        ["powershell", "-ExecutionPolicy", "Bypass", "-File", "tools/run-qemu.ps1", "-Memory", "512"],
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        errors="replace"
    )

    log_lines = []
    start_time = time.time()
    
    try:
        while True:
            line = proc.stdout.readline()
            if line:
                sys.stdout.write(line)
                log_lines.append(line)
                if "Idling..." in line or "[llm_agent] PANIC!" in line or "Zero-Copy Math Success!" in line:
                    print("Found target string. Waiting 2 seconds then stopping QEMU...")
                    time.sleep(2)
                    break
            if time.time() - start_time > 45:
                print("Timeout reached.")
                break
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()

    with open("target/normal_boot.log", "w", encoding="utf-8") as f:
        f.writelines(log_lines)
    print("Done. Saved to target/normal_boot.log")

if __name__ == "__main__":
    run_qemu()
