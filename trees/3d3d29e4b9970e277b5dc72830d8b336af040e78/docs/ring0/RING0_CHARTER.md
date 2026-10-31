# Ring 0 Charter
> Escopo: baseline documental R0.0 do checkout auditado. Evidencia: codigo, feature gates, testes, scripts, logs e commits atuais. Limitacoes e decisoes pendentes sao explicitas neste documento. Atualizar quando a responsabilidade privilegiada, a evidencia ou o contrato referido mudar.

## Objetivo

Definir o papel mínimo do Ring 0 e impedir crescimento acidental do TCB.

## Estado e âmbito

**Partially implemented como contrato documental.** Aplica-se a `veridian-kernel`, não aos serviços Ring 3, bootloader UEFI ou payload Linux.

## Missão

Ring 0 fornece mecanismos mínimos de isolamento, memória, scheduling, IPC, capabilities, interrupções, virtualização privilegiada, isolamento DMA e controlo mínimo da plataforma. O boot atual chama MM, scheduler, syscalls e loader em `kernel/src/main.rs:263-405`.

## Regra de inclusão

Código só entra em Ring 0 se exigir privilégio, aplicar diretamente uma fronteira de segurança, não puder ser delegado com segurança, for mecanismo e não política, tiver invariantes e lifecycle explícitos e possuir teste ou lacuna de teste documentada.

## Regra de exclusão

Drivers completos, filesystems, rede, UI, device models, firmware virtual, gestão do Linux guest, aplicações, agentes e política de hardware específica devem ficar fora do kernel. O estado atual ainda contém emulação de guest, payload Linux, framebuffer, serial e política Navi33; ver `RING0_SCOPE.md`.

## Política pós-1.0

Depois do freeze, alterações Ring 0 limitam-se a segurança, erratas, correções de invariantes, compatibilidade dentro do perfil suportado e major versions deliberadas.

## Limitações, decisões pendentes e atualização

Falta decidir ABI VM/vCPU, ownership de devices e limite entre exits kernel/VMM Ring 3. Atualizar quando uma responsabilidade privilegiada entra ou sai do kernel; rejeitar crescimento sem justificação contra a regra de inclusão.
