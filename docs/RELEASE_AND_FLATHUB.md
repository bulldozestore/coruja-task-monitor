# Fluxo de Lançamento, Atualizações e Submissão Flathub

## 1. Processo Repetível de Nova Versão
1. Atualizar versão em `meson.build`, `Cargo.toml`, `subprojects/magpie/Cargo.toml` e `<releases>` em `data/io.github.bulldozestore.CorujaTaskMonitor.metainfo.xml.in`.
2. Verificar fontes, submódulos (`git submodule status --recursive`) e manifesto `flatpak/io.github.bulldozestore.CorujaTaskMonitor.json`.
3. Rodar verificações locais/CI:
   - `cargo fmt --all -- --check` (nos 4 repositórios)
   - `sh -n` e `shellcheck -s sh` em `subprojects/magpie/platform-linux/bin/coruja-magpie-setup-linux`
   - `cargo test --lib` (`app-rummage` e `magpie-platform-linux`)
   - `msgfmt --check` nos arquivos `po/*.po`
   - `glib-compile-schemas --strict --dry-run`, `desktop-file-validate`, `appstreamcli validate --no-net`
4. Executar build Flatpak consolidado e validar em ambiente isolado (`flatpak build` / instalação de teste `--user` sem sobrescrever outro app).
5. Criar tag coerente (`vX.Y.Z`) após aprovação do maintainer, gerar release no GitHub com notas reais (sem sobrescrever releases anteriores).
6. Atualizar a submissão no `flathub/flathub` apontando para a nova tag/commit e atualizar a seção de versões em `website/index.html` no Cloudflare Pages.

## 2. Submissão na Flathub (`io.github.bulldozestore.CorujaTaskMonitor`)
- **App ID:** `io.github.bulldozestore.CorujaTaskMonitor`
- **Runtime / SDK:** `org.gnome.Platform//51` / `org.gnome.Sdk//51` + `rust-stable//25.08` + `llvm21//25.08`
- **Licença:** `GPL-3.0-or-later`
- **Permissões atuais do manifesto:** `--share=ipc`, `--socket=x11`, `--socket=wayland`, `--device=all`, `--talk-name=org.freedesktop.Flatpak` (necessária para `coruja-spawner` executar `coruja-magpie-glibc` no host).
  - *Nota para revisão Flathub:* como o monitor lê processos/hardware do host via daemon `coruja-magpie-glibc` no host (`flatpak-spawn --host`), a justificativa de `--talk-name=org.freedesktop.Flatpak` deve ser explicada na descrição do PR no `flathub/flathub`.
- **Passos manuais no navegador (dependentes do usuário):**
  1. Fazer login em `https://flathub.org/` e no GitHub.
  2. Fazer fork de `https://github.com/flathub/flathub`, criar branch `new-app/io.github.bulldozestore.CorujaTaskMonitor` a partir de `new-pr`, adicionar `io.github.bulldozestore.CorujaTaskMonitor.json` (apontando para a tag/commit oficial em `main` após merge) e abrir o Pull Request seguindo o checklist da Flathub.
  3. Aguardar revisão e aprovação dos mantenedores da Flathub antes de divulgar como disponível na loja.

## 3. Publicação do Site no Cloudflare Pages
- O site estático pronto está em `website/` (`index.html`, `styles.css`, `app.js`, `assets/`).
- Após fazer login em `https://dash.cloudflare.com/`:
  1. Criar projeto em **Workers & Pages -> Create -> Pages -> Connect to Git** (repositório `bulldozestore/coruja-task-monitor`, diretório raiz de saída `website`, sem comando de build) **ou** upload direto da pasta `website/`.
  2. Validar o endereço provisório `*.pages.dev` em desktop e celular.
  3. Conectar domínio próprio somente quando o proprietário definir e autorizar o DNS.
