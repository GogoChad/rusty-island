# Îlot

Une Dynamic Island légère pour Windows 10/11, écrite en Rust.

## Installation

Télécharge `ilot-setup-x64.exe` depuis les [releases GitHub](https://github.com/GogoChad/rusty-island/releases), lance-le et suis l’assistant. L’installation se fait dans le profil utilisateur, sans demander les droits administrateur. Le menu Démarrer contient les raccourcis de lancement et de désinstallation.

Le menu de l’icône près de l’horloge permet de choisir l’écran, activer le mode discret, gérer le démarrage automatique et vérifier les mises à jour. Le menu de sélection mémorise l’écran choisi.

Pour publier une nouvelle version, augmente `version` dans `Cargo.toml`, pousse un tag Git correspondant (`v0.5.0`, par exemple), puis pousse ce tag. GitHub Actions compile l’application, crée l’installateur Windows et le joint à la Release. Depuis Îlot, **Vérifier les mises à jour** télécharge et installe la dernière Release stable.

## Fonctionnalités

- Aperçu des commandes de lecture Windows, du morceau et de sa pochette.
- Minuteur, statistiques système et raccourci `Ctrl+Alt+I` pour afficher ou masquer l’îlot.
- Masquage en plein écran ou en mode présentation ; le mode discret coupe les aperçus et les sons de rappel.
- Panneau plus large, titres de morceaux défilants, réglages bilingues français/anglais et trois thèmes.
- Conversion locale de fichiers et de liens YouTube ; les erreurs affichent une cause utile quand elle est détectable.
- Clic droit ou menu de l’icône près de l’horloge pour les réglages et les mises à jour.

La conversion de liens YouTube nécessite `yt-dlp` et FFmpeg dans le `PATH` ou à côté de `ilot.exe`. Installation possible avec :

```powershell
winget install yt-dlp.yt-dlp
```

## Compilation locale

```powershell
cargo build --release --locked
```

Pour créer l’installateur localement, installe Inno Setup 6 puis lance :

```powershell
winget install JRSoftware.InnoSetup
cargo build --release --locked
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" /DAppVersion=0.4.0 installer\ilot.iss
```

L’installateur `ilot-setup-x64.exe` est créé à la racine du projet.
