# Prompt : diagnostiquer et corriger l'éclairage solaire « en blocs » (cool_fox / victory)

## 0. Rôle et règles de travail (obligatoires)

Tu es ingénieur Rust/GPU sur le dépôt `C:\Users\LeBonVieuxAxel\Documents\GitHub\cool_fox`. Ce dépôt est un port PC qui traduit des shaders console **GFX10 (RDNA, wave64)** en **DXIL** exécuté par l'hôte (D3D12).

- Réponds en **français**, de façon concise. Commence par une **liste de tâches Markdown** (`- [ ]`, `- [~]`, `- [x]`), puis n'écris que les lignes de code qui changent.
- **Ne prétends jamais avoir vérifié ce qui ne l'a pas été.** Classe chaque affirmation en **prouvé**, **probable** ou **non testé**.
- **Interdit :** commit, `git reset`, `git stash`, `git checkout -- …`, suppression de fichiers, force push.
- **Interdit :** lister ou parcourir `target/tmp/shaders-save`. Tu peux y lire un fichier précis à partir de son hash (`<hash>.compute.cdxil`).
- **Groupe 3 abandonné, n'y touche pas :** `d2b169b82f67ec5b`, `7168dd781ca7efb9`, `1f1fbd86759b3da2`, `b96880482a17f632`, `136986812880cead`, `39f0e9ae…`.
- **Demande l'accord de l'utilisateur avant de remplacer `victory-3d-rtx-pareto-residency.exe`.** Sauvegarde toujours l'ancien avant.
- **Ne déclare pas le problème corrigé sans captures d'écran de l'utilisateur.**
- Le code de diagnostic temporaire doit porter le commentaire `// DIAG-TEMP`. Il doit être retiré à la fin, et le compte rendu doit le dire.

### Pièges de l'environnement (Windows, PowerShell 5.1)
- Pas de `&&` en PowerShell 5.1.
- **Les `$` sont avalés dans `powershell -Command "…"`.** Écris toujours un script `target/tmp/<nom>.ps1`, puis lance-le avec `powershell -NoProfile -ExecutionPolicy Bypass -File target/tmp/<nom>.ps1`.
- `cargo` écrit sur stderr. Sous PowerShell, cela donne un faux code de sortie 1 (`NativeCommandError`). Utilise `cmd /c "cargo … > target\tmp\x.txt 2>&1"`, puis filtre le fichier avec `Select-String` dans un script.
- Pour éditer `.rs` par script : lis et écris en **UTF-8 sans BOM**. Les fins de ligne du dépôt sont **LF** (`[IO.File]::ReadAllText/WriteAllText` avec `UTF8Encoding($false)`).
- **N'exécute pas `rustfmt`/`cargo fmt` sur des fichiers entiers.** Le dépôt n'est pas « rustfmt-propre » : cela reformaterait des centaines de lignes sans rapport. Respecte l'indentation existante (4 espaces) à la main, puis contrôle avec `git diff`.

## 1. Architecture du projet (ce qui est connu)

Workspace Cargo à la racine (`Cargo.toml`, `rust-toolchain.toml`, `rustfmt.toml`, `victory.example.toml`, `README.md`). Crates sous `crates/` :

| Crate | Rôle connu |
|---|---|
| `victory-shader` | Traduction GFX10 → DXIL (détail ci-dessous) |
| `victory-gpu` | Pipelines et dessins hôte. `victory_gpu::pipeline` écrit `shader does not translate; its pipelines' draws are dropped` ; `victory_gpu::draw` écrit `a dispatch without a host pipeline dropped` |
| `victory-core`, `victory-formats`, `victory-game`, `victory-hle`, `victory-loader`, `victory-pe`, `victory-pipeline` | Rôle **à vérifier** en lisant leur `Cargo.toml`/`lib.rs` avant d'y toucher |

Le binaire est le package `victory` (`cargo build -p victory`). Son chemin de manifeste n'est pas `crates/victory/` : vérifie-le avec `cargo metadata --no-deps --format-version 1` (dans un script).

