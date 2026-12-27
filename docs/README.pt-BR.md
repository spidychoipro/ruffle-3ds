# Ruffle 3DS

Um fork não oficial e experimental do [Ruffle](https://github.com/ruffle-rs/ruffle) que executa arquivos Flash (`.swf`) em um Nintendo 3DS. Coloque um SWF original em uma pasta no cartão SD e execute-o — sem conversão nem ajustes por jogo. O objetivo é um **reprodutor de Flash de uso geral**: as correções são feitas no nível dos recursos do Flash (renderização, entrada, armazenamento), não com patches para cada jogo.

> **Status: inicial e experimental.** Alguns SWFs funcionam, muitos ainda não funcionam corretamente. As correções mais recentes já mescladas **não foram verificadas em hardware real** — veja [Problemas conhecidos](#problemas-conhecidos). Resultados no emulador (Azahar) não são validação em hardware real.

[English](../README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [Español](README.es.md) · [Português (BR)](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

## Instalação

### CIA (Menu HOME, via QR no FBI)

A build de teste publicada mais recente é a [3ds-v0.1.1-test](https://github.com/spidychoipro/ruffle-3ds/releases/tag/3ds-v0.1.1-test). No FBI, escolha **Remote Install → Scan QR Code** e escaneie a imagem de QR na página da release, ou baixe `ruffle_3ds.cia` e instale-o manualmente.

Observação: essa release é anterior às correções de fluidez do launcher e do caminho da GPU mescladas depois. Uma release mais nova com QR está preparada, mas ainda não foi publicada; até lá, [compile a partir do código-fonte](#compilação) para ter o código mais recente.

### 3DSX (Homebrew Launcher)

Baixe `ruffle_3ds.3dsx` da mesma release (ou compile-o), copie-o para `sdmc:/3ds/` e execute-o pelo Homebrew Launcher. Você também pode enviá-lo pela rede:

```sh
3dslink target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx
```

## Uso

Crie esta pasta no cartão SD e copie seus próprios arquivos `.swf` para dentro dela:

```text
sdmc:/3ds/ruffle/
```

Abra o aplicativo, escolha um arquivo na lista e pressione **A** para executá-lo. O palco é redimensionado para a tela superior de 400x240 mantendo a proporção (com barras pretas, sem esticar). Jogos em coreano e em inglês são ambos alvos; texto com fonte incorporada é renderizado, enquanto texto dinâmico que depende de uma fonte do dispositivo pode ainda não aparecer ([#26](https://github.com/spidychoipro/ruffle-3ds/issues/26)).

### Se não iniciar no hardware real: solução alternativa `software`

Se o aplicativo não iniciar ou não mostrar nada em um 3DS real, crie um arquivo vazio (ou uma pasta) chamado `software` dentro de `sdmc:/3ds/ruffle/`:

```text
sdmc:/3ds/ruffle/software
```

Isso força o renderizador por software na CPU e pula a inicialização da GPU (Citro3D). É uma solução alternativa, não uma correção: a renderização por software é mais lenta e os bitmaps usam amostragem nearest-neighbor, então imagens redimensionadas ficam mais ásperas. A falha do caminho da GPU no hardware real está registrada em [#24](https://github.com/spidychoipro/ruffle-3ds/issues/24); uma correção já foi mesclada, mas **ainda não foi verificada em hardware real**, então, por favor, relate se a build mais recente funciona sem o arquivo `software` e inclua `gpu_trace.log`, se ele existir.

Outros arquivos de flag para desenvolvedores na mesma pasta: `dev` (modo desenvolvedor, ativa `auto`), `diag` (padrão de teste do framebuffer), `capture` (grava PPMs do framebuffer). Os logs vão para `run.log`.

### Controles

Navegador de arquivos:

| Entrada | Ação |
|---|---|
| D-pad | Selecionar |
| A | Abrir pasta / executar SWF |
| B | Pasta pai |
| L / R | Página anterior / próxima |
| X | Atualizar |
| START | Sair |

No jogo:

| Entrada do 3DS | Entrada do Flash |
|---|---|
| D-pad / Circle Pad | Teclas de seta |
| A | Enter |
| B | Escape |
| X | Tecla X |
| Y | Tecla Y |
| L | Shift |
| R | Control |
| Toque (tela inferior) | Mover o mouse / clicar |
| L + R | Clique do mouse |
| SELECT + START | Voltar à lista de arquivos |

Espaço, Z e WASD **ainda não estão mapeados** ([#21](https://github.com/spidychoipro/ruffle-3ds/issues/21)), então jogos que precisam deles (ou de WASD + teclas de seta ao mesmo tempo) ainda não podem ser jogados direito.

## Problemas conhecidos

Fatos verificados, separados de especulação; detalhes e evidências estão em cada issue.

- [#24](https://github.com/spidychoipro/ruffle-3ds/issues/24) O caminho da GPU (Citro3D) falha no hardware real; a solução alternativa com o arquivo `software` é necessária. Correção mesclada, verificação em hardware real pendente.
- [#32](https://github.com/spidychoipro/ruffle-3ds/issues/32) Não há base de cache de bitmap offscreen (`render_offscreen`/`BitmapData`), da qual filtros e jogos pesados em bitmaps dependem.
- [#31](https://github.com/spidychoipro/ruffle-3ds/issues/31) Filtros (Blur/Glow/etc.) são aproximados ou ignorados; jogos com muitos filtros podem parecer quebrados ou rodar devagar.
- [#14](https://github.com/spidychoipro/ruffle-3ds/issues/14) Alguns SWFs mostram uma tela branca só com som.
- [#13](https://github.com/spidychoipro/ruffle-3ds/issues/13) Alguns SWFs travam o console logo após carregar.
- [#12](https://github.com/spidychoipro/ruffle-3ds/issues/12) Sprites podem aparecer virados de cabeça para baixo.
- [#25](https://github.com/spidychoipro/ruffle-3ds/issues/25) Gradientes são aproximações por cor de vértice; gradientes radiais/repetidos são imprecisos.
- [#26](https://github.com/spidychoipro/ruffle-3ds/issues/26) Nenhuma fonte do dispositivo registrada; texto dinâmico em coreano/inglês pode não aparecer.
- [#21](https://github.com/spidychoipro/ruffle-3ds/issues/21) Entrada de Espaço/Z/WASD não mapeada; entrada de eixo duplo (WASD + setas) ainda não suportada.
- [#22](https://github.com/spidychoipro/ruffle-3ds/issues/22) Arquivos externos, salvamentos SharedObject e backends de rede não estão conectados.
- [#33](https://github.com/spidychoipro/ruffle-3ds/issues/33) O carregamento dinâmico do AVM2 (`loadBytes`) e dependências de rede/projetor precisam de tratamento gracioso de falhas.
- [#17](https://github.com/spidychoipro/ruffle-3ds/issues/17) / [#18](https://github.com/spidychoipro/ruffle-3ds/issues/18) AlphaMask e modos Blend estão incompletos.

Não são objetivos na qualidade original: conteúdo pesado de AS3/Stage3D/vídeo/rede, cenas vetoriais complexas a 60 fps em um 3DS original, texturas únicas acima de 1024x1024 e suporte pixel a pixel exato para todo blend/filtro. Jogos pesados que um port nativo para 3DS rodaria com fluidez são alvos de otimização, não rejeitados de imediato.

## Compilação

O alvo 3DS é Tier 3 e precisa de uma toolchain Rust nightly com `build-std`. O restante do Ruffle continua seguindo a política de Rust estável do projeto original.

Requisitos:

- devkitPro com `devkitARM`, `libctru`, `3dslink`, `3dsxtool` e `smdhtool`
- Rust nightly com `rustfmt`
- `cargo-3ds`
- Java no `PATH`, porque o `ruffle_core` compila os globals do player de AVM1 e AVM2
- Python 3 apenas se for regenerar o SWF de fixture

Instale a parte do Rust:

```sh
rustup toolchain install nightly --component rustfmt
cargo install cargo-3ds
```

No Windows, defina os caminhos do devkitPro para o shell antes de compilar:

```powershell
$env:DEVKITPRO = 'C:/devkitPro'
$env:DEVKITARM = 'C:/devkitPro/devkitARM'
$env:PATH = 'C:\devkitPro\devkitARM\bin;C:\devkitPro\tools\bin;C:\Program Files\LLVM\bin;' + $env:PATH
```

No Linux ou macOS, use os caminhos da sua instalação do devkitPro, por exemplo:

```sh
export DEVKITPRO=/opt/devkitpro
export DEVKITARM=/opt/devkitpro/devkitARM
```

Compile o 3DSX:

```sh
cargo +nightly 3ds build --release -p ruffle_3ds
```

Saída: `target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx`.

No Windows, compile e empacote o CIA (isso também regenera o banner/SMDH) a partir da raiz do repositório:

```powershell
powershell -ExecutionPolicy Bypass -File .\frontend-3ds\build-cia.ps1
```

Saídas: `target/armv6k-nintendo-3ds/release/ruffle_3ds.{cia,3dsx,elf,smdh}`.

Uma verificação no host também está disponível e não precisa do devkitPro:

```sh
cargo check -p ruffle_3ds
cargo fmt --all -- --check
```

### Emulador Azahar

O Azahar é o único emulador usado para este fork. No Windows, o cartão SD virtual dele fica por padrão em `%APPDATA%\Azahar\sdmc`. Copie a build para lá e abra o `.3dsx` diretamente. Um aviso de `3dsx` no log do Azahar é esperado. Velocidade e renderização no emulador não provam o comportamento no hardware real.

### Patch do `ctru-sys` no Windows

O `ctru-sys` 0.5.0 gera bindings vazios do bindgen quando os caminhos do devkitPro contêm barras invertidas do Windows. Este fork aplica um patch local nele em `frontend-3ds/vendored/ctru-sys` e o aplica por meio de `[patch."https://github.com/rust3ds/ctru-rs"]` no `Cargo.toml` da raiz. A cópia vendorizada é só de código-fonte, carrega o aviso zlib do projeto original e não contém código do Citro3D.

## Documentação

- [README do frontend](../frontend-3ds/README.md) — detalhes de implementação, diagnósticos, notas de validação
- [Notas sobre a estrutura do Flash (coreano)](../frontend-3ds/docs/flash-structure-ko.md) — tags SWF, AVM1/AVM2, pipeline de renderização, cache offscreen e como eles se mapeiam para as restrições do 3DS

## Estrutura do repositório

- `frontend-3ds` - frontend nativo para 3DS, navegador do cartão SD, backends de renderização e o patch vendorizado do `ctru-sys`
- `core` - núcleo, parser, linha do tempo, ActionScript e estado do player do Ruffle original
- `render` - traits de renderização e backend nulo do projeto original
- `video` - traits de vídeo e backend nulo do projeto original
- `swf` - parser SWF do projeto original
- `docs` - READMEs de início rápido traduzidos

A maior parte deste repositório é o Ruffle original; o trabalho próprio do fork vive em `frontend-3ds`. A documentação do projeto original continua valendo para o código compartilhado: [CONTRIBUTING.md](../CONTRIBUTING.md), [LICENSE.md](../LICENSE.md) e a [wiki do Ruffle](https://github.com/ruffle-rs/ruffle/wiki).

## Como contribuir

Relatos de bugs e pedidos vão para a [aba Issues](https://github.com/spidychoipro/ruffle-3ds/issues). Por favor, inclua o modelo do seu 3DS (original/New), o firmware, o commit da build ou a tag da release, se a solução alternativa `software` foi usada, o nome/origem do SWF e o que você esperava que acontecesse. Anexe `run.log` / `gpu_trace.log` quando disponíveis.

As correções devem mirar recursos gerais do Flash, não jogos individuais: se um jogo quebra, o relato útil é qual recurso do Flash ele exercita (máscara, filtro, BitmapData, teclas de entrada, armazenamento), para que o reprodutor possa ser corrigido para todo jogo que o usa.

Este fork segue a [política de ferramentas de IA](../CONTRIBUTING.md#ai-tool-use-policy) do projeto original; patches assistidos por LLM devem ser rotulados e não devem despejar código não testado.

## Licença

O Ruffle tem licença dupla sob Apache-2.0 ou MIT, à sua escolha. O patch vendorizado do `ctru-sys` é do rust3ds/ctru-rs e permanece sob sua licença zlib. Veja [LICENSE.md](../LICENSE.md) para as informações completas de terceiros.
