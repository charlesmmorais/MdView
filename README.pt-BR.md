<div align="center">

<img src="assets/icon-256.png" width="112" alt="Ícone do MdView">

# MdView

**Visualizador de Markdown leve, rápido e elegante para Windows.**<br>
Dê dois cliques num `.md`, ou só selecione o arquivo no Explorer, e leia o documento formatado.<br>
Cada documento ganha até uma miniatura da primeira página, e a busca do Windows encontra texto dentro dele.

[English](README.md) · **Português**

[![CI](https://github.com/charlesmmorais/MdView/actions/workflows/ci.yml/badge.svg)](https://github.com/charlesmmorais/MdView/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/charlesmmorais/MdView?color=7c3aed&label=release)](https://github.com/charlesmmorais/MdView/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/charlesmmorais/MdView/total?color=2563eb)](https://github.com/charlesmmorais/MdView/releases)
![Plataforma](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?logo=windows)
![Rust](https://img.shields.io/badge/Rust-2024-dea584?logo=rust)
[![Licença: MIT](https://img.shields.io/badge/licen%C3%A7a-MIT-green)](LICENSE)

[**Baixar**](https://github.com/charlesmmorais/MdView/releases/latest) · [Recursos](#recursos) · [Instalação](#instalação) · [Como funciona](#como-funciona)

<br>

<img src="assets/screenshot-light-pt.png" width="49%" alt="MdView no tema claro">
<img src="assets/screenshot-dark-pt.png" width="49%" alt="MdView no tema escuro">

</div>

## Recursos

| | |
|---|---|
| 👁️ **Painel de visualização** | Selecione um `.md` no Explorer e veja o documento formatado no painel de visualização (<kbd>Alt</kbd>+<kbd>P</kbd>), sem abrir janela. |
| 🖼️ **Miniaturas** | No Explorer (Ícones grandes), cada `.md` mostra a própria primeira página — título, cabeçalhos, tabelas, código e até diagramas — para reconhecer o documento de relance. |
| 🔎 **Busca no conteúdo** | Opcional: faz o menu Iniciar e o Explorer encontrarem palavras *dentro* dos seus `.md`. |
| ⚡ **Instantâneo** | Executável nativo e pequeno, sem runtime nem navegador embutido. Abre antes de você piscar. |
| 🎨 **Elegante** | Tipografia Segoe UI Variable e Cascadia Code, tema claro ou escuro seguindo o Windows. |
| 🌍 **Fala o seu idioma** | Interface em português, inglês ou espanhol, de acordo com o idioma do Windows. |
| 📝 **GitHub Flavored Markdown** | Tabelas, listas de tarefas, notas de rodapé, tachado, HTML embutido e âncoras nos títulos. |
| 🔍 **Buscar e exportar** | Barra de ferramentas para buscar no documento — ignorando maiúsculas *e acentos*, com todas as ocorrências destacadas e contador — e para **exportar PDF** ou imprimir com um clique. |
| 🧭 **Sumário** | Barra lateral montada a partir dos títulos, com botão para recolher. Some no painel de visualização e em janelas estreitas. |
| 🌈 **Realce de sintaxe** | Blocos de código em dezenas de linguagens, com cores para tema claro e escuro. |
| ∑ **Fórmulas** | Fórmulas LaTeX `$…$` e `$$…$$`, desenhadas nativamente em MathML. Valores como `R$10` nunca viram fórmula. |
| 📊 **Diagramas Mermaid** | Blocos ` ```mermaid ` (fluxogramas, sequência, pizza e outros) convertidos em SVG que acompanha o tema. |
| 🔄 **Recarga ao vivo** | Salvou no editor, a janela atualiza sozinha. |
| 🖼️ **Caminhos relativos** | Imagens e links relativos funcionam. Links para outros `.md` abrem na mesma janela. |
| 🖱️ **Arrastar e soltar** | Solte outro `.md` na janela para trocá-lo. |
| 🔒 **Seguro** | Nenhum script roda nos documentos: tudo, inclusive diagramas e fórmulas, é renderizado em Rust, e uma Content-Security-Policy rígida bloqueia o resto. Links externos abrem no navegador; links para programas locais são ignorados. |
| 🪶 **Sem administrador** | A integração com o Explorer grava só em `HKCU`. |

### Atalhos

| Tecla | Ação |
|---|---|
| <kbd>Esc</kbd> · <kbd>Ctrl</kbd>+<kbd>W</kbd> | Fechar |
| <kbd>Ctrl</kbd>+<kbd>F</kbd> | Buscar no documento (barra) |
| <kbd>F3</kbd> · <kbd>Shift</kbd>+<kbd>F3</kbd> | Próxima / anterior ocorrência |
| <kbd>Esc</kbd> no campo de busca | Limpar a busca |
| <kbd>Ctrl</kbd>+<kbd>P</kbd> | Imprimir |
| <kbd>Ctrl</kbd>+<kbd>+</kbd> / <kbd>−</kbd> / roda do mouse | Zoom |
| <kbd>F5</kbd> | Recarregar |

### Barra de ferramentas: buscar, exportar PDF, imprimir

<p align="center"><img src="assets/toolbar-pt.png" width="80%" alt="Barra de ferramentas do MdView buscando “preço”: ocorrências destacadas e contador"></p>

A busca é feita em Rust: a página é renderizada de novo com as ocorrências destacadas, então os documentos continuam sem executar nenhum script. **Exportar PDF** usa o motor de PDF do próprio WebView2, mantém os fundos de código e tabelas, deixa de fora cabeçalho e rodapé de navegador e abre o arquivo quando fica pronto.

### Miniaturas no Explorer

<p align="center"><img src="assets/thumbnails.png" alt="Miniaturas desenhadas pelo MdView para três documentos Markdown"></p>

As miniaturas são desenhadas em Rust puro (sem motor de navegador), em poucos milissegundos cada, com as fontes do sistema. Os diagramas usam o mesmo renderizador SVG do visualizador.

## Instalação

### Instalador (recomendado)

1. Baixe o **`MdView-…-setup-x64.exe`** em [**Releases**](https://github.com/charlesmmorais/MdView/releases/latest) (`arm64` para Windows em ARM).
2. Execute e clique em **Avançar**. Não precisa de administrador.

Pronto: arquivos `.md` abrem com duplo clique, o painel de visualização do Explorer (<kbd>Alt</kbd>+<kbd>P</kbd>) mostra o documento formatado, as miniaturas mostram a primeira página de cada documento e o MdView aparece no Menu Iniciar. Para desinstalar, use **Configurações → Aplicativos**, como qualquer programa.

**Busca no conteúdo (opcional):** marque *"Permitir que a busca do Windows encontre texto dentro dos .md"* na última tela do instalador, ou clique em **Ativar busca no conteúdo** na tela inicial do MdView. Pede permissão de administrador uma vez, porque o indexador do Windows só lê configurações da máquina inteira.

> [!NOTE]
> Se outro programa já abre `.md` por padrão, o Windows protege essa escolha. Clique com o botão direito num `.md` e escolha **Abrir com → Escolher outro aplicativo → MdView → Sempre**.
> O painel de visualização funciona seja qual for o programa padrão.

> [!TIP]
> O MdView ainda não tem assinatura digital, então o SmartScreen pode avisar na primeira execução. Clique em **Mais informações → Executar assim mesmo**. Os hashes SHA-256 de cada versão estão em `SHA256SUMS.txt`.
>
> O Windows pede confirmação antes de mostrar a prévia de arquivos **baixados da internet** (de qualquer tipo). Para dispensar isso nos seus Markdown, rode `Get-ChildItem *.md | Unblock-File` na pasta deles.

**Requisito:** Microsoft Edge WebView2 Runtime, que já vem no Windows 11 e nas versões atuais do Windows 10.

### Avançado

Um comando no PowerShell, sem assistente:

```powershell
irm https://raw.githubusercontent.com/charlesmmorais/MdView/main/install.ps1 | iex
```

Ou portátil: extraia o `MdView-…-windows-x64.zip` numa pasta fixa (mantenha `mdview.exe` e `mdview_preview.dll` juntos) e rode `.\mdview.exe --register`.

### Desinstalar

Instalado pelo instalador: **Configurações → Aplicativos → MdView → Desinstalar**. Instalado pelo PowerShell ou pelo `.zip`:

```powershell
& "$env:LOCALAPPDATA\Programs\MdView\mdview.exe" --unregister
Get-Process dllhost -EA SilentlyContinue | Where-Object { $_.Modules.FileName -like '*mdview_preview.dll' } | Stop-Process -Force   # libera a DLL da prévia
Remove-Item -Recurse "$env:LOCALAPPDATA\Programs\MdView", "$env:LOCALAPPDATA\MdView"
```

## Uso

```text
mdview <arquivo.md>     abre o arquivo
mdview                  abre a janela vazia (arraste um .md para ela)
mdview --register       integra ao Explorer (abrir com + painel de visualização)
mdview --unregister     remove a integração
mdview --enable-search  faz a busca do Windows indexar o conteúdo dos .md (pede administrador)
mdview --disable-search desfaz o anterior
                        (com --silent, sem abrir janela)
```

Para forçar um idioma, defina `MDVIEW_LANG` como `pt-BR`, `en` ou `es`.

## Como funciona

```text
arquivo.md ──► pulldown-cmark ──► HTML + CSS embutido ──► WebView2 (wry)
                 (GFM)                  │                      │
                                        │                      ├── janela (tao)                mdview.exe
                                        │                      └── painel de prévia (COM)      mdview_preview.dll
                                        └── protocolo interno mdv:// serve o .md
                                            e os arquivos ao redor (imagens, links)
```

- **[pulldown-cmark]** converte o Markdown (GFM) em HTML. Os títulos ganham `id` no estilo do GitHub, para que links `#secao` funcionem, e alimentam o sumário.
- **Conteúdo rico sem JavaScript:** o [syntect] realça o código, o [pulldown-latex] converte LaTeX em MathML e o [mermaid-rs-renderer] desenha os diagramas Mermaid em SVG, tudo antes de a página aparecer. A página em si não executa nenhum script.
- **[wry]** e **[tao]** abrem uma janela nativa com o WebView2 do sistema. Nada de Electron nem navegador embutido.
- **`mdview_preview.dll`** é um manipulador de prévia COM (`IPreviewHandler`, `IInitializeWithFile`) feito com o crate [windows]. O Explorer o carrega num hospedeiro COM `dllhost.exe`, onde uma thread de interface própria hospeda um WebView2 filho com o mesmo renderizador.
- Um **protocolo próprio** (`mdv://`) entrega a página renderizada e os arquivos relativos ao documento, com CSP que impede a execução de scripts.
- Uma **thread de vigilância** compara a data de modificação do arquivo e recarrega a página quando ela muda.
- As **miniaturas** vêm do `mdview-thumb`, que monta a primeira página em Rust puro: texto com [fontdue], formas com tiny-skia e diagramas rasterizados com [resvg]. A DLL as expõe como um `IThumbnailProvider`, que o Explorer roda num processo isolado.
- A **busca no conteúdo** registra para `.md` o filtro de texto puro do próprio Windows (`PersistentHandler`) em `HKLM`, para o indexador ler os arquivos como texto.
- A **integração com o Explorer** registra o ProgId `MdView.Markdown`, o manipulador de prévia e o provedor de miniaturas em `HKCU\Software\Classes`.

```text
src/                         mdview.exe: janela, eventos, recarga ao vivo
  register.rs                integração com o Explorer (HKCU)
crates/mdview-core/          compartilhado entre o app e a prévia
  render.rs · style.css      Markdown → HTML, sumário, código, fórmulas, diagramas, tema claro/escuro
  protocol.rs                protocolo mdv://
  i18n.rs                    português, inglês e espanhol
crates/mdview-thumb/         miniaturas da primeira página em Rust puro
crates/mdview-preview/       mdview_preview.dll: prévia e provedor de miniaturas (COM)
```

## Compilar a partir do código

Requer [Rust](https://rustup.rs) 1.85 ou mais recente.

```powershell
git clone https://github.com/charlesmmorais/MdView
cd MdView
cargo build --workspace --release
# → target\release\mdview.exe e target\release\mdview_preview.dll
```

Para publicar uma versão, crie uma tag `vX.Y.Z`. O workflow [`release.yml`](.github/workflows/release.yml) compila para x64 e ARM64 e publica a release com as notas do [CHANGELOG](CHANGELOG.md).

## Roteiro

- [x] Painel de visualização do Explorer (0.2)
- [x] Interface em vários idiomas (0.2)
- [x] Instalador para usuários comuns (0.2)
- [x] Realce de sintaxe, sumário, fórmulas e diagramas Mermaid, tudo sem scripts (0.3)
- [x] Miniaturas no Explorer e busca do Windows no conteúdo (0.4)
- [ ] Comparar duas versões de um documento com marcas de revisão
- [ ] Versões para Linux e macOS
- [ ] Assinatura de código (fim dos avisos do SmartScreen)
- [x] Barra de ferramentas com busca no documento, exportar PDF e imprimir (0.5)

Sugestões e contribuições são bem-vindas. Veja o [CONTRIBUTING](CONTRIBUTING.md).

## Licença

[MIT](LICENSE) © 2026 Charles Morais Magalhães

O MdView se apoia em ótimos projetos de código aberto: [pulldown-cmark], [syntect], [pulldown-latex], [mermaid-rs-renderer], [fontdue] (MIT), [resvg] (Apache-2.0 / MIT) e [wry], [tao], [windows] (MIT / Apache-2.0).

[pulldown-cmark]: https://crates.io/crates/pulldown-cmark
[wry]: https://crates.io/crates/wry
[tao]: https://crates.io/crates/tao
[windows]: https://crates.io/crates/windows
[syntect]: https://crates.io/crates/syntect
[pulldown-latex]: https://crates.io/crates/pulldown-latex
[mermaid-rs-renderer]: https://crates.io/crates/mermaid-rs-renderer
[fontdue]: https://crates.io/crates/fontdue
[resvg]: https://crates.io/crates/resvg