### `crates/victory-shader/src` (fichiers clés)
- `gfx10/opcodes.rs` : tables d'opcodes (ex. `0x02b v_fmac_f32`, `0x001 v_cndmask_b32`).
- `gfx10/fields.rs` : décodage des champs. Le `vcc` de `v_cndmask_b32`/`*_co_ci_u32` est ajouté comme **opérande explicite** (l.546-548).
- `ir.rs` : IR SSA (`Program`, `Inst`, `Reg::{V,S,Scc,…}`, `Value`, `EXEC = 126`). `inst.reads` liste aussi **l'ancienne valeur de la destination**, conservée par les voies hors EXEC.
- `structure.rs` : structuration du flot (`Structured` : `guards`, `masks`, `highs`, `exits`, `wide`, `wave_any`, `bools` avec `Bools::meet`).
- `resource.rs` : suivi des ressources et descripteurs, boucles « waterfall », `index_waterfall` (ajouté récemment, non commité).
- `emit/lower.rs` (~14 500 lignes) : abaissement vers DXIL.
  - `lane_uniform` (~l.612) : valeurs identiques dans toutes les voies. Modifié récemment, non commité.
  - refus `"a first-lane read where not every lane runs"` (~l.9700).
  - `set_host_max_wave`, `set_host_rdna`, `with_half_meets`, `TEST_HOST_WAVE`.
  - forme de repli `WAVE64-RETRY … (inexact)` (à localiser avec `search_files "WAVE64-RETRY"`).
- `emit/wave.rs`, `emit/own_bits.rs`, `emit/threading.rs`, `emit/wave64_tests.rs` : logique et tests des vagues.
- `tests/why_container.rs` : test `#[ignore]` de diagnostic, non suivi par git. Il traduit des `.cdxil` sauvegardés avec `set_host_max_wave(32)` et `set_host_rdna(false)`, car l'hôte de l'utilisateur est en **wave32 (min = max = 32)**.

## 2. Build, tests, lancement

```text
# tests de la crate de traduction (~4 min)
cmd /c "cargo test -p victory-shader --locked > target\tmp\test-shader.txt 2>&1"
# binaire de diagnostic (~2 min 30) -> target\diag\victory.exe
cmd /c "cargo build --profile diag --locked -p victory --features diagnostics > target\tmp\build-diag.txt 2>&1"
```
- Le profil `diag` hérite de `release` (LTO thin, infos de débogage).
- **Échec connu et préexistant sur HEAD (`7d6ad52`)** : `emit::wave64_tests::a_deferred_ballot_in_a_wave_only_predecessor_is_refused`. Il est prouvé dans le worktree `target/tmp/wt-head`. Ce n'est pas une régression à corriger ici.

### Lancer le jeu
- Lanceur : `Play-VIctory.cmd pareto-residency`. Il exécute `victory-3d-rtx-pareto-residency.exe` à la racine du dépôt. Les variantes `Play-VIctory-4GB.cmd` et `Play-VIctory-AMD.cmd` existent, mais ne sont pas utilisées ici.
- Script de référence : `target/tmp/run-why.ps1 -Seconds N -Name <nom> [-Save]`.
  - Variables d'environnement : `VICTORY_GAME_DIR=C:\Users\LeBonVieuxAxel\Desktop\GTA_VI`, `VICTORY_OUTPUT=1664x936`, `VICTORY_RENDER_SCALE=1`, `VICTORY_BVH_BUILDER=0`, `VICTORY_PORT_RT=0`, `VICTORY_WAVE_WHY=1`.
  - `-Save` sauvegarde les shaders dans `target\tmp\shaders-save` et active `VICTORY_LOG=info`.
  - Logs : `target\tmp\<nom>.out.log` et `<nom>.err.log`, horodatés en **UTC** (heure de Paris = UTC+1).
  - Le jeu est tué au bout de `N` secondes. Si le script est interrompu, vérifie qu'aucun processus `victory-3d-rtx-pareto-residency` ne reste ouvert.
