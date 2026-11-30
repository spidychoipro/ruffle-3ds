# Ruffle 3DS

[English](../README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [Español](README.es.md) · [Português (BR)](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

Ceci est un fork de [Ruffle](https://github.com/ruffle-rs/ruffle) pour expérimenter un frontend natif Nintendo 3DS. Ce n'est pas une version officielle. Les rapports de bogues et les demandes vont dans l'onglet [Issues](https://github.com/spidychoipro/ruffle-3ds/issues).

## État actuel

Nous sommes au stade de **l'intégration du cœur**, ce n'est pas encore un port jouable.

Vérifié par compilation :

- `ruffle_3ds.3dsx` se compile avec `cargo-3ds`.
- `cargo check` et `cargo fmt --check` passent sur l'hôte.

Implémenté dans le code, mais pas encore exécuté sur console ni émulateur :

- L'application affiche une grille de tuiles textuelles inspirée du homebrew launcher sur l'écran inférieur et les détails du fichier sur l'écran supérieur, pour choisir un `.swf` dans `sdmc:/3ds/ruffle/`.
- Quand un fichier est choisi, elle le lit sur la SD, l'analyse avec `ruffle_core`, crée un lecteur avec des backends nuls, avance les images et affiche les temps de boucle et la mémoire de l'application sur l'écran supérieur.
- Le parseur, la timeline, ActionScript et les abstractions de backend sont ceux du code amont.

Ce qui ne fonctionne pas encore :

- Le SWF n'est pas dessiné. Le renderer est `NullRenderer` et ignore les commandes.
- Pas d'audio, ni de décodage vidéo, ni de sauvegarde, ni de réseau, ni de Stage3D, ni de filtres, ni de PixelBender.
- Pas encore de Citro3D ; seul `libctru` est lié.
- Une compilation réussie ne prouve pas un test sur console ou émulateur.
- Aucune promesse de compatibilité avec n'importe quel jeu Flash. AVM2 ne peut pas être désactivé par une option de compilation.

La première cible est New 3DS / New 2DS XL. Les anciens modèles ne sont pas prioritaires pour ce premier renderer.

## Installer et exécuter

Créez ce dossier sur la carte SD :

```text
sdmc:/3ds/ruffle/
```

Copiez vos fichiers `.swf` dedans. Pour générer un petit fichier original :

```sh
python frontend-3ds/fixtures/generate_tiny_swf.py
```

Copiez `frontend-3ds/fixtures/tiny.swf` dans `sdmc:/3ds/ruffle/`. Pour l'envoyer par réseau :

```sh
3dslink target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx
```

Commandes :

- Croix directionnelle / Circle Pad : déplacer la sélection
- A : exécuter le SWF sélectionné
- B / L : page précédente ; B quitte aussi l'exécution
- R : page suivante
- X : actualiser la liste
- START : quitter

## Compilation

La cible 3DS est Tier 3 et nécessite Rust nightly avec `build-std`. Le reste de Ruffle suit la politique Rust stable du projet amont.

Prérequis :

- devkitPro avec `devkitARM`, `libctru`, `3dslink`, `3dsxtool` et `smdhtool`
- Rust nightly avec `rustfmt`
- `cargo-3ds`
- Java dans `PATH`, car `ruffle_core` compile les globals AVM1 et AVM2

```sh
rustup toolchain install nightly --component rustfmt
cargo install cargo-3ds
```

Sous Windows, définissez les chemins avant de compiler :

```powershell
$env:DEVKITPRO = 'C:/devkitPro'
$env:DEVKITARM = 'C:/devkitPro/devkitARM'
$env:PATH = 'C:\devkitPro\devkitARM\bin;C:\devkitPro\tools\bin;C:\Program Files\LLVM\bin;' + $env:PATH
```

Sous Linux/macOS, adaptez `DEVKITPRO` et `DEVKITARM` à votre installation.

```sh
export DEVKITPRO=/opt/devkitpro
export DEVKITARM=/opt/devkitpro/devkitARM
```

Compilation :

```sh
cargo +nightly 3ds build --release -p ruffle_3ds
```

Le résultat est `target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx`. Sans devkitPro, faites seulement la vérification hôte :

```sh
cargo check -p ruffle_3ds
cargo fmt --all -- --check
```

## Licence

Ruffle est sous double licence Apache-2.0 ou MIT. `frontend-3ds/vendored/ctru-sys` vient de rust3ds/ctru-rs et garde sa licence zlib. Voir [LICENSE.md](../LICENSE.md).
