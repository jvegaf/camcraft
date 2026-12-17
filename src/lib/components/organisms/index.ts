// Organisms (095 T3 + T4, 101 T1): the chrome and CAM-content blocks of the floating studio. Each
// one owns its own local UI state or reads the workbench store, composes atoms/molecules, and keeps
// the props it had in the hand-rolled `workbench/` folder so pages and routes keep working (S8).
//
// `SettingsDialog`, `BoardCanvas` and `BoardEmptyState` live here (101 T1, 131 T1): the layer is the
// directory the file lives in, so the board counts them as organisms because of where they are, never
// because a manifest claims it (S3).
export { default as AboutDialog } from './AboutDialog.svelte';
export { default as BoardCanvas } from './BoardCanvas.svelte';
export { default as BoardEmptyState } from './BoardEmptyState.svelte';
export { default as BugReportDialog } from './BugReportDialog.svelte';
export { default as CalculatorsDialog } from './CalculatorsDialog.svelte';
export { default as CamObjectBrowser } from './CamObjectBrowser.svelte';
export { default as EntityDiagnostics } from './EntityDiagnostics.svelte';
export { default as OperationInspector } from './OperationInspector.svelte';
export { default as ProgramWindow } from './ProgramWindow.svelte';
export { default as RibbonToolbar } from './RibbonToolbar.svelte';
export { default as SettingsDialog } from './SettingsDialog.svelte';
export { default as SimulationWindow } from './SimulationWindow.svelte';
export { default as StatusBar } from './StatusBar.svelte';
export { default as ToolLibraryDetail } from './ToolLibraryDetail.svelte';
export { default as ToolLibraryPage } from './ToolLibraryPage.svelte';
export { default as ToolLibraryPanel } from './ToolLibraryPanel.svelte';
export { default as ToolLibraryPreview } from './ToolLibraryPreview.svelte';
export { default as ToolLibraryTree } from './ToolLibraryTree.svelte';
export { default as ToolLibraryWindow } from './ToolLibraryWindow.svelte';
export { default as ViewportHud } from './ViewportHud.svelte';
