# Ruffle 3DS

Un fork non officiel et expérimental de [Ruffle](https://github.com/ruffle-rs/ruffle) qui lit les fichiers Flash (`.swf`) sur Nintendo 3DS. Déposez un SWF d'origine dans un dossier de la carte SD et lancez-le — sans conversion ni réglage propre à chaque jeu. L'objectif est un **lecteur Flash à usage général** : les corrections sont apportées au niveau des fonctionnalités Flash (rendu, entrées, stockage), et non sous forme de correctifs par jeu.

> **État : débuts et expérimental.** Certains SWF fonctionnent, beaucoup ne fonctionnent pas encore correctement. Les dernières corrections fusionnées n'ont **pas été vérifiées sur du vrai matériel** — voir [Problèmes connus](#problèmes-connus). Les résultats sur émulateur (Azahar) ne valent pas validation sur vrai matériel.

[English](../README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [Español](README.es.md) · [Português (BR)](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

## Installation

### CIA (menu HOME, via le QR code de FBI)

La dernière version de test publiée est [3ds-v0.1.1-test](https://github.com/spidychoipro/ruffle-3ds/releases/tag/3ds-v0.1.1-test). Dans FBI, choisissez **Remote Install → Scan QR Code** et scannez l'image QR sur la page de la version, ou téléchargez `ruffle_3ds.cia` et installez-le manuellement.

Remarque : cette version est antérieure aux corrections de fluidité du lanceur et du chemin GPU fusionnées ensuite. Une version plus récente avec QR code est préparée mais pas encore publiée ; en attendant, [compilez à partir des sources](#compilation) pour obtenir le code le plus récent.

### 3DSX (Homebrew Launcher)

Téléchargez `ruffle_3ds.3dsx` depuis la même version (ou compilez-le), copiez-le dans `sdmc:/3ds/`, puis lancez-le depuis le Homebrew Launcher. Vous pouvez aussi l'envoyer par le réseau :

```sh
3dslink target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx
```

## Utilisation

Créez ce dossier sur la carte SD et copiez-y vos propres fichiers `.swf` :

```text
sdmc:/3ds/ruffle/
```

Lancez l'application, choisissez un fichier dans la liste et appuyez sur **A** pour le lancer. La scène est mise à l'échelle de l'écran supérieur 400x240 en conservant son rapport d'aspect (bandes noires, sans étirement). Les jeux coréens et anglais sont tous deux visés ; le texte en police intégrée s'affiche, tandis que le texte dynamique qui dépend d'une police de l'appareil peut ne pas encore apparaître ([#26](https://github.com/spidychoipro/ruffle-3ds/issues/26)).

### Si ça ne démarre pas sur vrai matériel : solution de contournement `software`

Si l'application ne démarre pas ou n'affiche rien sur une vraie 3DS, créez un fichier vide (ou un dossier) nommé `software` dans `sdmc:/3ds/ruffle/` :

```text
sdmc:/3ds/ruffle/software
```

Cela force le moteur de rendu logiciel du CPU et saute l'initialisation du GPU (Citro3D). C'est une solution de contournement, pas une correction : le rendu logiciel est plus lent et les bitmaps utilisent un échantillonnage au plus proche voisin, donc les images mises à l'échelle paraissent plus grossières. La défaillance du chemin GPU sur vrai matériel est suivie dans [#24](https://github.com/spidychoipro/ruffle-3ds/issues/24) ; une correction est fusionnée mais **pas encore vérifiée sur vrai matériel**, alors merci de signaler si la dernière version fonctionne sans le fichier `software`, en joignant `gpu_trace.log` s'il est présent.

Autres fichiers drapeaux pour développeurs dans le même dossier : `dev` (mode développeur, active `auto`), `diag` (motif de test du framebuffer), `capture` (écrit des PPM du framebuffer). Les journaux vont dans `run.log`.

### Commandes

Navigateur de fichiers :

| Entrée | Action |
|---|---|
| Croix directionnelle | Sélectionner |
| A | Ouvrir le dossier / lancer le SWF |
| B | Dossier parent |
| L / R | Page précédente / suivante |
| X | Actualiser |
| START | Quitter |

En jeu :

| Entrée 3DS | Entrée Flash |
|---|---|
| Croix directionnelle / Circle Pad | Touches fléchées |
| A | Entrée |
| B | Échap |
| X | Touche X |
| Y | Touche Y |
| L | Maj |
| R | Ctrl |
| Tactile (écran inférieur) | Déplacement de la souris / clic |
| L + R | Clic de souris |
| SELECT + START | Retour à la liste des fichiers |

Espace, Z et WASD ne sont **pas encore associés** ([#21](https://github.com/spidychoipro/ruffle-3ds/issues/21)), donc les jeux qui en ont besoin (ou de WASD + touches fléchées simultanément) ne peuvent pas encore être joués correctement.

## Problèmes connus

Des faits vérifiés, séparés des spéculations ; les détails et les preuves se trouvent dans chaque issue.

- [#24](https://github.com/spidychoipro/ruffle-3ds/issues/24) Le chemin GPU (Citro3D) échoue sur vrai matériel ; la solution de contournement avec le fichier `software` est nécessaire. Correction fusionnée, vérification sur vrai matériel en attente.
- [#32](https://github.com/spidychoipro/ruffle-3ds/issues/32) Aucune base de cache bitmap hors écran (`render_offscreen`/`BitmapData`), dont dépendent les filtres et les jeux riches en bitmaps.
- [#31](https://github.com/spidychoipro/ruffle-3ds/issues/31) Les filtres (Blur/Glow/etc.) sont approximés ou ignorés ; les jeux riches en filtres peuvent paraître cassés ou fonctionner lentement.
- [#14](https://github.com/spidychoipro/ruffle-3ds/issues/14) Certains SWF affichent un écran blanc avec seulement du son.
- [#13](https://github.com/spidychoipro/ruffle-3ds/issues/13) Certains SWF figent la console juste après le chargement.
- [#12](https://github.com/spidychoipro/ruffle-3ds/issues/12) Les sprites peuvent apparaître retournés à l'envers.
- [#25](https://github.com/spidychoipro/ruffle-3ds/issues/25) Les dégradés sont des approximations par couleurs de sommets ; les dégradés radiaux/répétés sont imprécis.
- [#26](https://github.com/spidychoipro/ruffle-3ds/issues/26) Aucune police d'appareil enregistrée ; le texte dynamique coréen/anglais peut ne pas apparaître.
- [#21](https://github.com/spidychoipro/ruffle-3ds/issues/21) Les entrées Espace/Z/WASD ne sont pas associées ; les entrées à double axe (WASD + flèches) ne sont pas encore prises en charge.
- [#22](https://github.com/spidychoipro/ruffle-3ds/issues/22) Les fichiers externes, les sauvegardes SharedObject et les backends réseau ne sont pas connectés.
- [#33](https://github.com/spidychoipro/ruffle-3ds/issues/33) Le chargement dynamique AVM2 (`loadBytes`) et les dépendances réseau/projecteur ont besoin d'une gestion gracieuse des échecs.
- [#17](https://github.com/spidychoipro/ruffle-3ds/issues/17) / [#18](https://github.com/spidychoipro/ruffle-3ds/issues/18) AlphaMask et les modes de fusion (Blend) sont incomplets.

Ne sont pas des objectifs à qualité d'origine : le contenu lourd AS3/Stage3D/vidéo/réseau, les scènes vectorielles complexes à 60 ips sur une 3DS d'origine, les textures uniques de plus de 1024x1024, et la prise en charge au pixel près de chaque fusion/filtre. Les jeux lourds qu'un portage 3DS natif pourrait faire tourner fluidement sont des cibles d'optimisation, pas rejetés d'emblée.

## Compilation

La cible 3DS est Tier 3 et nécessite une chaîne d'outils Rust nightly avec `build-std`. Le reste de Ruffle suit toujours la politique Rust stable de l'amont.

Prérequis :

- devkitPro avec `devkitARM`, `libctru`, `3dslink`, `3dsxtool` et `smdhtool`
- Rust nightly avec `rustfmt`
- `cargo-3ds`
- Java dans le `PATH`, car `ruffle_core` compile les globals du lecteur AVM1 et AVM2
- Python 3 uniquement si vous régénérez le SWF de test

Installez le côté Rust :

```sh
rustup toolchain install nightly --component rustfmt
cargo install cargo-3ds
```

Sous Windows, définissez les chemins devkitPro pour le shell avant de compiler :

```powershell
$env:DEVKITPRO = 'C:/devkitPro'
$env:DEVKITARM = 'C:/devkitPro/devkitARM'
$env:PATH = 'C:\devkitPro\devkitARM\bin;C:\devkitPro\tools\bin;C:\Program Files\LLVM\bin;' + $env:PATH
```

Sous Linux ou macOS, utilisez les chemins de votre installation devkitPro, par exemple :

```sh
export DEVKITPRO=/opt/devkitpro
export DEVKITARM=/opt/devkitpro/devkitARM
```

Compilez le 3DSX :

```sh
cargo +nightly 3ds build --release -p ruffle_3ds
```

Sortie : `target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx`.

Sous Windows, compilez et empaquetez le CIA (cela régénère aussi la bannière/le SMDH) depuis la racine du dépôt :

```powershell
powershell -ExecutionPolicy Bypass -File .\frontend-3ds\build-cia.ps1
```

Sorties : `target/armv6k-nintendo-3ds/release/ruffle_3ds.{cia,3dsx,elf,smdh}`.

Une vérification côté hôte est également disponible et ne nécessite pas devkitPro :

```sh
cargo check -p ruffle_3ds
cargo fmt --all -- --check
```

### Émulateur Azahar

Azahar est le seul émulateur utilisé pour ce fork. Sous Windows, sa carte SD virtuelle se trouve par défaut dans `%APPDATA%\Azahar\sdmc`. Copiez-y la compilation et ouvrez directement le `.3dsx`. Un avertissement `3dsx` dans le journal d'Azahar est attendu. La vitesse et le rendu de l'émulateur ne prouvent pas le comportement sur vrai matériel.

### Correctif `ctru-sys` sous Windows

`ctru-sys` 0.5.0 génère des liaisons bindgen vides lorsque les chemins devkitPro contiennent des barres obliques inverses Windows. Ce fork le corrige localement dans `frontend-3ds/vendored/ctru-sys` et l'applique via `[patch."https://github.com/rust3ds/ctru-rs"]` dans le `Cargo.toml` racine. La copie vendored est uniquement en sources, porte l'avis zlib de l'amont et ne contient aucun code Citro3D.

## Documentation

- [README du frontend](../frontend-3ds/README.md) — détails d'implémentation, diagnostics, notes de validation
- [Notes sur la structure Flash (coréen)](../frontend-3ds/docs/flash-structure-ko.md) — balises SWF, AVM1/AVM2, pipeline de rendu, cache hors écran, et leur correspondance avec les contraintes de la 3DS

## Structure du dépôt

- `frontend-3ds` - frontend 3DS natif, navigateur de carte SD, backends de rendu et correctif `ctru-sys` vendored
- `core` - cœur Ruffle amont, analyseur, timeline, ActionScript et état du lecteur
- `render` - traits de rendu amont et backend null
- `video` - traits vidéo amont et backend null
- `swf` - analyseur SWF amont
- `docs` - README de démarrage rapide traduits

La majeure partie de ce dépôt est Ruffle amont ; le travail propre au fork vit dans `frontend-3ds`. La documentation amont s'applique toujours au code partagé : [CONTRIBUTING.md](../CONTRIBUTING.md), [LICENSE.md](../LICENSE.md) et le [wiki Ruffle](https://github.com/ruffle-rs/ruffle/wiki).

## Contribuer

Les rapports de bogues et les demandes vont dans l'[onglet Issues](https://github.com/spidychoipro/ruffle-3ds/issues). Merci d'inclure votre modèle de 3DS (d'origine/New), le firmware, le commit de compilation ou l'étiquette de version, si la solution de contournement `software` a été utilisée, le nom/la source du SWF et ce à quoi vous vous attendiez. Joignez `run.log` / `gpu_trace.log` lorsqu'ils sont disponibles.

Les corrections doivent viser les fonctionnalités Flash générales, pas les jeux individuels : si un jeu casse, le rapport utile indique quelle fonctionnalité Flash il exerce (masque, filtre, BitmapData, touches d'entrée, stockage) afin que le lecteur puisse être corrigé pour tous les jeux qui l'utilisent.

Ce fork suit la [politique sur les outils d'IA](../CONTRIBUTING.md#ai-tool-use-policy) de l'amont ; les correctifs assistés par LLM doivent être étiquetés et ne doivent pas déverser du code non testé.

## Licence

Ruffle est sous double licence Apache-2.0 ou MIT, à votre choix. Le correctif `ctru-sys` vendored provient de rust3ds/ctru-rs et reste sous sa licence zlib. Voir [LICENSE.md](../LICENSE.md) pour les informations complètes sur les tiers.
