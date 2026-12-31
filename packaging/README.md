# Packaging

Templates for package managers, filled in after a GitHub release is published.

1. Download the release's `.msi` and `.dmg`.
2. `node packaging/fill.mjs <version> <msi> <dmg>` writes filled copies to `packaging/out/<version>/` (ignored by git), with the files' SHA-256 checksums.
3. **winget:** check with `winget validate packaging/out/<version>/winget`, test with `winget install --manifest packaging/out/<version>/winget`, then submit the three files to [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs) under `manifests/l/Lemnos/Lemnos/<version>/`.
4. **Homebrew:** copy `homebrew/lemnos.rb` into the tap repository's `Casks/` folder. Users then run `brew install --cask <owner>/<tap>/lemnos`.
