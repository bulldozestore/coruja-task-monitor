# AUDIT REPORT — Coruja Task Monitor

## 1. Commit e Branch Auditados (Hardening Final)
- **Repositório principal:** `https://github.com/bulldozestore/coruja-task-monitor`
- **Commit base:** `5dede09a3c6e9623af067c58c2477d5cd31c872e` (`audit/missao-final-review`)
- **Nova branch de auditoria:** `audit/missao-final-hardening`
- **Submódulos (todos em `audit/missao-final-hardening`):**
  - `subprojects/graph-widget` (`https://github.com/bulldozestore/graph-widget.git`, base `319bea77cddafeb9070b9c7fce5336b090af9f66`, antes ausente no remoto e agora publicado em `audit/missao-final-hardening`)
  - `subprojects/magpie` (`https://github.com/bulldozestore/gng.git`, base `46713db526ab73441758c4fbc34608bc2fde9f93`)
  - `subprojects/magpie/platform-linux/crates/app-rummage` (`https://github.com/bulldozestore/app-detection.git`, base `b4116d4cbc160430700f8c18516b5b99e4ae63ad`, cuja branch remota real anterior era `audit/missao-03-review`)

## 2. Arquitetura Encontrada
- **Frontend UI:** Rust + GTK4 + Libadwaita + Blueprint (`.blp`), com `Adw.ApplicationWindow` (`MissionCenterWindow`), barra lateral esquerda fixa (`PerformancePage` + `SummaryGraph` + `Graph | Bar`), e `Adw.ViewStack` com `Performance`, `Apps` (`AppsPage` + `TableView`) e `Services` (`ServicesPage` + `TableView`).
- **Coleta e Backend:** Daemon `coruja-magpie-glibc` (`subprojects/magpie`) executado no host via `coruja-spawner` (`flatpak-spawn --host`) quando rodando em Flatpak, comunicando-se via IPC NNG + Protobuf com `MagpieClient` (`src/magpie_client/`).

## 3. Módulos Examinados
- Principal: `src/main.rs`, `src/application.rs`, `src/window.rs`, `src/first_run_dialog.rs`, `src/apps_page/`, `src/services_page/`, `src/performance_page/`, `src/table_view/`, `src/widgets/`, `src/magpie_client/`
- Submódulos: `subprojects/magpie/` (`platform-linux/bin/coruja-magpie-setup-linux`, `platform-linux/src/setup_script.rs`, `disks/manager.rs`, `processes/manager.rs`, `services/openrc/`, `services/systemd/manager.rs`, `apps.rs`), `app-rummage/src/` (`desktop.rs`, `cgroup.rs`, `matching.rs`, `exec.rs`), `subprojects/graph-widget/`
- Empacotamento/Metadados/CI: `flatpak/io.github.bulldozestore.CorujaTaskMonitor.json`, `data/`, `resources/`, `po/`, `BUILD.md`, `.github/workflows/ci.yml`

## 4. Problemas Encontrados, Gravidade, Causa e Correções Realizadas

