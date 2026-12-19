# AUDIT REPORT — Coruja Task Monitor

## 1. Commit e Branch Auditados
- **Repositório:** `https://github.com/bulldozestore/coruja-task-monitor`
- **Branch base auditada:** `coruja/missao-03-estabilidade` (commit `5d4af22`, 14 commits à frente de `main`)
- **Branch de revisão criada:** `audit/missao-final-review`
- **Submódulos:**
  - `subprojects/graph-widget` (`319bea7`, branch `coruja/missao-04-finalizacao`)
  - `subprojects/magpie` (fork `bulldozestore/gng`, branch `audit/missao-final-review` com correções em `apps.rs` e `disks/manager.rs`)
  - `subprojects/magpie/platform-linux/crates/app-rummage` (`b4116d4`, branch `coruja/missao-03-estabilidade`)

## 2. Arquitetura Encontrada
- **Frontend UI:** Rust + GTK4 + Libadwaita + Blueprint (`.blp`), com `Adw.ApplicationWindow` (`MissionCenterWindow`), barra lateral esquerda fixa (`PerformancePage` + `SummaryGraph` + `Graph | Bar`), e `Adw.ViewStack` com `Performance`, `Apps` (`AppsPage` + `TableView`) e `Services` (`ServicesPage` + `TableView`).
- **Coleta e Backend:** Daemon `coruja-magpie-glibc` (`subprojects/magpie`) executado no host via `coruja-spawner` (`flatpak-spawn --host`) quando rodando em Flatpak, comunicando-se via IPC NNG + Protobuf com `MagpieClient` (`src/magpie_client/`).

## 3. Módulos Examinados
- Principal: `src/main.rs`, `src/application.rs`, `src/window.rs`, `src/apps_page/`, `src/services_page/`, `src/performance_page/`, `src/table_view/`, `src/widgets/`, `src/magpie_client/`
- Submódulos: `subprojects/magpie/` (`platform-linux/src/apps.rs`, `disks/manager.rs`, `processes/`, `services/`), `app-rummage/src/` (`desktop.rs`, `cgroup.rs`, `matching.rs`, `exec.rs`), `subprojects/graph-widget/`
- Empacotamento/Metadados: `flatpak/io.github.bulldozestore.CorujaTaskMonitor.json`, `data/`, `resources/`, `po/`, `README.md`

## 4. Problemas Encontrados, Gravidade, Causa e Correções Realizadas

| Gravidade | Arquivo / Função | Causa Técnica | Correção Realizada |
| --- | --- | --- | --- |
| **Crítica** | `src/magpie_client/mod.rs` (`Drop for MagpieClient`, `gather_and_proxy`) | `Drop::drop` chamava `refresh_thread.join()` antes de fechar `self.sender`, podendo causar deadlock se `gather_and_proxy` estivesse bloqueado em `rx.recv()`. | `Drop` agora substitui `self.sender` antes de `join()`, desbloqueando `rx.recv()` imediatamente. |
| **Alta** | `src/magpie_client/mod.rs`, `src/magpie_client/client.rs`, `magpie/.../disks/manager.rs` (`eject_disk`, `fallback`) | Falhas de UDisks2, timeout IPC ou respostas inesperadas retornavam `Ok(())` silenciosamente (falso sucesso). | `Client::eject_disk`, `MagpieClient::eject_disk` e `DisksManager::eject` agora retornam `Err(ErrorEjectFailed / DisksResponseErrorEjectFailed)` em falhas. |
| **Alta** | `src/table_view/settings.rs` (`is_tree_view`), `src/table_view/columns/name.rs` | `is_tree_view()` retornava `false` fixo, tornando a preferência `apps-services-tree-view` contraditória e sem efeito. | `is_tree_view()` passou a ler `TREE_VIEW` (sincronizado com GSettings) e `name.rs` atualiza `TreeExpander` dinamicamente no `bind`. |
| **Alta** | `src/table_view/columns/name_cell.rs` (`NameCell::unbind`) | `unbind()` não limpava `self.icon`, `self.name`, `background_icon`, classes CSS nem margens ao reciclar células. | Adicionada limpeza completa (`self.icon.clear()`, `self.name.set_label("")`, reset de margens e classe `"heading"`). |
| **Média** | `src/apps_page/mod.rs`, `src/services_page/mod.rs` (`update_readings`) | `network_usage_column` e `swap_column` eram ocultadas permanentemente em erro transitório ou `swap_total == 0` sem restauração. | Visibilidade agora reflete dinamicamente `readings.network_stats_error.is_none()` e `readings.mem_info.swap_total > 0`. |
| **Média** | `src/table_view/models.rs` (`find_stoppable_process`) | Para sandboxes `bwrap` com múltiplos filhos diretos, retornava apenas o primeiro filho parável. | Substituído por `collect_stoppable_processes` coletando todos os descendentes não-`bwrap`. |
| **Média** | `src/magpie_client/client.rs`, `src/magpie_client/spawner.rs` | `cmd_flatpak_host!` usava `sh -c` sem escape em `flatpak_app_path`; `spawner.rs` usava `.unwrap()` em `spawn`, `status.code()` e `kill()`. | `client.rs` passa argumentos diretos ao `flatpak-spawn --host` sem `sh -c`; `spawner.rs` trata erros sem panic. |
| **Média** | `src/window.rs` (`normal_min_size`, `clamp_to_monitor`) | Usava sempre `monitors().item(0)` ignorando o monitor onde a janela estava posicionada. | Criado `monitor_geometry()` usando `display.monitor_at_surface(&s)` com fallback para `item(0)`. |
| **Média** | `subprojects/magpie/platform-linux/src/apps.rs` (`refresh_icons`) | `.force_svg()` impedia `magpie` de enviar bytes de ícones PNG-only (como PWAs e apps Electron). | Removido `.force_svg()` em `freedesktop_icons::lookup(&icon)`. |
| **Média** | `flatpak/io.github.bulldozestore.CorujaTaskMonitor.json` | `--share=network` desnecessário no manifesto para um monitor local (links externos abrem via Portal). | Removido `--share=network`. |
| **Média** | `data/io.github.bulldozestore.CorujaTaskMonitor.metainfo.xml.in`, `src/application.rs`, `README.md` | Domínio `<translation>` ainda apontava para `missioncenter`, log inicial imprimia `Mission Center` e `README.md` era o original do upstream. | Corrigido domínio para `coruja-task-monitor`, log para `Coruja Task Monitor` e atualizado `README.md` preservando créditos GPL-3.0-or-later. |

