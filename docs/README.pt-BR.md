# Ruffle 3DS

[English](../README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [Español](README.es.md) · [Português (BR)](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

Este é um fork do [Ruffle](https://github.com/ruffle-rs/ruffle) para testar um frontend nativo do Nintendo 3DS. Não é uma versão oficial. Relatos de bugs e pedidos vão na aba [Issues](https://github.com/spidychoipro/ruffle-3ds/issues).

## Estado atual

Estamos no marco de **integração do núcleo**, ainda não é uma versão jogável.

Verificado por compilação:

- `ruffle_3ds.3dsx` compila com `cargo-3ds`.
- `cargo check` e `cargo fmt --check` passam no host.

Implementado no código, mas ainda não executado em console nem emulador:

- O app mostra uma grade de blocos de texto inspirada no homebrew launcher na tela de baixo e os detalhes do arquivo na tela de cima, para escolher `.swf` de `sdmc:/3ds/ruffle/`.
- Ao escolher um arquivo, ele lê da SD, analisa com `ruffle_core`, cria um player com backends nulos, avança quadros e mostra tempo de loop e memória da aplicação na tela de cima.
- O parser, a linha do tempo, ActionScript e as abstrações de backend são as do código original.

Ainda não funciona:

- O SWF não aparece na tela. O renderer é o `NullRenderer` e descarta os comandos.
- Não há áudio, decodificação de vídeo, salvamento, rede, Stage3D, filtros nem PixelBender.
- Ainda não há Citro3D; apenas `libctru` é vinculado.
- Compilar não significa que foi testado em console ou emulador.
- Não há garantia de que qualquer jogo Flash funcione. AVM2 não pode ser desativado por uma flag de compilação.

O primeiro alvo é New 3DS / New 2DS XL. Modelos antigos não são prioridade neste primeiro estágio de renderer.

## Instalar e executar

Crie esta pasta no cartão SD:

```text
sdmc:/3ds/ruffle/
```

Copie seus arquivos `.swf` para lá. Para gerar um arquivo pequeno e original:

```sh
python frontend-3ds/fixtures/generate_tiny_swf.py
```

Copie `frontend-3ds/fixtures/tiny.swf` para `sdmc:/3ds/ruffle/`. Para enviar pela rede:

```sh
3dslink target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx
```

Controles:

- D-pad / Circle Pad: mover a seleção
- A: executar o SWF selecionado
- B / L: página anterior; B também volta da execução
- R: página seguinte
- X: atualizar a lista
- START: sair

## Compilação

O alvo 3DS é Tier 3 e precisa de Rust nightly com `build-std`. O restante do Ruffle segue a política de Rust estável do projeto original.

Você precisa de:

- devkitPro com `devkitARM`, `libctru`, `3dslink`, `3dsxtool` e `smdhtool`
- Rust nightly com `rustfmt`
- `cargo-3ds`
- Java no `PATH`, pois `ruffle_core` compila os globals de AVM1 e AVM2

```sh
rustup toolchain install nightly --component rustfmt
cargo install cargo-3ds
```

No Windows, configure os caminhos antes de compilar:

```powershell
$env:DEVKITPRO = 'C:/devkitPro'
$env:DEVKITARM = 'C:/devkitPro/devkitARM'
$env:PATH = 'C:\devkitPro\devkitARM\bin;C:\devkitPro\tools\bin;C:\Program Files\LLVM\bin;' + $env:PATH
```

No Linux/macOS, ajuste `DEVKITPRO` e `DEVKITARM` para sua instalação.

```sh
export DEVKITPRO=/opt/devkitpro
export DEVKITARM=/opt/devkitpro/devkitARM
```

Compile:

```sh
cargo +nightly 3ds build --release -p ruffle_3ds
```

O resultado fica em `target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx`. Sem devkitPro, faça apenas a verificação do host:

```sh
cargo check -p ruffle_3ds
cargo fmt --all -- --check
```

## Licença

Ruffle tem licença dupla Apache-2.0 ou MIT. `frontend-3ds/vendored/ctru-sys` vem do rust3ds/ctru-rs e mantém a licença zlib. Veja [LICENSE.md](../LICENSE.md).