| Gravidade | Arquivo / Função | Causa Técnica | Correção Realizada |
| --- | --- | --- | --- |
| **Crítica** | `subprojects/magpie/platform-linux/bin/coruja-magpie-setup-linux`, `resources/ui/first_run_dialog.blp` | Script root sobrescrevia `/etc/udev/rules.d/99-powercap.rules`, removia todas as capabilities de `nethogs` na reversão, não recarregava `udevadm`, não avisava sobre `sensors-detect` e continha link upstream no diálogo. | Reescrito com arquivo exclusivo `99-coruja-powercap.rules`, backup/restauração de capabilities e regras udev via `$CORUJA_STATE_DIR` / `$CORUJA_UDEV_DIR`, recarga/trigger `udevadm`, tratamento de ausência de `getcap`/`setcap`/`udevadm`, aviso transparente na UI e remoção do botão `Open Wiki`. |
| **Crítica** | `subprojects/magpie/platform-linux/src/services/openrc/mod.rs` e `service.rs` | `std::mem::transmute(state & 0xFF)` causava UB em flags superiores (`Started=0x0002`, `Failed=0x0200`, `Crashed=0x1000`); `continue` em `rc_services_in_runlevel()` nulo causava loop infinito sem avançar `current_rl`. | Substituído `transmute` por helpers bit-mask (`State::is_started`, `State::is_failed`), corrigido avanço de `current_rl` antes de `continue` e adicionados testes unitários para flags combinadas/desconhecidas. |
| **Alta** | `subprojects/magpie/platform-linux/src/disks/manager.rs` (`eject`, `unmount`) | Retornava `Ok(())` em ausência de UDisks2, `object()`, `block()`, `drive_for_block()`, `glob()` e erros reais de D-Bus/mount points. | Todos os caminhos de falha agora retornam `Err(...)` (preservando `InterfaceNotFound` em `unmount` quando já desmontado). |
| **Alta** | `src/table_view/models.rs` (`update_app_icons`, `update_service`) | `propagate_app_icons()` propagava ícones de apps para outros processos; iteração sobre `HashMap` tornava o dono do PID não determinístico; `update_service()` não limpava stats quando PID sumia de `process_map`. | Removida propagação indiscriminada, ordenada a lista de apps por `app.id` com `g_debug!` em conflito, e chamado `set_empty_stats(&row_model)` na ausência de PID. |
| **Alta** | `app-rummage/src/{exec,desktop,matching}.rs` | `split_whitespace()` quebrava `--profile-directory="Profile 1"`; `desktop.rs` não caminhava subdiretórios nem honrava `Hidden=true` em override; `matching.rs` pulava desambiguação quando `bucket.len() == 1` e faltava `"brave-browser"`. | Implementado `split_desktop_exec` com aspas/escapes, varredura recursiva XDG com `suppressed_ids`, verificação de `TryExec=`, adição de `"brave-browser"` e desambiguação para PWAs + 28 testes unitários. |
| **Alta** | `subprojects/magpie/platform-linux/src/processes/manager.rs` | `kill(pid)` / `pkexec kill` sem verificação contra reutilização de PID (`pid_reuse`). | Adicionado `read_proc_starttime()` (campo 22 de `/proc/<pid>/stat`) e `send_signal_pidfd_or_kill()` (`SYS_pidfd_open` + `SYS_pidfd_send_signal` + rechecagem antes de `pkexec kill`). |
| **Média** | `subprojects/magpie/platform-linux/src/services/systemd/manager.rs`, `src/table_view/service_details_dialog.rs` | `user_manager()` abria journal do sistema sem `SD_JOURNAL_CURRENT_USER` nem `_SYSTEMD_USER_UNIT=`; falha ao alternar serviço não revertia `switch_enabled`. | Adicionado `is_user: bool` ao manager systemd para journal de usuário e reversão de `switch_enabled` em erro no diálogo. |
| **Média** | `src/main.rs` (`migrate_keyfile_at`) | Faltava migração segura de configurações antigas (`[io/missioncenter/MissionCenter]`) para `[io/github/bulldozestore/CorujaTaskMonitor]`. | Implementada migração idempotente por grupo INI preservando chaves existentes em ambientes Flatpak e nativo. |
| **Média** | `src/magpie_client/spawner.rs` | Ignorava retorno de `signal()`/`prctl()`, tinha janela de race em `getppid()` e não fazia `wait()` após `kill()`. | Verificação explícita de erros, checagem de `getppid() != initial_ppid` e `child.wait()` após `kill()`. |
| **Baixa** | `resources/ui/window.blp`, `po/pt_BR.po`, `po/es.po`, `BUILD.md`, `.github/workflows/ci.yml` | Botão Support com emoji hard-coded; duplicata em `pt_BR.po`; documentação e CI desatualizados. | Botão Support internacionalizado (`Support the project`), duplicata removida em `pt_BR.po`, `BUILD.md` atualizado e workflow CI adicionado. |

## 5. Testes Executados e Resultados Reais
- `cargo fmt --all -- --check` (4 repositórios): **PASSOU**
- `cargo test --lib` em `app-rummage`: **PASSOU** (28 passed, 0 failed)
- Simulação isolada de `coruja-magpie-setup-linux` (setup + `--revert` com diretórios e binários simulados): **PASSOU** (exit code `0`, restaurou `cap_net_raw=ep`, `# preexisting rule` e executou `udevadm`)
- `msgfmt --check` em `po/pt_BR.po` e `po/es.po`: **PASSOU**
- Build Flatpak consolidado (`flatpak-builder --user --force-clean --disable-rofiles-fuse --ccache build-flatpak flatpak/io.github.bulldozestore.CorujaTaskMonitor.json`): **PASSOU** (código `0`, duração `19m52s`)
- `glib-compile-schemas --strict --dry-run`: **PASSOU**
- `desktop-file-validate`: **PASSOU**
- `appstreamcli validate --no-net`: **PASSOU** (`pedante: 1`)
- `flatpak build --device=all build-flatpak coruja-magpie-glibc --test`: **PASSOU**
- Execução GUI isolada em `DISPLAY=:0` (`01_apps.png`, `02_services.png`, `03_performance.png`, `04_mini.png`) + migração GSettings (`keyfile`): **PASSOU** (Apps, Services, Performance, Modo Mini `390×670` ↔ `1081×670`, migração `[io/missioncenter/MissionCenter]` → `[io/github/bulldozestore/CorujaTaskMonitor]` confirmada).

## 6. Limitações Conhecidas e Itens Não Testados
- **OpenRC em runtime:** Não executado no host Linux Mint (systemd), pois `librc.so.1` não está presente no ambiente; compilação e lógica de flags validadas por revisão e testes unitários no código.
- **Ejeção física de disco (`eject_disk`):** Não testado em hardware removível físico; validado por inspeção dos retornos de erro.
- **Ícones SVG no `flatpak run` instalado:** Não executado via `flatpak install` global para preservar o ambiente do usuário; testado via `flatpak build` isolado com `--filesystem=/run/host/share:ro`.
- **Multi-distro / Wayland:** Testado apenas no Linux Mint 22.3 Cinnamon (X11).
- **`cargo test` / `cargo clippy` completo de `magpie-platform-linux` no host:** Depende de `upower-zbus` (git dep) e crates vendored dentro do sandbox Flatpak.
