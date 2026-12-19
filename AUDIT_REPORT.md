# AUDIT REPORT — Coruja Task Monitor (Missão 2: Correção dos Defeitos Residuais)

## 1. Base e Publicação (`audit/missao-final-hardening-2`)
- **Base inicial verificada:**
  - Principal: `665d8c1452b3db4525067ac8b6de8be671f966b9` (`audit/missao-final-hardening`)
  - Magpie (`bulldozestore/gng`): `e0f8d30dddb310751cd9aa2ca67348848e87fd5f`
  - App Rummage (`bulldozestore/app-detection`): `a157ab111b20d40f4f2298a28b34cbe7469f7073`
  - Graph Widget (`bulldozestore/graph-widget`): `319bea77cddafeb9070b9c7fce5336b090af9f66`
- **Branch de trabalho:** `audit/missao-final-hardening-2` nos quatro repositórios (sem alterar `main` nem branches anteriores).

## 2. Defeitos Residuais Corrigidos

| Área | Arquivos Alterados | Causa Real | Correção Aplicada |
| --- | --- | --- | --- |
| **Setup root & First Run** | `subprojects/magpie/platform-linux/bin/coruja-magpie-setup-linux`, `resources/ui/first_run_dialog.blp` | `powercap_existed=1` podia ser gravado após falha de backup; backups eram removidos mesmo se `setcap`/`mv` falhassem; diretório de estado não validava symlinks/dono/permissão; caminho de `nethogs` não era persistido; `CAP_DAC_READ_SEARCH` e `CAP_SYS_PTRACE` eram concedidas sem necessidade mínima. | Backup atômico verificado (`cmp -s` + staging `.tmp`) antes de registrar `powercap_existed=1`; remoção de backups somente após sucesso confirmado de `setcap`/`mv`; validação de dono/permissão `0700`/rejeição de symlinks em `$state_dir` e `$udev_dir`; persistência de `nethogs_bin.bak`; redução para `cap_net_admin,cap_net_raw+pe` (sem `CAP_DAC_READ_SEARCH`/`CAP_SYS_PTRACE`); diálogo atualizado. |
| **PID reuse & elevação** | `subprojects/magpie/platform-linux/src/processes/manager.rs`, `platform-linux/src/processes/mod.rs`, `platform-linux/src/lib.rs`, `subprojects/magpie/src/main.rs` | Fallback para `kill(pid)` quando `pidfd_open` falhava; `None` em `starttime` aceito como curinga; `pkexec kill PID` verificava identidade fora do processo privilegiado. | Removido fallback `kill(pid)` (exige `pidfd_open` + `pidfd_send_signal`); `None` em `/proc/<pid>/stat` recusa envio de sinal; caminho elevado executa `pkexec <coruja-magpie-glibc> --signal <sig> --target <pid:starttime>` validando `starttime` e `pidfd_send_signal` dentro do próprio processo privilegiado. |
| **Herança de ícones** | `src/table_view/models.rs` | `update_process()` sombreava `icon` com o ícone do pai e passava esse ícone para `update_processes()` dos filhos; conflito de PID entre apps escolhia o primeiro ID alfabético. | Separado `fallback_icon` de `row_icon`, passando sempre `fallback_icon` para os filhos; PIDs ambíguos em `update_app_icons()` são removidos para fallback genérico com log `g_debug!`. |
| **Migração GSettings** | `src/main.rs` | `migrate_keyfile_at()` retornava imediatamente se `[io/github/bulldozestore/CorujaTaskMonitor]` já existia, ignorando chaves antigas ausentes; escrita não era atômica. | Implementada mesclagem por chave (`merge_ini_group`) preservando valores novos do usuário, comentários e outros grupos, sem duplicatas, com escrita atômica via arquivo temporário + `rename`. Documentado que a migração atua em backend `keyfile` (Flatpak/nativo com `GSETTINGS_BACKEND=keyfile`) e não altera bancos `dconf`. |
| **Ejeção de discos** | `subprojects/magpie/platform-linux/src/disks/manager.rs` | `unmount()` retornava `Err(Vec::new())` em falhas operacionais e `eject()` descartava a falha quando `blockers` estava vazio; `&mp[..mp.len() - 1]` podia dar panic em slice vazio. | Criado `UnmountError::Operational` vs `Busy(Vec<...>)`; `eject()` rastreia `unmount_failed` e falha explicitamente; `decode_mountpoint()` usa `strip_suffix(&[0])` com checagem de vazio. |
| **Lifecycle do spawner** | `src/magpie_client/spawner.rs` | Ignorava falhas de `signal()` e `prctl(PR_SET_PDEATHSIG)` e descartava resultados de `child.kill()`/`child.wait()`. | Falha em `signal()`, `prctl()` ou mudança de `ppid` encerra antes de `spawn()`; resultados de `kill()` e `wait()` são verificados e registrados. |
| **App Rummage** | `subprojects/magpie/platform-linux/crates/app-rummage/src/desktop.rs` | `Ok(None)` suprimia entradas válidas em `NoDisplay=true`, `Type` diferente, `TryExec` ausente ou arquivo incompleto; `walk_desktop_files()` seguia symlinks de diretórios; `TryExec` não checava permissão executável. | `DesktopEntryOutcome::{Entry, HiddenTombstone, Ignore}`: apenas `Hidden=true` gera tombstone; `NoDisplay=true` continua identificando processos em execução; `walk_desktop_files()` ignora symlinks de diretórios e rastreia diretórios canônicos; `TryExec` exige modo executável (`0o111`); suporte a `OnlyShowIn`/`NotShowIn`/`DBusActivatable`. |
| **Botão Apoie o projeto** | `resources/ui/window.blp` | `LinkButton` apontava para `https://corujataskmonitor.pages.dev` (homepage, não destino financeiro). | Substituído por `Button` desativado (`sensitive: false`) mantendo estilo amarelo, ícone separado e traduções (`Apoie o projeto` / `Apoya el proyecto`). |
| **CI** | `.github/workflows/ci.yml` | Faltavam `sh -n`, `shellcheck`, `msgfmt --check`, `appstreamcli`, testes do `magpie` e job de build Flatpak. | Adicionadas todas as verificações estáticas, de tradução/metadados, testes e job `flatpak-build` sem publicação automática. |

