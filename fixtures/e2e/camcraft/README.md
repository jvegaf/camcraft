# camcraft side of the e2e run

Captures of camcraft reproducing the FlatCAM flow material in `../goldens/`.

- `board-loaded.png`: `fixtures/corpus/kicad-2l-simple` loaded through the debug seed
  (`CAMCRAFT_E2E_BOARD`) on a headless sway, captured with
  `CAMCRAFT_E2E_BOARD=$PWD/fixtures/corpus/kicad-2l-simple ./scripts/ui-review-svelte.sh svelte-workbench`.
  The Browser lists the same eight layers with the same entity counts as FlatCAM's tree
  (top 35, bottom 64, drill 88, mask-top 126, mask-bottom 169, outline 2, silk-top 152, silk-bottom 347).