## 5. Testes Executados e Resultados Reais
- `cargo fmt --check` (repositório principal e `subprojects/magpie`): **PASSOU**
- `glib-compile-schemas --strict --dry-run`: **PASSOU**
- `desktop-file-validate`: **PASSOU**
- `appstreamcli validate --no-net`: **PASSOU** (`pedante: 1`)
- Build Flatpak consolidado (`task-1148`): **PASSOU** (código `0`, duração `19m55s`)
- Execução GUI real em sandbox (`task-1160`): cabeçalho em 2 linhas sem sobreposição, ordenação por CPU, processos visíveis por padrão, rolagem rápida para cima/baixo: **PASSOU**

## 6. Tabela de Aprovação por Funcionalidade

| Funcionalidade | Status | Evidência / Observação |
| --- | --- | --- |
| Cabeçalho em 2 linhas + busca fixa | **PASSOU** | `01_apps_clean_icons.png` |
| Limite mínimo janela normal (`1020×580`) e Modo Mini (`320×480`) | **PASSOU** | Validado em `WM_NORMAL_HINTS` e `monitor_at_surface` |
| Aba Apps: processos por padrão, ordenação CPU, seleção e rolagem | **PASSOU** | `01_apps_clean_icons.png`, `02_apps_rapid_scroll_down.png` |
| Ícones reais PNG (Ditado Pro Linux, Antigravity) | **PASSOU** | `01_apps_clean_icons.png`, `02_apps_rapid_scroll_down.png` |
| Ícones SVG (Plank, Xfce Terminal) no `flatpak run` instalado | **NÃO TESTADO** | `flatpak build` não instalado falha no `glycin-svg` (`app/... não instalado`); código corrigido para `flatpak run` |
| Modo árvore (`apps-services-tree-view`) | **PASSOU** (análise estática + build) / **NÃO TESTADO** interativamente em GUI | Implementação restaurada em `settings.rs` e `name.rs` |
| Encerramento de disco (`eject_disk`) | **NÃO TESTADO** em hardware removível | Corrigido retorno de erro real em `client.rs`, `mod.rs` e `magpie` |
| PWAs do Brave (`--profile-directory` com espaço / wrapper `brave-browser`) | **FALHOU / PENDENTE** | `app-rummage` (`exec.rs` e `matching.rs`) ainda quebra aspas com espaços e mapeia apenas `brave-browser-stable` |
| Compatibilidade multi-distro (Ubuntu GNOME, Fedora GNOME/KDE, Wayland) | **NÃO TESTADO** | Testado apenas no Linux Mint 22.3 Cinnamon (X11) |
| `cargo test --all-targets` / `cargo clippy` no host | **NÃO TESTADO** | Host offline sem crates vendored fora do sandbox Flatpak |

## 7. Limitações Conhecidas e Riscos Restantes
1. **Associação de ícones a processos sem app próprio:** Em `02_apps_rapid_scroll_down.png`, processos como `cinnamon` (PID `1674`) e `coruja-spawner` ainda exibiram ícone herdado de outro app porque `apps_page/mod.rs` / `update_app_icons` propaga ícones na árvore de processos pai/filho.
2. **Reutilização de PID em `kill` / `pkexec`:** `ProcessManager` ainda sinaliza por `u32` PID sem verificação de `starttime` (`/proc/<pid>/stat` campo 21) ou `pidfd_send_signal` (risco baixo em uso normal, médio em confirmação lenta com `pkexec`).
3. **Permissão `--talk-name=org.freedesktop.Flatpak`:** Necessária por design no Flatpak para `coruja-spawner` executar `coruja-magpie-glibc` no host via `flatpak-spawn --host`.
4. **Screenshots no `metainfo.xml.in` e `app.open-wiki`:** Ainda apontam para URLs do upstream Mission Center até que os screenshots oficiais do Coruja sejam hospedados no repositório.

## 8. Situação Final do Projeto
O **Coruja Task Monitor** compila de forma limpa em Flatpak (`io.github.bulldozestore.CorujaTaskMonitor`), resolveu os defeitos críticos/altos de deadlock de shutdown, falso sucesso de ejeção, modo árvore, restauração de colunas, reciclagem de células, cabeçalho e decodificação PNG em memória. Está apto para revisão técnica externa na branch `audit/missao-final-review`.