## 3. Testes Executados e Resultados

### Testes Automatizados Executados
- `sh -n coruja-magpie-setup-linux` + **11 cenários simulados isolados** (backup concluído, falha `cp`, falha escrita regra, falha `setcap`, falha `getcap`, falha restauração `setcap`, falha `mv`, falha `udevadm`, `nethogs` ausente -> exit 3, estado parcial `powercap_existed=1` sem backup, `state_dir` symlink): **PASSOU (11/11)**
- `cargo test --lib` em `app-rummage` (inclui `desktop.rs` tombstone/NoDisplay/TryExec/symlinks, `exec.rs`, `matching.rs` Brave PWA): **PASSOU (28 passed; 0 failed)**
- `rustc --test` nos testes de migração GSettings (`src/main.rs`): **PASSOU (2 passed; 0 failed)**
- `cargo fmt --all -- --check` (4 repositórios): **PASSOU**
- `msgfmt --check` (`po/pt_BR.po`, `po/es.po`): **PASSOU**
- Build Flatpak consolidado (`flatpak-builder --user --force-clean --disable-rofiles-fuse --ccache build-flatpak flatpak/io.github.bulldozestore.CorujaTaskMonitor.json`, `task-1447`): **PASSOU** (exit code `0`, `22m21s`)
- `glib-compile-schemas --strict --dry-run`: **PASSOU**
- `desktop-file-validate`: **PASSOU**
- `appstreamcli validate --no-net`: **PASSOU** (`pedante: 1`)
- `flatpak build --device=all build-flatpak coruja-magpie-glibc --test`: **PASSOU**
- `flatpak build --device=all build-flatpak coruja-magpie-glibc --signal 15 --target 99999999:1`: **PASSOU** (rejeitou PID inexistente sem sinalizar processos reais)

### Testes Manuais / Visuais Executados
- Execução GUI isolada em `DISPLAY=:0` (`shots_hardening2/01_apps.png`, `02_services.png`, `03_performance.png`, `04_mini.png`): **PASSOU** — confirmados: não herança de ícones de processos em `Apps`, botão `Support the project` visivelmente desabilitado (`sensitive: false`) na janela normal e oculto no Modo Mini (`390×670` ↔ `1081×670`).

### Testes Não Executados e Limitações Restantes
- `cargo test -p magpie-platform-linux --lib` completo no host: **NÃO EXECUTADO** no host porque `libgbm-dev` (`gbm.pc`) não está instalado no sistema host (compilação completa validada dentro do SDK Flatpak). Os testes unitários de `processes/manager.rs` e `disks/manager.rs` foram adicionados ao código-fonte e compilados no build Flatpak, aguardando ambiente com `gbm.pc` (como o job CI `ubuntu-24.04` com `libgbm-dev` ou runner) para execução direta do `cargo test` do `magpie`.
- `shellcheck` no host: **NÃO EXECUTADO** (`shellcheck` não instalado localmente; `sh -n` e os 11 cenários simulados passaram, e `shellcheck` foi incluído no CI).
- OpenRC em runtime e ejeção física de disco removível: **NÃO TESTADOS** no host (Linux Mint systemd, sem hardware removível conectado no teste).
- Migração nativa `dconf`: **NÃO SUPORTADA** intencionalmente (apenas `keyfile` em Flatpak e nativo com `GSETTINGS_BACKEND=keyfile`).