- **Ne pas utiliser** `VICTORY_FIRSTLANE_OWN=1` (raccourci inexact).
- Pour remplacer l'exécutable, **après accord**, utilise `target/tmp/swap-exe.ps1`. Il refuse si le jeu tourne, sauvegarde en `victory-3d-rtx-pareto-residency.exe.<horodatage>.bak` et vérifie les hash.
- Outils existants : `target/tmp/why-test.ps1 -Hashes h1,h2 [-Pattern regex] [-Out f]` (traduction hors jeu d'un shader sauvegardé), `target/tmp/grep-log.ps1 -File -Pattern -Max -Width`.

## 3. État actuel (à la remise de ce prompt)

- **Binaires :**
  - L'exécutable en place est le build diag du 28/11/2026 à 00:58 (heure locale), avec les modifications non commitées de `resource.rs` et `emit/lower.rs`.
  - L'ancien exécutable est sauvegardé : `victory-3d-rtx-pareto-residency.exe.20261128-010032.bak`.
- **Modifications non commitées :**
  1. `resource.rs` : `index_waterfall` + 3 tests (pour `7b2c3c1d`, qui reste malgré tout refusé en 0x21b8).
  2. `emit/lower.rs`, `lane_uniform` :
     - les lectures d'un opérande vectoriel sont bornées à `reg..reg+dwords` ;
     - toutes les autres lectures sont vérifiées (accumulateur `v_fmac`/`v_mac`, masques, ancienne destination si l'écriture est partielle : nom contenant `16` ou `mac`) ;
     - test `lane_uniform_implicit_reads`.
- **Effet prouvé hors jeu (`why-test`) :** `f1eff11f31566a6e` et `8b9483919d8d5e99` sont désormais traduits, **mais seulement par la forme de repli `WAVE64-RETRY branches on a mask's SCC split per lane (inexact)`**. La forme exacte refuse encore en `0x1c0` (resp. `0x163c`) : `wave-wide branch where not every lane runs`.
- **Effet observé en jeu (log `why3.err.log`, lancement interrompu au bout d'environ 4 min) :**
  - `f1eff11f` et `8b948391` n'apparaissent plus dans les « draws are dropped » ;
  - restent refusés, entre autres : `7b2c3c1d` (0x21b8 first-lane), `cc7b23cc` (0x7dc first-lane), `2cfa4a6ad9ef005a` (0x62c « a lane mask… »), `73ac67482f6b6a5d` (0x1970 « a lane mask… »), et de nombreux `no wave32 lowe[ring]` en 0x0 ;
  - un `a dispatch without a host pipeline dropped` à 00:01:29 UTC.

## 4. Symptôme à corriger

Capture de l'utilisateur `capture-2026-11-28T00-04-44.png` (probablement en UTC, donc pendant le lancement avec le **nouveau** binaire ; **à confirmer** avec l'utilisateur). On y voit un visage de profil :
- la lumière du soleil (orange chaud) est appliquée en **grands blocs rectangulaires à bords nets**, en marches d'escalier ;
- elle n'est pas lissée selon la géométrie ;
- certaines zones restent sombres et désaturées à côté de zones pleinement éclairées.

**Condition d'apparition (constat de l'utilisateur, à prendre comme donnée d'entrée) :**
- **le défaut n'apparaît qu'en mouvement** (caméra qui tourne ou personnage qui se déplace) ;
- **à l'arrêt, l'image est parfaite** : aucun bloc, l'éclairage solaire est correct ;
- les blocs n'existent donc que tant que l'image change d'une frame à l'autre.

Interprétation (**hypothèses**, pas des constats) :
- Le calcul par tuile est juste quand il a le temps de converger. Ce qui casse, c'est le **chemin temporel** : reprojection de l'historique avec les vecteurs de mouvement, rejet ou réinitialisation de l'historique par tuile quand la caméra bouge, accumulation temporelle des ombres ou de l'éclairage solaire, TAA/upscaling.
- Les blocs rectangulaires à bords nets correspondent probablement aux **tuiles dont l'historique est rejeté** (« disocclusion », mouvement détecté). Pour ces tuiles, le shader de repli ou de reconstruction, qui ne tourne qu'en mouvement, serait faux, refusé (draws dropped) ou jamais écrit. À l'arrêt, ces tuiles ne sont pas rejetées, d'où une image parfaite.
- Autres causes possibles :
  - les vecteurs de mouvement eux-mêmes sont faux ou non écrits ;
  - un compute de **classification de tuiles** compacte la liste des tuiles « en mouvement » (ballot, `mbcnt`, atomique par vague : le motif wave64 typique) et la remplit mal en wave32 ;
  - un dispatch indirect dont le nombre de groupes vient de cette liste.
- Conséquence : **un shader qui ne s'exécute qu'en mouvement est suspect en priorité.** Une capture statique ne prouve rien sur le correctif.

## 5. Plan de diagnostic (dans cet ordre, sans sauter d'étape)

1. **Régression ou défaut ancien ? (décisif)**
   - Demande à l'utilisateur de lancer **le même endroit, la même heure de jeu**, une fois avec l'exécutable `.bak` et une fois avec l'actuel. Il renvoie les deux `err.log` (`run-why.ps1 -Name sun-old` / `-Name sun-new`). L'échange d'exécutable se fait avec son accord, via `swap-exe.ps1` ou une copie manuelle de `.bak`.
   - Dans chaque lancement, il faut **deux captures** : une **à l'arrêt** (référence attendue : parfaite) et une **pendant une rotation continue de la caméra** (là où les blocs apparaissent). Il doit noter l'heure de chacune, pour la recouper avec les horodatages UTC du log.
   - Compare les listes `draws are dropped` (script qui extrait les `hash=`).
   - Si les blocs n'existent **qu'avec le nouveau binaire**, les suspects n°1 sont `f1eff11f` et `8b948391`, traduits en mode **inexact**.
2. **Isoler le shader fautif.**
   - Cherche dans le code s'il existe déjà un moyen d'exclure un hash ou de désactiver le repli `WAVE64-RETRY … inexact` (`search_files` sur `WAVE64-RETRY`, `VICTORY_` dans `emit/` et `victory-gpu`).
   - Sinon, ajoute une variable **DIAG-TEMP** (ex. `VICTORY_NO_INEXACT=<hash1,hash2>`) qui fait échouer le repli inexact pour ces hashes.
   - Relance avec chacun des deux exclus, puis les deux. Le shader dont l'exclusion fait disparaître les blocs est le coupable : **prouvé seulement par les captures de l'utilisateur**.
3. **Comprendre pourquoi le repli inexact est faux.**
   - Désassemble le shader coupable (outils de désassemblage existants, fichiers `dis-*.txt` ; voir `grep-log.ps1`).
   - Examine la branche à `0x1c0` (`f1eff11f`) ou `0x163c` (`8b948391`) : quel masque, quel `s_cbranch_scc*`, quelles données dépendent du côté pris. Le repli « split per lane » est **inexact** par construction : identifie précisément quelle sémantique wave64 (64 voies) est perdue quand l'hôte est en wave32 (ballot/masque sur 64 bits, branche de vague entière décidée sur la moitié haute).
   - Écris un test hors jeu (`why_container.rs`/`why-test.ps1`) qui reproduit la traduction.
4. **Corriger proprement**, de préférence en rendant la **forme exacte** possible plutôt qu'en ajustant le repli :
   - par exemple, prouver que la condition de branche est uniforme sur la vague console, ou émuler la vague de 64 voies (deux vagues hôte de 32 synchronisées) pour cette région ;
   - **pas de raccourci inexact** ;
   - ajoute un test unitaire dans `emit/lower.rs` (module `tests`) ou `emit/wave64_tests.rs`, sur le modèle de `lane_uniform_implicit_reads` (mots GFX10 encodés à la main, avec commentaire d'instruction) ;
   - **vérifie que le test échoue sans le correctif** (mutation temporaire puis restauration, script `target/tmp/mutate.ps1`).
5. **Si le défaut existait déjà avec l'ancien binaire :**
   - c'est un shader encore refusé, ou un autre défaut. Relève les refus actifs pendant la scène (horodatage UTC du log vs moment de la capture) ;
   - priorité aux refus ou `dispatch without a host pipeline dropped` qui **n'apparaissent ou ne se répètent qu'au moment où la caméra bouge**. Compare une période statique et une période en mouvement du même log. Si les refus ne sont journalisés qu'une fois par hash, ajoute un compteur DIAG-TEMP **par frame** des dispatches/draws abandonnés par hash ;
   - cherche dans le code les passes temporelles (`search_files` sur `motion`, `velocity`, `history`, `reproj`, `taa`, `temporal` dans `victory-gpu` et `victory-pipeline`) : leur rôle exact est **à vérifier**, ne suppose pas qu'elles existent ;
   - les candidats « tuiles » sont des compute shaders refusés (`cc7b23cc` : lecture first-lane sous garde, blocs 19 → 20 ; `2cfa4a6a` ; `73ac6748` ; `no wave32 lowering`) ;
   - **ne touche pas au groupe 3** ;
   - pour `cc7b23cc`, la piste connue est une preuve « uniforme sous garde » entre blocs. Elle n'est valable que si l'entrée dans le bloc 20 implique la garde du bloc 19 ; sinon, rapporte le refus.
6. **Validation.**
   - `cargo test -p victory-shader` : seul l'échec préexistant est toléré.
   - Build `diag`, puis remplacement de l'exe **après accord**.
   - Lancement `run-why.ps1` : liste des `dropped` avant et après.
   - Demande à l'utilisateur la séquence **arrêt → rotation de caméra → arrêt → déplacement**, avec captures au même endroit que `capture-2026-11-28T00-04-44.png`.
   - **Les captures prises en mouvement (rotation et déplacement) sont les seules qui comptent pour valider.** À l'arrêt, l'image était déjà parfaite avant le correctif. Elles servent uniquement à vérifier qu'il n'y a pas de régression statique.
   - Le problème n'est déclaré corrigé que sur ces captures.

## 6. Compte rendu attendu

- Liste de tâches à jour (`[x]`/`[~]`/`[ ]`).
- Cause : shader (hash), offset, mécanisme. Chaque point marqué **prouvé / probable / non testé**.
- Lignes modifiées (extraits courts), `git diff --stat`, tests ajoutés, résultat des tests (en rappelant l'échec préexistant).
- Code DIAG-TEMP retiré (ou liste de ce qui reste, et pourquoi).
- Fichiers temporaires créés dans `target/tmp`, et exécutables `.bak` présents.
- Questions encore ouvertes pour l'utilisateur.
