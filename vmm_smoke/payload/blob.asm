; vmm_smoke/payload/blob.asm — assembly listing for blob.bin (P29-R7).
;
; The blob is DATA, not a driver: hand-assembled 16-bit real-mode code,
; checked in as `blob.bin` — a fixed `[u8; 4096]` the runner maps at GPA 0.
; No assembler dependency; this listing is the human-readable twin.
;
; Guest state at entry (kernel `set_guest_boot_real_mode`): real mode,
; CS base 0, RIP 0, all segments 0-based — the first fetch is GPA 0.
;
; Exit-program sequence (each instruction produces exactly one #VMEXIT
; under the VMM-programmed intercept set):
;
;   CPUID            -> SVM_EXIT_CPUID   -> VmExit::Cpuid
;   OUT  0xE9        -> SVM_EXIT_IOIO    -> VmExit::Io  (port 0xE9, size 1, write)
;   RDMSR 0xC0010114 -> SVM_EXIT_MSR     -> VmExit::Msr (read  of MSR_VM_CR — intercepted)
;   WRMSR 0xC0010114 -> SVM_EXIT_MSR     -> VmExit::Msr (write of MSR_VM_CR — intercepted)
;   mov ax, [0x2000] -> SVM_EXIT_NPF     -> VmExit::Npf (GPA 0x2000 is unmapped)
;   HLT              -> SVM_EXIT_HLT     -> VmExit::Halt
;
; Note: without A-29-1 (`SYS_VCPU_REGS`) the VMM cannot advance guest RIP
; or write back CPUID/IN/RDMSR results, so on real hardware this program
; cannot make forward progress yet — the run arm is code-complete and the
; blob is the parked exit-matrix leg (K-pending). Every byte is shown
; below so the pin test can bind opcode->offset exactly.

        [bits 16]
        [org 0]

start:
        mov   eax, 0                ; 0x00: 66 B8 00 00 00 00 — CPUID leaf 0
        cpuid                       ; 0x06: 0F A2             -> VmExit::Cpuid{leaf:0,subleaf:0}

        mov   edx, 0xE9             ; 0x08: 66 BA E9 00 00 00 — port 0xE9
        mov   al, 'V'               ; 0x0E: B0 56             — 'V' (veridian)
        out   dx, al                ; 0x10: EE                -> VmExit::Io{port:0xE9,size:1,write:true,value:0x56}

        mov   ecx, 0xC0010114       ; 0x11: 66 B9 14 01 01 C0 — MSR_VM_CR (intercepted)
        rdmsr                       ; 0x17: 0F 32             -> VmExit::Msr{index:0xC0010114,write:false}

        mov   eax, 0                ; 0x19: 66 B8 00 00 00 00
        mov   edx, 0                ; 0x1F: 66 BA 00 00 00 00
        wrmsr                       ; 0x25: 0F 30             -> VmExit::Msr{index:0xC0010114,write:true,value:0}

        mov   ax, [0x2000]          ; 0x27: A1 00 20          — DS:0x2000 is unmapped -> VmExit::Npf{gpa:0x2000,Read}
        hlt                         ; 0x2A: F4                -> VmExit::Halt

        ; 0x2B .. 0xFFF: zero padding to the 4 KiB page.
